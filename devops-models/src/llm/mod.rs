//! LLM client types and provider abstractions.
//!
//! These are pure data types — no HTTP, no browser APIs, no WASM dependencies.
//!
//! ## Modules
//!
//! - [`types`] — `ChatMessage`, `ChatRequest`, `ChatResponse`, `AnthropicResponse`, SSE types
//! - [`provider`] — `LlmProvider` enum, `LlmConfig` with endpoint resolution

// Wire-format structs mirroring LLM API schemas — field names match the JSON protocol.
#[allow(missing_docs)]
pub mod types;
pub mod provider;

pub use provider::{LlmConfig, LlmProvider};
pub use types::{AnthropicResponse, ChatMessage, ChatRequest, ChatResponse};
