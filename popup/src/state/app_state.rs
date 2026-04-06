use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use shared::llm::provider::LlmConfig;
use shared::models::conversation::{Conversation, Message};

#[derive(Clone)]
pub struct AppSettings {
    pub llm_config: LlmConfig,
    pub theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            llm_config: LlmConfig::default(),
            theme: "light".to_string(),
        }
    }
}

/// A YAML file saved as a reusable template (persisted in IndexedDB `schemas` store).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedTemplate {
    pub id: String,
    pub title: String,
    pub url: String,
    pub content: String,
    pub saved_at: String,
}

/// Lifecycle state of a page-import operation.
#[derive(Clone, PartialEq)]
pub enum ImportStatus {
    Idle,
    Importing,
    Success(String),
    Error(String),
}

#[derive(Clone)]
pub struct AppState {
    pub conversations: RwSignal<Vec<Conversation>>,
    pub current_conversation_id: RwSignal<Option<String>>,
    pub messages: RwSignal<Vec<Message>>,
    pub settings: RwSignal<AppSettings>,
    pub is_loading: RwSignal<bool>,
    pub user_id: RwSignal<String>,
    pub sidebar_open: RwSignal<bool>,
    pub active_view: RwSignal<ActiveView>,
    /// YAML text queued for the editor (set by PageImporter, consumed by YamlEditor).
    pub yaml_import: RwSignal<Option<String>>,
    /// Visual feedback for the import operation shown in the top-bar.
    pub import_status: RwSignal<ImportStatus>,
    /// In-memory list of saved templates (loaded from IndexedDB on demand).
    pub templates: RwSignal<Vec<SavedTemplate>>,
    /// Accumulates streaming text chunks from the LLM while a response is in flight.
    /// Cleared when the response is complete and moved into `messages`.
    pub streaming_content: RwSignal<String>,
}

#[derive(Clone, PartialEq)]
pub enum ActiveView {
    Chat,
    Settings,
    YamlValidator,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            conversations: RwSignal::new(Vec::new()),
            current_conversation_id: RwSignal::new(None),
            messages: RwSignal::new(Vec::new()),
            settings: RwSignal::new(AppSettings::default()),
            is_loading: RwSignal::new(false),
            user_id: RwSignal::new(uuid::Uuid::new_v4().to_string()),
            sidebar_open: RwSignal::new(false),
            active_view: RwSignal::new(ActiveView::Chat),
            yaml_import: RwSignal::new(None),
            import_status: RwSignal::new(ImportStatus::Idle),
            templates: RwSignal::new(Vec::new()),
            streaming_content: RwSignal::new(String::new()),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
