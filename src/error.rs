//! Domain error types for `izumi-alteration`.

use std::path::PathBuf;
use thiserror::Error;

/// Unified error type for configuration, specification, and pipeline operations.
#[derive(Debug, Error)]
pub enum AlterationError {
    /// Failed to read or write a filesystem path.
    #[error("i/o error at `{path}`")]
    Io {
        /// Filesystem path involved in the failure.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to parse a TOML configuration or thumbnail specification.
    #[error("failed to parse toml at `{path}`")]
    TomlParse {
        /// Path of the TOML file that failed to parse.
        path: PathBuf,
        /// Underlying TOML parser error (boxed to keep `AlterationError` small on the
        /// success path, avoiding `clippy::result_large_err`).
        #[source]
        source: Box<toml::de::Error>,
    },

    /// Configuration validation failed.
    #[error("invalid configuration: {reason}")]
    InvalidConfig {
        /// Human-readable description of the validation error.
        reason: String,
    },

    /// Thumbnail specification validation failed.
    #[error("invalid thumbnail spec `{name}`: {reason}")]
    InvalidSpec {
        /// Preset or specification name.
        name: String,
        /// Human-readable description of the validation error.
        reason: String,
    },

    /// A hex color string was not a valid `#RRGGBB` value.
    #[error("invalid hex color `{value}` (expected #RRGGBB)")]
    InvalidHexColor {
        /// The rejected color string.
        value: String,
    },

    /// A font file could not be read, registered, or none were found.
    #[error("font loading failed for `{path}`: {reason}")]
    Font {
        /// Directory or font file involved in the failure.
        path: PathBuf,
        /// Human-readable description of the font failure.
        reason: String,
    },

    /// Text layout or raster rendering through takumi failed.
    #[error("render failed: {reason}")]
    Render {
        /// Human-readable description of the render failure.
        reason: String,
    },

    /// An image asset or output file could not be decoded or encoded.
    #[error("image error at `{path}`: {reason}")]
    Image {
        /// Image path involved in the failure.
        path: PathBuf,
        /// Human-readable description of the image failure.
        reason: String,
    },
}

/// Convenience result alias using [`AlterationError`].
pub type Result<T> = std::result::Result<T, AlterationError>;
