//! Pure Rust IndexedDB implementation using rexie crate.
//!
//! This module replaces the JavaScript bridge for IndexedDB operations,
//! reducing JS code in the extension.

use rexie::{Index, KeyRange, ObjectStore, Rexie, Transaction, TransactionMode};
use serde::de::DeserializeOwned;
use shared::models::conversation::{Conversation, Feedback, Message};
use shared::models::validation::ValidationSession;
use shared::storage::{
    IDB_NAME, IDB_VERSION, STORE_CONVERSATIONS, STORE_FEEDBACK, STORE_MESSAGES, STORE_SCHEMAS,
    STORE_VALIDATION_SESSIONS,
};
use std::cell::RefCell;
use wasm_bindgen::JsValue;

thread_local! {
    static DB: RefCell<Option<Rexie>> = const { RefCell::new(None) };
}

/// Initialize the IndexedDB database.
/// Must be called once at application startup.
pub async fn init_db() -> Result<(), String> {
    let already_initialized = DB.with(|db| db.borrow().is_some());
    if already_initialized {
        return Ok(());
    }

    let rexie = Rexie::builder(IDB_NAME)
        .version(IDB_VERSION)
        .add_object_store(
            ObjectStore::new(STORE_CONVERSATIONS)
                .key_path("conversation_id")
                .add_index(Index::new("user_id", "user_id")),
        )
        .add_object_store(
            ObjectStore::new(STORE_MESSAGES)
                .key_path("message_id")
                .add_index(Index::new("conversation_id", "conversation_id")),
        )
        .add_object_store(ObjectStore::new(STORE_SCHEMAS).key_path("schema_id"))
        .add_object_store(ObjectStore::new(STORE_VALIDATION_SESSIONS).key_path("session_id"))
        .add_object_store(ObjectStore::new(STORE_FEEDBACK).key_path("message_id"))
        .build()
        .await
        .map_err(|e| format!("Failed to init IndexedDB: {e}"))?;

    DB.with(|db| {
        *db.borrow_mut() = Some(rexie);
    });

    Ok(())
}

/// Create a read-write transaction for the given stores.
/// The transaction is owned and can be used after the DB borrow is dropped.
fn create_rw_transaction(stores: &[&str]) -> Result<Transaction, String> {
    DB.with(|db_cell| {
        let borrow = db_cell.borrow();
        let db = borrow
            .as_ref()
            .ok_or_else(|| "IndexedDB not initialized. Call init_db() first.".to_string())?;

        db.transaction(stores, TransactionMode::ReadWrite)
            .map_err(|e| format!("Transaction error: {e}"))
    })
}

/// Create a read-only transaction for the given stores.
fn create_ro_transaction(stores: &[&str]) -> Result<Transaction, String> {
    DB.with(|db_cell| {
        let borrow = db_cell.borrow();
        let db = borrow
            .as_ref()
            .ok_or_else(|| "IndexedDB not initialized. Call init_db() first.".to_string())?;

        db.transaction(stores, TransactionMode::ReadOnly)
            .map_err(|e| format!("Transaction error: {e}"))
    })
}

/// Helper to convert JsValue to typed struct
fn from_jsvalue<T: DeserializeOwned>(value: JsValue) -> Result<T, String> {
    serde_wasm_bindgen::from_value(value).map_err(|e| format!("Deserialization error: {e}"))
}

// ============================================================================
// Conversations
// ============================================================================

pub async fn save_conversation(conv: &Conversation) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_CONVERSATIONS])?;
    let store = transaction
        .store(STORE_CONVERSATIONS)
        .map_err(|e| format!("Store error: {e}"))?;

    let value =
        serde_wasm_bindgen::to_value(conv).map_err(|e| format!("Serialization error: {e}"))?;

    store
        .put(&value, None)
        .await
        .map_err(|e| format!("Put error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

pub async fn load_conversations(user_id: &str) -> Result<Vec<Conversation>, String> {
    let transaction = create_ro_transaction(&[STORE_CONVERSATIONS])?;
    let store = transaction
        .store(STORE_CONVERSATIONS)
        .map_err(|e| format!("Store error: {e}"))?;

    let index = store
        .index("user_id")
        .map_err(|e| format!("Index error: {e}"))?;

    let key =
        KeyRange::only(&JsValue::from_str(user_id)).map_err(|e| format!("KeyRange error: {e}"))?;

    let results = index
        .get_all(Some(key), None)
        .await
        .map_err(|e| format!("GetAll error: {e}"))?;

    results.into_iter().map(from_jsvalue).collect()
}

pub async fn delete_conversation(conversation_id: &str) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_CONVERSATIONS])?;
    let store = transaction
        .store(STORE_CONVERSATIONS)
        .map_err(|e| format!("Store error: {e}"))?;

    store
        .delete(JsValue::from_str(conversation_id))
        .await
        .map_err(|e| format!("Delete error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

// ============================================================================
// Messages
// ============================================================================

pub async fn save_message(msg: &Message) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_MESSAGES])?;
    let store = transaction
        .store(STORE_MESSAGES)
        .map_err(|e| format!("Store error: {e}"))?;

    let value =
        serde_wasm_bindgen::to_value(msg).map_err(|e| format!("Serialization error: {e}"))?;

    store
        .put(&value, None)
        .await
        .map_err(|e| format!("Put error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

pub async fn load_messages(conversation_id: &str) -> Result<Vec<Message>, String> {
    let transaction = create_ro_transaction(&[STORE_MESSAGES])?;
    let store = transaction
        .store(STORE_MESSAGES)
        .map_err(|e| format!("Store error: {e}"))?;

    let index = store
        .index("conversation_id")
        .map_err(|e| format!("Index error: {e}"))?;

    let key = KeyRange::only(&JsValue::from_str(conversation_id))
        .map_err(|e| format!("KeyRange error: {e}"))?;

    let results = index
        .get_all(Some(key), None)
        .await
        .map_err(|e| format!("GetAll error: {e}"))?;

    results.into_iter().map(from_jsvalue).collect()
}

// ============================================================================
// Feedback
// ============================================================================

pub async fn save_feedback(fb: &Feedback) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_FEEDBACK])?;
    let store = transaction
        .store(STORE_FEEDBACK)
        .map_err(|e| format!("Store error: {e}"))?;

    let value =
        serde_wasm_bindgen::to_value(fb).map_err(|e| format!("Serialization error: {e}"))?;

    store
        .put(&value, None)
        .await
        .map_err(|e| format!("Put error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

// ============================================================================
// Validation Sessions
// ============================================================================

pub async fn save_validation_session(session: &ValidationSession) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_VALIDATION_SESSIONS])?;
    let store = transaction
        .store(STORE_VALIDATION_SESSIONS)
        .map_err(|e| format!("Store error: {e}"))?;

    let value = serde_wasm_bindgen::to_value(session)
        .map_err(|e| format!("Serialization error: {e}"))?;

    store
        .put(&value, None)
        .await
        .map_err(|e| format!("Put error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

pub async fn load_validation_session(
    session_id: &str,
) -> Result<Option<ValidationSession>, String> {
    let transaction = create_ro_transaction(&[STORE_VALIDATION_SESSIONS])?;
    let store = transaction
        .store(STORE_VALIDATION_SESSIONS)
        .map_err(|e| format!("Store error: {e}"))?;

    let result = store
        .get(JsValue::from_str(session_id))
        .await
        .map_err(|e| format!("Get error: {e}"))?;

    match result {
        Some(value) if !value.is_undefined() && !value.is_null() => {
            from_jsvalue(value).map(Some)
        }
        _ => Ok(None),
    }
}

// ============================================================================
// Schemas
// ============================================================================

pub async fn save_schema(schema_id: &str, title: &str, schema_json: &str) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_SCHEMAS])?;
    let store = transaction
        .store(STORE_SCHEMAS)
        .map_err(|e| format!("Store error: {e}"))?;

    let value = serde_json::json!({
        "schema_id": schema_id,
        "title": title,
        "schema_json": schema_json,
    });

    let js_value =
        serde_wasm_bindgen::to_value(&value).map_err(|e| format!("Serialization error: {e}"))?;

    store
        .put(&js_value, None)
        .await
        .map_err(|e| format!("Put error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}

pub async fn load_schemas() -> Result<Vec<serde_json::Value>, String> {
    let transaction = create_ro_transaction(&[STORE_SCHEMAS])?;
    let store = transaction
        .store(STORE_SCHEMAS)
        .map_err(|e| format!("Store error: {e}"))?;

    let results = store
        .get_all(None, None)
        .await
        .map_err(|e| format!("GetAll error: {e}"))?;

    results.into_iter().map(from_jsvalue).collect()
}

pub async fn delete_schema(schema_id: &str) -> Result<(), String> {
    let transaction = create_rw_transaction(&[STORE_SCHEMAS])?;
    let store = transaction
        .store(STORE_SCHEMAS)
        .map_err(|e| format!("Store error: {e}"))?;

    store
        .delete(JsValue::from_str(schema_id))
        .await
        .map_err(|e| format!("Delete error: {e}"))?;

    transaction
        .done()
        .await
        .map_err(|e| format!("Transaction commit error: {e}"))?;

    Ok(())
}
