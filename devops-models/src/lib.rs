#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

pub mod error;
pub mod llm;
pub mod models;

pub use error::{DevopsError, Result};
