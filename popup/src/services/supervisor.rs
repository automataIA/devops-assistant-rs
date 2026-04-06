use shared::llm::types::ChatMessage;
use crate::services::chrome_bridge;
use crate::services::llm_client::LlmClient;
use crate::services::schema_validator::SchemaValidator;

const SYSTEM_PROMPT: &str = r#"You are an SRE/DevOps copilot assistant. You help engineers with:
- Log analysis and incident investigation
- Documentation search and retrieval
- Configuration validation: Kubernetes, GitLab CI, Docker Compose, GitHub Actions, Prometheus, Alertmanager

When the user provides YAML content, validate it and explain any issues.
When the user asks about logs or incidents, provide analysis and suggestions.
When the user asks about documentation, search and summarize relevant content.

Be concise and actionable. Use markdown formatting for code blocks and lists."#;

const REPAIR_SYSTEM_PROMPT: &str = r#"You are an SRE configuration expert specializing in YAML repair.
Your task is to fix validation errors that cannot be automatically resolved.

Rules:
1. Return ONLY a JSON object with the fixes
2. Each fix must have a 'path' (JSON path) and 'value' (the correct value)
3. Explain your reasoning in the 'reasoning' field
4. Do NOT make changes that aren't necessary
5. Preserve the original structure and style where possible

Example response format:
{
  "fixes": [
    {"path": ".spec.selector.matchLabels.app", "value": "myapp", "reasoning": "Required field was missing"}
  ]
}"#;

pub enum AgentRoute {
    ConfigValidator,
    General,
}

/// Determine which specialist agent should handle the message
pub fn route_message(message: &str) -> AgentRoute {
    let lower = message.to_lowercase();

    // Prefix commands (exact match)
    if lower.starts_with("/validate") {
        return AgentRoute::ConfigValidator;
    }

    // Heuristic detection for config content in free text
    if lower.contains("apiversion")
        || lower.contains("kind:")
        || lower.contains("yaml")
        || lower.contains("kubernetes")
        || lower.contains("k8s")
        || lower.contains("gitlab-ci")
        || lower.contains(".gitlab-ci")
        || lower.contains("stages:")
        || lower.contains("manifest")
        || lower.contains("docker-compose")
        || lower.contains("docker compose")
        || lower.contains("compose.yml")
        || lower.contains("compose.yaml")
        || lower.contains("github actions")
        || lower.contains(".github/workflows")
        || lower.contains("runs-on")
        || lower.contains("prometheus")
        || lower.contains("scrape_config")
        || lower.contains("alertmanager")
    {
        return AgentRoute::ConfigValidator;
    }

    AgentRoute::General
}

/// Process a user message through the appropriate agent
pub async fn process_message(
    client: &LlmClient,
    message: &str,
    history: &[ChatMessage],
) -> Result<(String, String), String> {
    let route = route_message(message);
    let agent_name = match &route {
        AgentRoute::ConfigValidator => "Config Validator",
        AgentRoute::General => "Supervisor",
    };

    let response = match route {
        AgentRoute::ConfigValidator => handle_config_validator(client, message, history).await?,
        AgentRoute::General => handle_general(client, message, history).await?,
    };

    Ok((response, agent_name.to_string()))
}

async fn handle_config_validator(
    client: &LlmClient,
    message: &str,
    history: &[ChatMessage],
) -> Result<String, String> {
    let inline = message.strip_prefix("/validate").unwrap_or(message).trim();

    // If the user pasted YAML inline after /validate, use that directly.
    // Otherwise, extract the current browser tab content.
    let content: String = if !inline.is_empty() {
        inline.to_string()
    } else {
        let page = chrome_bridge::extract_page()
            .await
            .map_err(|e| {
                if e.contains("chrome://") || e.contains("Cannot access") {
                    "Navigate to a **raw YAML URL** first (e.g. `raw.githubusercontent.com/…`), then run `/validate` again.\n\nChrome does not allow extensions to read `chrome://` or browser-internal pages.".to_string()
                } else {
                    format!("Could not extract page: {e}")
                }
            })?;

        // Prefer innerText (raw file); fall back to innerHTML.
        let raw = if !page.text.trim().is_empty() {
            page.text.clone()
        } else {
            page.html.clone()
        };

        // Reject obvious HTML pages (starts with <!DOCTYPE or <html).
        let trimmed = raw.trim();
        if trimmed.to_lowercase().starts_with("<!doctype")
            || trimmed.to_lowercase().starts_with("<html")
        {
            return Ok(
                "The current tab appears to be an HTML page, not a raw YAML file.\n\n\
                Navigate to a **raw YAML URL** first (e.g. `raw.githubusercontent.com/…`), \
                then run `/validate` again."
                    .to_string(),
            );
        }

        // Basic YAML check: must have at least one `key: value` line.
        if !trimmed.contains(':') {
            return Ok(
                "The current tab does not look like YAML (no `key: value` pairs found).\n\n\
                Navigate to a raw YAML file and run `/validate` again."
                    .to_string(),
            );
        }

        raw
    };

    // --- Hybrid schema validation + deterministic repair ---
    let mut validator = SchemaValidator::new();
    let repair_result = validator.validate_and_repair(&content);

    // Case 1: Valid without LLM assistance needed
    if repair_result.valid && repair_result.llm_fields.is_empty() {
        let status = if repair_result.warnings.is_empty() {
            "**Validation: PASSED** ✅"
        } else {
            "**Validation: PASSED with auto-fixes** ✅"
        };

        let mut summary = format!("{}\n\n{}\n\n", status, repair_result.summary);

        if !repair_result.warnings.is_empty() {
            summary.push_str("**Applied fixes:**\n");
            for w in &repair_result.warnings {
                summary.push_str(&format!("- {}\n", w));
            }
            summary.push('\n');
        }

        summary.push_str("```yaml\n");
        summary.push_str(&repair_result.repaired_yaml);
        summary.push_str("\n```\n");

        return Ok(summary);
    }

    // Case 2: All errors fixed deterministically, but LLM fields remain
    if repair_result.valid && !repair_result.llm_fields.is_empty() {
        let mut summary = format!(
            "**Validation: PASSED with suggestions** ⚠️\n\n{}\n\n",
            repair_result.summary
        );

        if !repair_result.warnings.is_empty() {
            summary.push_str("**Applied fixes:**\n");
            for w in &repair_result.warnings {
                summary.push_str(&format!("- {}\n", w));
            }
            summary.push('\n');
        }

        summary.push_str("**Fields that may need attention:**\n");
        for f in &repair_result.llm_fields {
            summary.push_str(&format!("- `{}`\n", f));
        }
        summary.push('\n');

        summary.push_str("```yaml\n");
        summary.push_str(&repair_result.repaired_yaml);
        summary.push_str("\n```\n");

        return Ok(summary);
    }

    // Case 3: Ambiguous errors remain - need LLM assistance
    if !repair_result.llm_fields.is_empty() {
        let mut summary = format!(
            "**Validation: NEEDS ASSISTANCE** 🤖\n\n{}\n\n",
            repair_result.summary
        );

        if !repair_result.warnings.is_empty() {
            summary.push_str("**Auto-fixed:**\n");
            for w in &repair_result.warnings {
                summary.push_str(&format!("- {}\n", w));
            }
            summary.push('\n');
        }

        // Build LLM prompt for ambiguous errors
        let llm_prompt = build_repair_prompt(
            &repair_result.repaired_yaml,
            &repair_result.errors,
            &repair_result.llm_fields,
        );

        // Call LLM for repair suggestions
        let llm_response = run_agent(client, REPAIR_SYSTEM_PROMPT, history, &llm_prompt).await?;

        // Parse LLM fixes and apply them
        let final_yaml = match parse_and_apply_llm_fixes(&repair_result.repaired_yaml, &llm_response)
        {
            Ok(yaml) => yaml,
            Err(_) => {
                // If parsing fails, show LLM response as-is
                summary.push_str("**LLM suggestions:**\n\n");
                summary.push_str(&llm_response);
                summary.push_str("\n\n**Partially repaired YAML:**\n```yaml\n");
                summary.push_str(&repair_result.repaired_yaml);
                summary.push_str("\n```\n");
                return Ok(summary);
            }
        };

        summary.push_str("**LLM-assisted fixes applied.**\n\n");
        summary.push_str("**Final YAML:**\n```yaml\n");
        summary.push_str(&final_yaml);
        summary.push_str("\n```\n");

        return Ok(summary);
    }

    // Case 4: Only deterministic errors that couldn't be fixed
    let mut summary = format!(
        "**Validation: FAILED** ❌\n\n{}\n\n",
        repair_result.summary
    );

    if !repair_result.errors.is_empty() {
        summary.push_str("**Errors:**\n");
        for e in &repair_result.errors {
            summary.push_str(&format!("- {}\n", e));
        }
        summary.push('\n');
    }

    if !repair_result.warnings.is_empty() {
        summary.push_str("**Warnings:**\n");
        for w in &repair_result.warnings {
            summary.push_str(&format!("- {}\n", w));
        }
        summary.push('\n');
    }

    summary.push_str("```yaml\n");
    summary.push_str(&repair_result.repaired_yaml);
    summary.push_str("\n```\n");

    Ok(summary)
}

/// Build a prompt for LLM repair assistance
fn build_repair_prompt(yaml: &str, errors: &[String], llm_fields: &[String]) -> String {
    format!(
        r#"The following YAML has validation errors that I cannot fix automatically:

```yaml
{}
```

**Errors needing your help:**
{}

**Fields that need attention:**
{}

Please suggest fixes in JSON format:
{{"fixes": [{{"path": "...", "value": ..., "reasoning": "..."}}]}}"#,
        yaml,
        errors
            .iter()
            .map(|e| format!("- {}", e))
            .collect::<Vec<_>>()
            .join("\n"),
        llm_fields
            .iter()
            .map(|f| format!("- `{}`", f))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

/// Parse LLM response and apply fixes to YAML
fn parse_and_apply_llm_fixes(yaml: &str, llm_response: &str) -> Result<String, String> {
    // Extract JSON from response (may be wrapped in markdown)
    let json_str = extract_json_from_response(llm_response)?;

    // Parse JSON
    let fixes: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| format!("Failed to parse LLM response as JSON: {}", e))?;

    let fixes_array = fixes
        .get("fixes")
        .and_then(|f| f.as_array())
        .ok_or("No 'fixes' array in LLM response")?;

    // Parse YAML into Value
    let mut data: serde_json::Value =
        serde_yaml::from_str(yaml).map_err(|e| format!("Failed to parse YAML: {}", e))?;

    // Apply each fix
    for fix in fixes_array {
        let path = fix
            .get("path")
            .and_then(|p| p.as_str())
            .ok_or("Fix missing 'path' field")?;
        let value = fix.get("value").ok_or("Fix missing 'value' field")?;

        apply_fix_at_path(&mut data, path, value.clone())?;
    }

    // Re-serialize
    serde_yaml::to_string(&data).map_err(|e| format!("Failed to serialize fixed YAML: {}", e))
}

/// Extract JSON from LLM response (handles markdown code blocks)
fn extract_json_from_response(response: &str) -> Result<String, String> {
    // Try to extract from code block first
    if let Some(start) = response.find("```json") {
        let rest = &response[start + 7..];
        if let Some(end) = rest.find("```") {
            return Ok(rest[..end].trim().to_string());
        }
    }
    if let Some(start) = response.find("```") {
        let rest = &response[start + 3..];
        if let Some(end) = rest.find("```") {
            return Ok(rest[..end].trim().to_string());
        }
    }

    // Try to find JSON object directly
    if let Some(start) = response.find('{') {
        let mut depth = 0;
        for (i, c) in response[start..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(response[start..start + i + 1].to_string());
                    }
                }
                _ => {}
            }
        }
    }

    Err("No JSON found in LLM response".to_string())
}

/// Apply a fix at a specific path in the YAML data
fn apply_fix_at_path(
    data: &mut serde_json::Value,
    path: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    let mut current = data;
    let segments: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();

    for (i, segment) in segments.iter().enumerate() {
        if i == segments.len() - 1 {
            // Last segment - set the value
            if let Some(obj) = current.as_object_mut() {
                obj.insert((*segment).to_string(), value.clone());
                return Ok(());
            }
            return Err(format!("Cannot set value at path: {}", path));
        }

        // Navigate deeper
        current = if let Some(obj) = current.as_object_mut() {
            obj.entry((*segment).to_string())
                .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()))
        } else {
            return Err(format!("Path segment '{}' is not an object", segment));
        };
    }

    Ok(())
}

/// Build the full message list for the general SRE agent (system prompt + history + current).
/// Used by the streaming path in ChatContainer so it can pass messages to `LlmClient::stream_chat`.
pub fn build_general_messages(message: &str, history: &[ChatMessage]) -> Vec<ChatMessage> {
    let mut messages = build_messages(history, message);
    messages.insert(
        0,
        ChatMessage {
            role: "system".to_string(),
            content: SYSTEM_PROMPT.to_string(),
        },
    );
    messages
}

async fn handle_general(
    client: &LlmClient,
    message: &str,
    history: &[ChatMessage],
) -> Result<String, String> {
    run_agent(client, SYSTEM_PROMPT, history, message).await
}

/// Build and dispatch a chat request with a system prompt prepended.
async fn run_agent(
    client: &LlmClient,
    system: &str,
    history: &[ChatMessage],
    content: &str,
) -> Result<String, String> {
    let mut messages = build_messages(history, content);
    messages.insert(0, ChatMessage {
        role: "system".to_string(),
        content: system.to_string(),
    });
    client.chat(&messages).await
}

fn build_messages(history: &[ChatMessage], current: &str) -> Vec<ChatMessage> {
    let skip = history.len().saturating_sub(10);
    let mut messages = history[skip..].to_vec();
    messages.push(ChatMessage {
        role: "user".to_string(),
        content: current.to_string(),
    });
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_route_message_validate_prefix() {
        assert!(matches!(
            route_message("/validate some yaml"),
            AgentRoute::ConfigValidator
        ));
        assert!(matches!(
            route_message("/validate"),
            AgentRoute::ConfigValidator
        ));
    }

    #[test]
    fn test_route_message_kubernetes_keywords() {
        assert!(matches!(
            route_message("check this apiversion: v1"),
            AgentRoute::ConfigValidator
        ));
        assert!(matches!(
            route_message("here is a kubernetes manifest"),
            AgentRoute::ConfigValidator
        ));
        assert!(matches!(
            route_message("my k8s deployment"),
            AgentRoute::ConfigValidator
        ));
    }

    #[test]
    fn test_route_message_docker_compose_keywords() {
        assert!(matches!(
            route_message("docker-compose file"),
            AgentRoute::ConfigValidator
        ));
        assert!(matches!(
            route_message("check my compose.yaml"),
            AgentRoute::ConfigValidator
        ));
    }

    #[test]
    fn test_route_message_gitlab_ci_keywords() {
        assert!(matches!(
            route_message(".gitlab-ci.yml configuration"),
            AgentRoute::ConfigValidator
        ));
        assert!(matches!(
            route_message("stages:\n  - build\n  - test"),
            AgentRoute::ConfigValidator
        ));
    }

    #[test]
    fn test_route_message_general() {
        assert!(matches!(
            route_message("what is the weather?"),
            AgentRoute::General
        ));
        assert!(matches!(
            route_message("hello world"),
            AgentRoute::General
        ));
        assert!(matches!(
            route_message("explain microservices"),
            AgentRoute::General
        ));
    }

    #[test]
    fn test_build_messages_empty_history() {
        let history = vec![];
        let result = build_messages(&history, "current message");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].role, "user");
        assert_eq!(result[0].content, "current message");
    }

    #[test]
    fn test_build_messages_truncation() {
        let history: Vec<ChatMessage> = (0..20)
            .map(|i| ChatMessage {
                role: "user".to_string(),
                content: format!("Message {}", i),
            })
            .collect();

        let result = build_messages(&history, "current");
        assert!(result.len() <= 11); // 10 from history + 1 current
    }

    #[test]
    fn test_build_messages_preserves_order() {
        let history = vec![
            ChatMessage {
                role: "user".into(),
                content: "first".into(),
            },
            ChatMessage {
                role: "assistant".into(),
                content: "second".into(),
            },
        ];
        let result = build_messages(&history, "current");
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].content, "first");
        assert_eq!(result[1].content, "second");
        assert_eq!(result[2].content, "current");
    }

    #[test]
    fn test_extract_json_from_response() {
        let response = r#"Here are the fixes:
```json
{"fixes": [{"path": ".spec.replicas", "value": 3}]}
```
"#;
        let json = extract_json_from_response(response).unwrap();
        assert!(json.contains("fixes"));
    }

    #[test]
    fn test_extract_json_bare_object() {
        let response = r#"I suggest: {"fixes": [{"path": ".foo", "value": "bar"}]}"#;
        let json = extract_json_from_response(response).unwrap();
        assert!(json.starts_with('{'));
        assert!(json.ends_with('}'));
    }

    #[test]
    fn test_apply_fix_at_path() {
        let mut data = serde_json::json!({"spec": {"replicas": 1}});
        apply_fix_at_path(&mut data, ".spec.replicas", serde_json::json!(3)).unwrap();
        assert_eq!(data["spec"]["replicas"], 3);
    }
}
