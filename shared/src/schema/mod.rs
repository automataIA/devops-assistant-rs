//! Schema registry and validation module
//!
//! This module provides JSON Schema-based validation for YAML configuration files,
//! replacing the previous struct-based approach with a more maintainable and
//! extensible system.
//!
//! ## Architecture
//!
//! - [`registry`] - Schema URL mapping and caching
//! - [`resolver`] - YAML type detection from content
//! - [`bundled`] - Embedded fallback schemas for offline mode
//!
//! ## Usage
//!
//! ```rust,ignore
//! use shared::schema::registry::SchemaRegistry;
//!
//! let mut registry = SchemaRegistry::new("1.30".to_string());
//! let schema = registry.get_schema("k8s/deployment").await?;
//! ```

pub mod bundled;
pub mod registry;
pub mod resolver;

pub use registry::SchemaRegistry;
pub use resolver::{YamlType, detect_type};
