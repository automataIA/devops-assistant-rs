use serde::{Deserialize, Serialize};

/// Chrome extension message protocol for communication between
/// popup, content script, and background service worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ExtMessage {
    /// Request to extract HTML from the active tab
    GetPageHtml,

    /// Response with the page's HTML content
    PageHtmlResult {
        html: String,
        url: String,
        title: String,
    },

    /// Request to inject content script and extract HTML
    InjectAndGetHtml,

    /// Generic error response
    Error {
        message: String,
    },
}
