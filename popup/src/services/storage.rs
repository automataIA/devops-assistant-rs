//! Storage service for Chrome extension.
//!
//! This module provides:
//! - Chrome storage via JS bridge (for settings, user ID)
//! - IndexedDB via pure Rust using rexie crate

use wasm_bindgen::prelude::*;
use shared::models::conversation::{Conversation, Message, Feedback};
use shared::models::validation::ValidationSession;

use crate::services::idb_rexie;

// --- JS Bridge extern declarations for Chrome Storage only ---

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn chrome_storage_get(key: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(catch)]
    async fn chrome_storage_set(key: &str, value_json: &str) -> Result<JsValue, JsValue>;
}

fn js_err_to_string(e: JsValue) -> String {
    e.as_string().unwrap_or_else(|| format!("{e:?}"))
}

// ============================================================================
// Chrome Storage (settings, user ID) - still requires JS bridge
// ============================================================================

pub async fn get_setting(key: &str) -> Result<Option<String>, String> {
    let result = chrome_storage_get(key).await.map_err(js_err_to_string)?;
    let s = result.as_string();
    if s.as_deref() == Some("null") {
        Ok(None)
    } else {
        Ok(s)
    }
}

pub async fn set_setting(key: &str, value: &str) -> Result<(), String> {
    chrome_storage_set(key, value).await.map_err(js_err_to_string)?;
    Ok(())
}

/// Save the UI theme ("light" | "dark") to chrome.storage.
pub async fn save_theme(theme: &str) -> Result<(), String> {
    set_setting(shared::storage::KEY_THEME, theme).await
}

/// Load the previously saved UI theme. Returns `None` if never set.
pub async fn load_theme() -> Option<String> {
    get_setting(shared::storage::KEY_THEME).await.ok().flatten()
}

// ============================================================================
// IndexedDB - Pure Rust via rexie
// ============================================================================

/// Initialize IndexedDB. Must be called once at app startup.
pub async fn init_indexed_db() -> Result<(), String> {
    idb_rexie::init_db().await
}

// Conversations

pub async fn save_conversation(conv: &Conversation) -> Result<(), String> {
    idb_rexie::save_conversation(conv).await
}

pub async fn load_conversations(user_id: &str) -> Result<Vec<Conversation>, String> {
    idb_rexie::load_conversations(user_id).await
}

pub async fn delete_conversation(conversation_id: &str) -> Result<(), String> {
    idb_rexie::delete_conversation(conversation_id).await
}

// Messages

pub async fn save_message(msg: &Message) -> Result<(), String> {
    idb_rexie::save_message(msg).await
}

pub async fn load_messages(conversation_id: &str) -> Result<Vec<Message>, String> {
    idb_rexie::load_messages(conversation_id).await
}

// Feedback

pub async fn save_feedback(fb: &Feedback) -> Result<(), String> {
    idb_rexie::save_feedback(fb).await
}

// Validation Sessions

pub async fn save_validation_session(session: &ValidationSession) -> Result<(), String> {
    idb_rexie::save_validation_session(session).await
}

pub async fn load_validation_session(session_id: &str) -> Result<Option<ValidationSession>, String> {
    idb_rexie::load_validation_session(session_id).await
}

// Schemas

pub async fn save_schema(schema_id: &str, title: &str, schema_json: &str) -> Result<(), String> {
    idb_rexie::save_schema(schema_id, title, schema_json).await
}

pub async fn load_schemas() -> Result<Vec<serde_json::Value>, String> {
    idb_rexie::load_schemas().await
}

pub async fn delete_schema(schema_id: &str) -> Result<(), String> {
    idb_rexie::delete_schema(schema_id).await
}
