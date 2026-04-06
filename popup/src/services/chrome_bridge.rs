use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn get_page_html() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(catch)]
    async fn write_to_clipboard(text: &str) -> Result<JsValue, JsValue>;
}

/// Write text to the system clipboard via the browser Clipboard API.
pub async fn copy_to_clipboard(text: &str) -> Result<(), String> {
    write_to_clipboard(text)
        .await
        .map(|_| ())
        .map_err(|e| e.as_string().unwrap_or_else(|| "Clipboard write failed".to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageContent {
    pub html: String,
    /// Plain text of the page body (document.body.innerText).
    /// For raw file pages (GitHub/GitLab raw URLs) this IS the file content.
    #[serde(default)]
    pub text: String,
    pub url: String,
    pub title: String,
}

pub async fn extract_page() -> Result<PageContent, String> {
    let result = get_page_html()
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))?;
    let json_str = result
        .as_string()
        .ok_or_else(|| "Response is not a string".to_string())?;
    // Surface explicit error payloads from the background service worker
    // before attempting to deserialize as PageContent.
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json_str)
        && let Some(err) = val.get("error").and_then(|e| e.as_str())
    {
        return Err(err.to_string());
    }
    serde_json::from_str(&json_str).map_err(|e| e.to_string())
}
