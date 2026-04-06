// Storage key constants for chrome.storage and IndexedDB

// chrome.storage.local keys
pub const KEY_USER_ID: &str = "sre_user_id";
pub const KEY_SETTINGS: &str = "sre_settings";
pub const KEY_THEME: &str = "sre_theme";

// IndexedDB database name and version
pub const IDB_NAME: &str = "sre_agents_db";
pub const IDB_VERSION: u32 = 1;

// IndexedDB object store names
pub const STORE_CONVERSATIONS: &str = "conversations";
pub const STORE_MESSAGES: &str = "messages";
pub const STORE_SCHEMAS: &str = "schemas";
pub const STORE_VALIDATION_SESSIONS: &str = "validation_sessions";
pub const STORE_FEEDBACK: &str = "feedback";
