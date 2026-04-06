use wasm_bindgen::prelude::*;
use web_sys::window;

/// Extract the current page's HTML, URL, and title.
/// Called from the background service worker via chrome.scripting.executeScript.
#[wasm_bindgen]
pub fn extract_page_html() -> Result<String, JsValue> {
    let win = window().ok_or_else(|| JsValue::from_str("no window"))?;
    let doc = win.document().ok_or_else(|| JsValue::from_str("no document"))?;

    let body = doc.body().ok_or_else(|| JsValue::from_str("no body"))?;
    let html = body.inner_html();
    let url = win.location().href().unwrap_or_default();
    let title = doc.title();

    let result = serde_json::json!({
        "html": html,
        "url": url,
        "title": title,
    });

    Ok(result.to_string())
}
