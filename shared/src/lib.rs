//! # SRE Agents Shared Library
//!
//! This crate provides shared data models and utilities for the SRE Agents
//! Chrome extension, which validates and repairs configuration files for
//! DevOps tools.
//!
//! ## Supported Configuration Types
//!
//! - **Kubernetes**: Deployment, Service, ConfigMap, Secret, Ingress, HPA, CronJob, Job, PVC, NetworkPolicy, StatefulSet, DaemonSet, RBAC resources, ServiceAccount
//! - **CI/CD**: GitLab CI pipelines, GitHub Actions workflows
//! - **Containers**: Docker Compose files
//! - **Monitoring**: Prometheus and Alertmanager configurations
//! - **Configuration**: Helm values files, Ansible playbooks
//! - **API**: OpenAPI specifications
//!
//! ## Architecture
//!
//! The crate is organized into:
//! - [`error`] - Unified error types (`SreError`, `Result`)
//! - [`models`] - Data structures for each configuration type with validation
//! - [`llm`] - LLM client types and provider abstractions
//! - [`storage`] - Storage key constants for IndexedDB and chrome.storage
//! - [`messages`] - Message types for Chrome extension communication
//! - [`schema`] - JSON Schema registry and validation (new hybrid system)
//! - [`rules`] - Declarative rule engine for semantic warnings

pub mod error;
pub mod messages;
pub mod models;
pub mod llm;
pub mod storage;
pub mod schema;
pub mod rules;

pub use error::{Result, SreError};
