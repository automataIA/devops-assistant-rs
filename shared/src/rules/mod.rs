//! Declarative rule engine for semantic validation
//!
//! This module provides a YAML-based rule engine for defining best-practice
//! warnings and semantic checks that go beyond JSON Schema validation.
//!
//! ## Rule Format
//!
//! Rules are defined in YAML with JSONPath conditions:
//!
//! ```yaml
//! rules:
//!   - id: k8s/replicas-1
//!     condition: '$.spec.replicas == 1'
//!     severity: warning
//!     message: 'replicas=1 — consider >=2 for high availability'
//! ```

pub mod engine;
pub mod loader;

pub use engine::{Rule, RuleEngine, RuleCondition};
pub use loader::{load_builtin_rules, load_rules_for_type};
