use shared::llm::provider::{LlmConfig, LlmProvider};
use shared::llm::types::{
    AnthropicResponse, AnthropicSseEvent, ChatMessage, ChatRequest, ChatResponse,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, ReadableStreamDefaultReader, Request, RequestInit, Response};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn llm_fetch_via_background(url: &str, headers_json: &str, body: &str) -> Result<JsValue, JsValue>;
}

pub struct LlmClient {
    config: LlmConfig,
}

impl LlmClient {
    pub fn new(config: LlmConfig) -> Self {
        Self { config }
    }

    /// Non-streaming chat — routes OpenAI/Ollama through background to bypass CORS on localhost.
    pub async fn chat(&self, messages: &[ChatMessage]) -> Result<String, String> {
        match self.config.provider {
            LlmProvider::Anthropic => self.chat_anthropic(messages).await,
            LlmProvider::OpenAI | LlmProvider::Ollama => self.chat_openai_compat(messages).await,
        }
    }

    /// Streaming chat — direct web-sys fetch for all providers.
    /// Calls `on_chunk` for every text delta received; returns the full accumulated text.
    ///
    /// For Ollama this requires `OLLAMA_ORIGINS=chrome-extension://* ollama serve`.
    pub async fn stream_chat<F>(&self, messages: &[ChatMessage], on_chunk: F) -> Result<String, String>
    where
        F: Fn(String),
    {
        match self.config.provider {
            LlmProvider::Anthropic => self.stream_anthropic(messages, on_chunk).await,
            LlmProvider::OpenAI | LlmProvider::Ollama => {
                self.stream_openai_compat(messages, on_chunk).await
            }
        }
    }

    // ── Non-streaming ─────────────────────────────────────────────────────────

    async fn chat_openai_compat(&self, messages: &[ChatMessage]) -> Result<String, String> {
        let request = ChatRequest {
            model: self.config.model.clone(),
            messages: messages.to_vec(),
            temperature: Some(0.3),
            max_tokens: Some(2048),
            stream: false,
        };

        let body = serde_json::to_string(&request).map_err(|e| e.to_string())?;
        let url = self.config.endpoint();

        let mut headers_map = serde_json::json!({ "Content-Type": "application/json" });
        if !self.config.api_key.is_empty() {
            headers_map["Authorization"] =
                serde_json::json!(format!("Bearer {}", self.config.api_key));
        }
        let headers_json = headers_map.to_string();

        let response_text = llm_fetch_via_background(&url, &headers_json, &body)
            .await
            .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))?
            .as_string()
            .ok_or_else(|| "Empty response from background".to_string())?;

        let response: ChatResponse =
            serde_json::from_str(&response_text).map_err(|e| format!("Parse error: {e}"))?;

        response
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .ok_or_else(|| "No response choices".to_string())
    }

    async fn chat_anthropic(&self, messages: &[ChatMessage]) -> Result<String, String> {
        let body_str = build_anthropic_body(&self.config.model, messages, false);
        let url = self.config.endpoint();
        let headers = build_anthropic_headers(&self.config.api_key)?;
        let response_text = fetch_post(&url, &headers, &body_str).await?;
        let response: AnthropicResponse =
            serde_json::from_str(&response_text).map_err(|e| format!("Parse error: {e}"))?;
        response
            .content
            .first()
            .map(|block| match block {
                shared::llm::types::AnthropicContentBlock::Text { text } => text.clone(),
            })
            .ok_or_else(|| "No content in response".to_string())
    }

    // ── Streaming ──────────────────────────────────────────────────────────────

    async fn stream_openai_compat<F>(
        &self,
        messages: &[ChatMessage],
        on_chunk: F,
    ) -> Result<String, String>
    where
        F: Fn(String),
    {
        let request = ChatRequest {
            model: self.config.model.clone(),
            messages: messages.to_vec(),
            temperature: Some(0.3),
            max_tokens: Some(2048),
            stream: true,
        };
        let body_str = serde_json::to_string(&request).map_err(|e| e.to_string())?;
        let url = self.config.endpoint();

        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        headers.set("Content-Type", "application/json").map_err(|e| format!("{e:?}"))?;
        if !self.config.api_key.is_empty() {
            headers
                .set("Authorization", &format!("Bearer {}", self.config.api_key))
                .map_err(|e| format!("{e:?}"))?;
        }

        let response = fetch_post_response(&url, &headers, &body_str).await?;
        read_sse_stream(response, parse_openai_chunk, on_chunk).await
    }

    async fn stream_anthropic<F>(
        &self,
        messages: &[ChatMessage],
        on_chunk: F,
    ) -> Result<String, String>
    where
        F: Fn(String),
    {
        let body_str = build_anthropic_body(&self.config.model, messages, true);
        let url = self.config.endpoint();
        let headers = build_anthropic_headers(&self.config.api_key)?;
        let response = fetch_post_response(&url, &headers, &body_str).await?;
        read_sse_stream(response, parse_anthropic_chunk, on_chunk).await
    }
}

// ── SSE stream reader ──────────────────────────────────────────────────────────

async fn read_sse_stream<P, F>(response: Response, parse_chunk: P, on_text: F) -> Result<String, String>
where
    P: Fn(&str) -> Option<String>,
    F: Fn(String),
{
    let body = response.body().ok_or("No response body for streaming")?;
    let reader: ReadableStreamDefaultReader = body
        .get_reader()
        .dyn_into()
        .map_err(|_| "Failed to get ReadableStreamDefaultReader")?;

    let mut accumulated = String::new();
    let mut line_buf = String::new(); // handles chunks split across network packets

    loop {
        let chunk = JsFuture::from(reader.read())
            .await
            .map_err(|e| format!("Stream read error: {e:?}"))?;

        let done = js_sys::Reflect::get(&chunk, &JsValue::from_str("done"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        if done {
            break;
        }

        let value = js_sys::Reflect::get(&chunk, &JsValue::from_str("value"))
            .map_err(|e| format!("Stream value error: {e:?}"))?;

        let bytes = js_sys::Uint8Array::new(&value).to_vec();
        // from_utf8_lossy never panics — handles split UTF-8 sequences gracefully
        line_buf.push_str(&String::from_utf8_lossy(&bytes));

        // Drain complete lines from buffer
        while let Some(nl) = line_buf.find('\n') {
            let line = line_buf[..nl].trim_end_matches('\r').to_string();
            line_buf = line_buf[nl + 1..].to_string();

            if let Some(data) = line.strip_prefix("data: ") {
                if data == "[DONE]" {
                    break;
                }
                if let Some(text) = parse_chunk(data) {
                    accumulated.push_str(&text);
                    on_text(text);
                }
            }
        }
    }

    Ok(accumulated)
}

// ── Chunk parsers ──────────────────────────────────────────────────────────────

fn parse_openai_chunk(data: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    v["choices"][0]["delta"]["content"].as_str().map(str::to_string)
}

fn parse_anthropic_chunk(data: &str) -> Option<String> {
    let event: AnthropicSseEvent = serde_json::from_str(data).ok()?;
    if event.event_type != "content_block_delta" {
        return None;
    }
    let delta = event.delta?;
    if delta.delta_type.as_deref() == Some("text_delta") {
        delta.text
    } else {
        None
    }
}

// ── HTTP helpers ───────────────────────────────────────────────────────────────

fn build_anthropic_headers(api_key: &str) -> Result<Headers, String> {
    let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
    headers.set("Content-Type", "application/json").map_err(|e| format!("{e:?}"))?;
    headers.set("x-api-key", api_key).map_err(|e| format!("{e:?}"))?;
    headers.set("anthropic-version", "2023-06-01").map_err(|e| format!("{e:?}"))?;
    headers
        .set("anthropic-dangerous-direct-browser-access", "true")
        .map_err(|e| format!("{e:?}"))?;
    Ok(headers)
}

fn build_anthropic_body(model: &str, messages: &[ChatMessage], stream: bool) -> String {
    let anthropic_messages: Vec<serde_json::Value> = messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
        .collect();

    let system_msg = messages
        .iter()
        .find(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .unwrap_or("");

    serde_json::json!({
        "model": model,
        "max_tokens": 2048,
        "system": system_msg,
        "stream": stream,
        "messages": anthropic_messages,
    })
    .to_string()
}

/// Fetch POST and return the `Response` object (for streaming).
async fn fetch_post_response(url: &str, headers: &Headers, body: &str) -> Result<Response, String> {
    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_headers(headers);
    opts.set_body(&JsValue::from_str(body));

    let request =
        Request::new_with_str_and_init(url, &opts).map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("Fetch error: {e:?}"))?;

    let response: Response = resp_value.dyn_into().map_err(|_| "Not a Response")?;

    if !response.ok() {
        let status = response.status();
        let text = JsFuture::from(response.text().map_err(|e| format!("{e:?}"))?)
            .await
            .map_err(|e| format!("{e:?}"))?
            .as_string()
            .unwrap_or_default();
        return Err(format!("HTTP {status}: {text}"));
    }

    Ok(response)
}

/// Fetch POST and return the full response text (for non-streaming).
async fn fetch_post(url: &str, headers: &Headers, body: &str) -> Result<String, String> {
    let response = fetch_post_response(url, headers, body).await?;
    JsFuture::from(response.text().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))
        .map(|v| v.as_string().unwrap_or_default())
}
