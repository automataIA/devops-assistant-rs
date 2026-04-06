use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use crate::components::common::icon::Icon;

fn schedule_clear(setter: WriteSignal<Option<String>>, ms: i32) {
    let cb = Closure::once(move || setter.set(None));
    if let Some(window) = web_sys::window()
        && let Err(e) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            ms,
        )
    {
        web_sys::console::warn_1(&format!("Failed to schedule clear timer: {:?}", e).into());
    }
    cb.forget();
}

use std::sync::Arc;
use crate::services::chrome_bridge;
use crate::services::llm_client::LlmClient;
use crate::services::storage;
use crate::services::schema_validator::SchemaValidator;
use crate::services::supervisor;
use crate::state::app_state::{AppState, SavedTemplate};
use crate::components::yaml::diff_view::DiffView;
use crate::components::yaml::validation_result::{
    AutoFixesView, FixWithAiCallback, HintsView, LLMFieldsView, OfflineIndicator, ValidationResultView,
};
use shared::models::validation::{ValidationResult, YamlType};

#[derive(Clone, PartialEq)]
enum EditorState {
    /// Initial state: nothing loaded yet
    Empty,
    /// Extracting page content
    Importing,
    /// YAML loaded and validated
    Ready,
    /// Extraction or validation failed
    ImportError(String),
}

#[component]
pub fn YamlEditor() -> impl IntoView {
    let state = expect_context::<AppState>();

    let (editor_state, set_editor_state) = signal(EditorState::Empty);
    let (yaml_content, set_yaml_content) = signal(String::new());
    let (validation, set_validation) = signal(None::<ValidationResult>);
    let (auto_fixes, set_auto_fixes) = signal(Vec::<String>::new());
    let (llm_fields, set_llm_fields) = signal(Vec::<String>::new());
    let (used_offline, set_used_offline) = signal(false);
    let (_yaml_type, set_yaml_type) = signal(None::<YamlType>);
    let (save_status, set_save_status) = signal(Option::<String>::None);
    let (copy_status, set_copy_status) = signal(false);
    // (original_yaml, repaired_yaml) — Some when an AI repair is ready to preview
    let (diff_data, set_diff_data) = signal(Option::<(String, String)>::None);
    let (repair_loading, set_repair_loading) = signal(false);

    /// Validate YAML using hybrid schema validator
    fn validate_with_schema(yaml: &str) -> (
        ValidationResult,
        Vec<String>,  // auto_fixes
        Vec<String>,  // llm_fields
        bool,         // used_offline
        Option<YamlType>,
    ) {
        let mut validator = SchemaValidator::new();
        let result = validator.validate_and_repair(yaml);

        let validation = ValidationResult {
            valid: result.valid,
            errors: result.errors.clone(),
            warnings: result.warnings.clone(),
            hints: result.hints.clone(),
            diagnostics: vec![],
            yaml_type: result.yaml_type.clone(),
        };

        (
            validation,
            result.warnings.clone(),
            result.llm_fields,
            result.used_offline_schema,
            result.yaml_type,
        )
    }

    // Consume yaml_import signal: when a template is loaded from the sidebar,
    // it sets this signal. We read it, populate the editor, then clear it.
    Effect::new(move |_| {
        if let Some(content) = state.yaml_import.get() {
            set_yaml_content.set(content);
            set_validation.set(None);
            set_editor_state.set(EditorState::Ready);
            state.yaml_import.set(None);
        }
    });

    // --- Import from active tab ---
    let on_import = move |_| {
        set_editor_state.set(EditorState::Importing);
        leptos::task::spawn_local(async move {
            match chrome_bridge::extract_page().await {
                Ok(page) => {
                    let raw = if !page.text.trim().is_empty() {
                        page.text
                    } else {
                        page.html
                    };
                    let trimmed = raw.trim();

                    // Reject HTML pages
                    if trimmed.to_lowercase().starts_with("<!doctype")
                        || trimmed.to_lowercase().starts_with("<html")
                    {
                        set_editor_state.set(EditorState::ImportError(
                            "The current page is HTML, not a raw YAML file.\nNavigate to a raw URL (e.g. raw.githubusercontent.com/…) and try again.".to_string(),
                        ));
                        return;
                    }
                    if !trimmed.contains(':') {
                        set_editor_state.set(EditorState::ImportError(
                            "The page doesn't appear to be YAML (no key: value pairs found).\nNavigate to a raw YAML file and try again.".to_string(),
                        ));
                        return;
                    }

                    let (validation, fixes, llm, offline, ytype) = validate_with_schema(trimmed);
                    set_yaml_content.set(trimmed.to_string());
                    set_validation.set(Some(validation));
                    set_auto_fixes.set(fixes);
                    set_llm_fields.set(llm);
                    set_used_offline.set(offline);
                    set_yaml_type.set(ytype);
                    set_editor_state.set(EditorState::Ready);
                }
                Err(e) => {
                    let msg = if e.contains("chrome://") || e.contains("Cannot access") {
                        "Cannot read Chrome internal pages.\nNavigate to a raw YAML file and try again.".to_string()
                    } else {
                        format!("Error during extraction: {e}")
                    };
                    set_editor_state.set(EditorState::ImportError(msg));
                }
            }
        });
    };

    // --- Manual textarea edit → re-validate ---
    let on_edit = move |ev: web_sys::Event| {
        if let Some(target) = ev.target()
            && let Ok(textarea) = target.dyn_into::<web_sys::HtmlTextAreaElement>()
        {
            let content = textarea.value();
            if content.trim().is_empty() {
                set_yaml_content.set(content);
                set_validation.set(None);
                set_auto_fixes.set(vec![]);
                set_llm_fields.set(vec![]);
                set_used_offline.set(false);
                set_yaml_type.set(None);
            } else {
                let (validation, fixes, llm, offline, ytype) = validate_with_schema(&content);
                set_yaml_content.set(content);
                set_validation.set(Some(validation));
                set_auto_fixes.set(fixes);
                set_llm_fields.set(llm);
                set_used_offline.set(offline);
                set_yaml_type.set(ytype);
            }
        }
    };

    // --- Save as template ---
    let on_save_template = move |_| {
        let content = yaml_content.get();
        if content.trim().is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            let id = uuid::Uuid::new_v4().to_string();
            // Use first non-empty, non-comment line as title (e.g. "name: my-app")
            let title = content
                .lines()
                .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                .map(|l| l.trim().chars().take(40).collect::<String>())
                .unwrap_or_else(|| "template".to_string());

            match storage::save_schema(&id, &title, &content).await {
                Ok(_) => {
                    let tmpl = SavedTemplate {
                        id,
                        title,
                        url: String::new(),
                        content,
                        saved_at: js_sys::Date::new_0()
                            .to_iso_string()
                            .as_string()
                            .unwrap_or_default(),
                    };
                    state.templates.update(|t| t.push(tmpl));
                    set_save_status.set(Some("✓ Saved to templates".to_string()));
                    schedule_clear(set_save_status, 3000);
                }
                Err(e) => {
                    set_save_status.set(Some(format!("✗ Error: {e}")));
                    schedule_clear(set_save_status, 4000);
                }
            }
        });
    };

    // --- Fix with AI: calls supervisor /validate + extracts repaired YAML for diff preview ---
    // Wrapped in StoredValue so it can be cloned inside reactive closures without FnOnce issues.
    let on_fix_with_ai: StoredValue<FixWithAiCallback> = StoredValue::new(Arc::new(move || {
        let yaml = yaml_content.get();
        if yaml.trim().is_empty() {
            return;
        }
        let settings = state.settings.get();
        set_repair_loading.set(true);
        leptos::task::spawn_local(async move {
            let client = LlmClient::new(settings.llm_config);
            // Inline /validate with YAML content — supervisor handles full repair pipeline
            let message = format!("/validate\n{yaml}");
            match supervisor::process_message(&client, &message, &[]).await {
                Ok((response, _)) => {
                    if let Some(repaired) = extract_yaml_from_response(&response)
                        && repaired.trim() != yaml.trim()
                    {
                        set_diff_data.set(Some((yaml, repaired)));
                    }
                    set_repair_loading.set(false);
                }
                Err(_) => {
                    set_repair_loading.set(false);
                }
            }
        });
    }));

    view! {
        <div class="flex flex-col flex-1 overflow-hidden">
            {move || match editor_state.get() {
                // ── Empty state ──────────────────────────────────────────────
                EditorState::Empty => view! {
                    <div class="flex flex-col items-center justify-center flex-1 text-center gap-4 py-12 px-6">
                        <Icon name="file-code-2" size=48 class="text-primary opacity-60" />
                        <h2 class="font-bold text-lg">"YAML Validator"</h2>
                        <p class="text-base-content/60 text-sm max-w-xs">
                            "Navigate to a raw YAML file in the browser (e.g. raw.githubusercontent.com), then click the button below to import and validate it automatically."
                        </p>
                        <button class="btn btn-primary btn-sm gap-1" on:click=on_import>
                            <Icon name="download" size=14 /> "Import YAML from page"
                        </button>
                        <p class="text-base-content/40 text-xs max-w-xs">
                            "You can also paste YAML directly into the editor after importing."
                        </p>
                    </div>
                }.into_any(),

                // ── Importing ────────────────────────────────────────────────
                EditorState::Importing => view! {
                    <div class="flex flex-col items-center justify-center flex-1 gap-3">
                        <span class="loading loading-spinner loading-md" />
                        <p class="text-base-content/60 text-sm">"Importing…"</p>
                    </div>
                }.into_any(),

                // ── Import error ─────────────────────────────────────────────
                EditorState::ImportError(msg) => view! {
                    <div class="flex flex-col items-center justify-center flex-1 gap-4 px-6">
                        <div class="alert alert-error text-sm whitespace-pre-line">{msg}</div>
                        <button class="btn btn-primary btn-sm gap-1" on:click=on_import>
                            <Icon name="refresh-cw" size=14 /> "Retry"
                        </button>
                    </div>
                }.into_any(),

                // ── Ready: editor + results ───────────────────────────────────
                EditorState::Ready => view! {
                    <div class="flex flex-col flex-1 overflow-hidden gap-0">
                        <div class="flex items-center gap-2 px-3 py-2 border-b border-base-300 shrink-0">
                            <button class="btn btn-ghost btn-xs gap-1" on:click=on_import title="Re-import from active page">
                                <Icon name="refresh-cw" size=12 /> "Re-import"
                            </button>
                            // Copy YAML button — always visible when in Ready state
                            <button
                                class="btn btn-ghost btn-xs gap-1"
                                title="Copy YAML to clipboard"
                                on:click=move |_| {
                                    let text = yaml_content.get();
                                    leptos::task::spawn_local(async move {
                                        if chrome_bridge::copy_to_clipboard(&text).await.is_ok() {
                                            set_copy_status.set(true);
                                            let cb = Closure::once(move || set_copy_status.set(false));
                                            if let Some(window) = web_sys::window() {
                                                let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                                                    cb.as_ref().unchecked_ref(),
                                                    2000,
                                                );
                                            }
                                            cb.forget();
                                        }
                                    });
                                }
                            >
                                {move || if copy_status.get() {
                                    view! {
                                        <Icon name="check" size=12 class="text-success" />
                                        <span class="text-success">"Copied!"</span>
                                    }.into_any()
                                } else {
                                    view! { <Icon name="copy" size=12 /> }.into_any()
                                }}
                            </button>
                            <Show when=move || {
                                validation.get().map(|v| v.valid).unwrap_or(false)
                            }>
                                <button class="btn btn-outline btn-xs btn-success gap-1" on:click=on_save_template>
                                    <Icon name="bookmark" size=12 /> "Save Template"
                                </button>
                            </Show>
                            <Show when=move || save_status.get().is_some()>
                                <span class="text-xs text-success font-medium">
                                    {move || save_status.get().unwrap_or_default()}
                                </span>
                            </Show>
                        </div>

                        // Offline indicator
                        <Show when=move || used_offline.get()>
                            <OfflineIndicator />
                        </Show>

                        // Validation result header (passed/failed status)
                        <Show when=move || validation.get().is_some()>
                            {move || validation.get().map(|r| view! {
                                <ValidationResultView result=r />
                            })}
                        </Show>

                        // Auto-fixes applied
                        <Show when=move || !auto_fixes.get().is_empty()>
                            <AutoFixesView
                                fixes=auto_fixes.get()
                                used_offline=used_offline.get()
                            />
                        </Show>

                        // Optimization hints (Info/Hint severity)
                        <Show when=move || validation.get().map(|v| !v.hints.is_empty()).unwrap_or(false)>
                            {move || validation.get().map(|v| view! {
                                <HintsView hints=v.hints />
                            })}
                        </Show>

                        // Fields needing LLM assistance — wired up to Fix with AI
                        <Show when=move || !llm_fields.get().is_empty()>
                            <LLMFieldsView
                                fields=llm_fields.get()
                                on_fix_with_ai=on_fix_with_ai.get_value()
                            />
                        </Show>

                        // Loading indicator for AI repair in progress
                        <Show when=move || repair_loading.get()>
                            <div class="flex items-center gap-2 px-3 py-2 border-b border-base-300 text-xs text-base-content/60">
                                <span class="loading loading-spinner loading-xs" />
                                "AI repair in progress…"
                            </div>
                        </Show>

                        // Diff preview: shown after AI returns a repair
                        {move || diff_data.get().map(|(orig, rep)| {
                            view! {
                                <DiffView
                                    original=orig.clone()
                                    repaired=rep.clone()
                                    on_apply=move || {
                                        let (_, repaired) = diff_data.get().unwrap();
                                        let (vr, fixes, llm, offline, ytype) =
                                            validate_with_schema(&repaired);
                                        set_yaml_content.set(repaired);
                                        set_validation.set(Some(vr));
                                        set_auto_fixes.set(fixes);
                                        set_llm_fields.set(llm);
                                        set_used_offline.set(offline);
                                        set_yaml_type.set(ytype);
                                        set_diff_data.set(None);
                                    }
                                    on_discard=move || set_diff_data.set(None)
                                />
                            }
                        })}

                        <textarea
                            class="textarea font-mono text-xs flex-1 resize-none rounded-none border-0 border-t border-base-300 focus:outline-none w-full"
                            prop:value=yaml_content
                            on:input=on_edit
                        />
                    </div>
                }.into_any(),
            }}
        </div>
    }
}

/// Extract the first ```yaml ... ``` code block from a supervisor response.
fn extract_yaml_from_response(response: &str) -> Option<String> {
    // Try ```yaml\n ... \n```
    if let Some(start) = response.find("```yaml\n") {
        let rest = &response[start + 8..];
        if let Some(end) = rest.find("\n```") {
            return Some(rest[..end].to_string());
        }
    }
    // Fallback: try ``` ... ```
    if let Some(start) = response.find("```\n") {
        let rest = &response[start + 4..];
        if let Some(end) = rest.find("\n```") {
            return Some(rest[..end].to_string());
        }
    }
    None
}
