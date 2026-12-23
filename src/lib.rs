//! Pure Rust headless YouTube thumbnail generator and MCP server powered by local NetaYume.

pub mod config;
pub mod error;
pub mod render;
pub mod spec;

pub use config::AppConfig;
pub use error::{AlterationError, Result};
pub use render::{ComposeAssets, ComposeOutput, FontSet, compose_thumbnail, render_text_spike};
pub use spec::ThumbnailSpec;
