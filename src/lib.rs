//! Pure Rust headless YouTube thumbnail generator and MCP server powered by local NetaYume.

pub mod config;
pub mod error;
pub mod spec;

pub use config::AppConfig;
pub use error::{AlterationError, Result};
pub use spec::ThumbnailSpec;
