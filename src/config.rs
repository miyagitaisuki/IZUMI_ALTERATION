//! Application configuration loading and validation.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AlterationError, Result};

/// Default ComfyUI local endpoint.
pub const DEFAULT_COMFYUI_URL: &str = "http://127.0.0.1:8188";
/// Default output directory placed on drive `E:` to keep `C:` free.
pub const DEFAULT_OUTPUT_DIR: &str = "E:/AI/izumi-alteration-out";
/// Default cache directory placed on drive `E:`.
pub const DEFAULT_CACHE_DIR: &str = "E:/AI/izumi-alteration-out/cache";
/// Default fonts directory placed on drive `E:`.
pub const DEFAULT_FONTS_DIR: &str = "E:/AI/izumi-alteration-out/fonts";

/// Top-level runtime configuration loaded from `config.toml` and environment overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Local ComfyUI HTTP/WebSocket settings.
    pub comfyui: ComfyUiConfig,
    /// Directory layout for outputs, cache, fonts, presets, and workflows.
    pub paths: PathsConfig,
    /// Default thumbnail rendering dimensions and safe-zone geometry.
    pub render: RenderConfig,
}

/// ComfyUI connection and workflow template configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ComfyUiConfig {
    /// Base HTTP URL of the local ComfyUI server.
    pub base_url: String,
    /// Maximum seconds to wait for a single ComfyUI execution.
    pub timeout_secs: u64,
    /// Relative filename of the NetaYume text-to-image API workflow JSON.
    pub t2i_workflow: String,
    /// Relative filename of the background-removal API workflow JSON.
    pub remove_bg_workflow: String,
}

impl Default for ComfyUiConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_COMFYUI_URL.to_owned(),
            timeout_secs: 180,
            t2i_workflow: "netayume_t2i.api.json".to_owned(),
            remove_bg_workflow: "remove_bg.api.json".to_owned(),
        }
    }
}

/// Filesystem paths used by the CLI and MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathsConfig {
    /// Directory where final thumbnails and A/B variants are written.
    pub output_dir: PathBuf,
    /// Directory for intermediate assets and downloaded ComfyUI images.
    pub cache_dir: PathBuf,
    /// Directory containing local `.ttf`/`.otf` fonts for Vietnamese & Japanese text.
    pub fonts_dir: PathBuf,
    /// Directory containing `thumb.toml` layout presets.
    pub presets_dir: PathBuf,
    /// Directory containing ComfyUI API workflow templates.
    pub workflows_dir: PathBuf,
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from(DEFAULT_OUTPUT_DIR),
            cache_dir: PathBuf::from(DEFAULT_CACHE_DIR),
            fonts_dir: PathBuf::from(DEFAULT_FONTS_DIR),
            presets_dir: PathBuf::from("presets"),
            workflows_dir: PathBuf::from("workflows"),
        }
    }
}

/// Rendering defaults for YouTube 16:9 thumbnails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderConfig {
    /// Output thumbnail width in pixels.
    pub width: u32,
    /// Output thumbnail height in pixels.
    pub height: u32,
    /// Small preview width in pixels (YouTube sidebar legibility check).
    pub preview_width: u32,
    /// Width of the bottom-right YouTube duration badge safe zone in pixels.
    pub safe_zone_right_px: u32,
    /// Height of the bottom-right YouTube duration badge safe zone in pixels.
    pub safe_zone_bottom_px: u32,
    /// Default output image format (`png` or `webp`).
    pub default_format: OutputFormat,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            preview_width: 168,
            safe_zone_right_px: 230,
            safe_zone_bottom_px: 110,
            default_format: OutputFormat::Png,
        }
    }
}

/// Supported image export formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Lossless PNG output.
    Png,
    /// WebP output.
    Webp,
}

impl AppConfig {
    /// Load configuration from a TOML file if present, falling back to defaults when absent,
    /// then apply environment variable overrides (`IZUMI_COMFYUI_URL`, `IZUMI_OUTPUT_DIR`)
    /// and validate invariants.
    ///
    /// # Errors
    /// Returns [`AlterationError::Io`], [`AlterationError::TomlParse`], or
    /// [`AlterationError::InvalidConfig`] when loading or validation fails.
    pub fn load_or_default(path: Option<&Path>) -> Result<Self> {
        let mut cfg = match path {
            Some(p) if p.exists() => Self::from_file(p)?,
            Some(p) => {
                return Err(AlterationError::Io {
                    path: p.to_path_buf(),
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "config file not found",
                    ),
                });
            }
            None => {
                let default_path = Path::new("config.toml");
                if default_path.exists() {
                    Self::from_file(default_path)?
                } else {
                    Self::default()
                }
            }
        };

        cfg.apply_env_overrides();
        cfg.validate()?;
        Ok(cfg)
    }

    /// Parse configuration from an explicit TOML file path.
    ///
    /// # Errors
    /// Returns [`AlterationError::Io`] or [`AlterationError::TomlParse`].
    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path).map_err(|source| AlterationError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        toml::from_str(&raw).map_err(|source| AlterationError::TomlParse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
    }

    /// Apply optional environment overrides without mutating files on disk.
    pub fn apply_env_overrides(&mut self) {
        if let Ok(url) = std::env::var("IZUMI_COMFYUI_URL") {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                self.comfyui.base_url = trimmed.to_owned();
            }
        }
        if let Ok(out_dir) = std::env::var("IZUMI_OUTPUT_DIR") {
            let trimmed = out_dir.trim();
            if !trimmed.is_empty() {
                self.paths.output_dir = PathBuf::from(trimmed);
            }
        }
    }

    /// Validate all configuration invariants.
    ///
    /// # Errors
    /// Returns [`AlterationError::InvalidConfig`] if any field is empty, zero, or malformed.
    pub fn validate(&self) -> Result<()> {
        let url = self.comfyui.base_url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(AlterationError::InvalidConfig {
                reason: "comfyui.base_url must start with http:// or https://".to_owned(),
            });
        }
        if self.comfyui.timeout_secs == 0 {
            return Err(AlterationError::InvalidConfig {
                reason: "comfyui.timeout_secs must be greater than zero".to_owned(),
            });
        }
        if self.render.width == 0 || self.render.height == 0 {
            return Err(AlterationError::InvalidConfig {
                reason: "render.width and render.height must be greater than zero".to_owned(),
            });
        }
        if self.render.preview_width == 0 || self.render.preview_width > self.render.width {
            return Err(AlterationError::InvalidConfig {
                reason: "render.preview_width must be in 1..=render.width".to_owned(),
            });
        }
        if self.paths.output_dir.as_os_str().is_empty() {
            return Err(AlterationError::InvalidConfig {
                reason: "paths.output_dir cannot be empty".to_owned(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid_and_targets_drive_e() -> Result<()> {
        let cfg = AppConfig::default();
        cfg.validate()?;
        assert_eq!(cfg.comfyui.base_url, DEFAULT_COMFYUI_URL);
        assert!(cfg.paths.output_dir.to_string_lossy().starts_with("E:/"));
        assert_eq!(cfg.render.width, 1280);
        assert_eq!(cfg.render.height, 720);
        assert_eq!(cfg.render.preview_width, 168);
        Ok(())
    }

    #[test]
    fn invalid_url_is_rejected() {
        let mut cfg = AppConfig::default();
        cfg.comfyui.base_url = "ftp://localhost:8188".to_owned();
        assert!(matches!(
            cfg.validate(),
            Err(AlterationError::InvalidConfig { .. })
        ));
    }

    #[test]
    fn zero_dimensions_are_rejected() {
        let mut cfg = AppConfig::default();
        cfg.render.width = 0;
        assert!(matches!(
            cfg.validate(),
            Err(AlterationError::InvalidConfig { .. })
        ));
    }
}
