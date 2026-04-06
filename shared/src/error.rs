use thiserror::Error;

/// Unified error type for the SRE Agents application.
#[derive(Debug, Error)]
pub enum SreError {
    #[error("YAML parsing error: {0}")]
    YamlParse(String),

    #[error("JSON parsing error: {0}")]
    JsonParse(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Chrome bridge error: {0}")]
    ChromeBridge(String),

    #[error("LLM client error: {0}")]
    LlmClient(String),

    #[error("IO error: {0}")]
    Io(String),
}

/// Convenience alias for Result<T, SreError>.
pub type Result<T> = core::result::Result<T, SreError>;
