//! Declarative `thumb.toml` specification and preset loader.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AlterationError, Result};

/// Supported `thumb.toml` schema version.
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// Full declarative specification for a YouTube thumbnail layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThumbnailSpec {
    /// Schema version (must equal [`SUPPORTED_SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Unique preset or project identifier.
    pub name: String,
    /// Short human-readable summary of the layout.
    #[serde(default)]
    pub description: String,
    /// Canvas dimensions and fallback background color.
    pub canvas: CanvasSpec,
    /// Foreground character/subject placement and sticker outline styling.
    pub subject: SubjectSpec,
    /// Primary Vietnamese/Japanese headline styling and placement.
    pub headline: HeadlineSpec,
    /// Optional corner or top badge (e.g. `JLPT N2`, `MINNA N4`).
    #[serde(default)]
    pub badge: Option<BadgeSpec>,
}

/// Canvas dimensions and base background properties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasSpec {
    /// Width in pixels (standard YouTube: `1280`).
    pub width: u32,
    /// Height in pixels (standard YouTube: `720`).
    pub height: u32,
    /// Fallback solid hex color (`#RRGGBB`) when no background image is supplied.
    pub background_color: String,
}

/// Horizontal placement hint for the main anime character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    /// Character anchored on the left side.
    Left,
    /// Character anchored on the right side.
    Right,
    /// Character anchored in the center.
    Center,
    /// No character layer.
    None,
}

/// Foreground subject geometry and sticker/glow effects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectSpec {
    /// Coarse horizontal placement.
    pub placement: Placement,
    /// Center X coordinate in percentage of canvas width (`0.0..=100.0`).
    pub x_percent: f32,
    /// Center Y coordinate in percentage of canvas height (`0.0..=100.0`).
    pub y_percent: f32,
    /// Uniform scale multiplier (`> 0.0`).
    pub scale: f32,
    /// Outside sticker outline thickness in pixels.
    #[serde(default)]
    pub sticker_outline_px: u32,
    /// Hex color for the outside sticker outline (`#RRGGBB`).
    #[serde(default = "default_white_hex")]
    pub sticker_outline_color: String,
    /// Outer glow blur radius in pixels.
    #[serde(default)]
    pub glow_radius_px: u32,
    /// Hex color for the outer glow (`#RRGGBB`).
    #[serde(default = "default_white_hex")]
    pub glow_color: String,
}

/// Primary headline and optional subtext typography settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeadlineSpec {
    /// Main display text (Vietnamese and/or Japanese).
    pub text: String,
    /// Optional secondary line beneath the headline.
    #[serde(default)]
    pub subtext: String,
    /// Anchor X coordinate in percentage (`0.0..=100.0`).
    pub x_percent: f32,
    /// Anchor Y coordinate in percentage (`0.0..=100.0`).
    pub y_percent: f32,
    /// Maximum text box width in percentage (`1.0..=100.0`).
    pub max_width_percent: f32,
    /// Preferred font family name.
    pub font_family: String,
    /// Base font size in pixels.
    pub font_size_px: u32,
    /// Text fill hex color (`#RRGGBB`).
    pub fill_color: String,
    /// Text outside stroke hex color (`#RRGGBB`).
    pub stroke_color: String,
    /// Text stroke width in pixels.
    pub stroke_width_px: u32,
    /// Hard drop shadow offset in pixels.
    #[serde(default)]
    pub shadow_offset_px: u32,
}

/// Compact pill badge displayed on the thumbnail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BadgeSpec {
    /// Short badge label.
    pub text: String,
    /// Anchor X coordinate in percentage (`0.0..=100.0`).
    pub x_percent: f32,
    /// Anchor Y coordinate in percentage (`0.0..=100.0`).
    pub y_percent: f32,
    /// Pill background hex color (`#RRGGBB`).
    pub bg_color: String,
    /// Pill text hex color (`#RRGGBB`).
    pub text_color: String,
}

fn default_white_hex() -> String {
    "#FFFFFF".to_owned()
}

/// Returns `true` when `value` is a strict 6-digit hex color `#RRGGBB`.
#[must_use]
pub fn is_valid_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

impl ThumbnailSpec {
    /// Load and validate a `thumb.toml` specification from disk.
    ///
    /// # Errors
    /// Returns [`AlterationError::Io`], [`AlterationError::TomlParse`], or
    /// [`AlterationError::InvalidSpec`].
    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path).map_err(|source| AlterationError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let spec: Self = toml::from_str(&raw).map_err(|source| AlterationError::TomlParse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })?;
        spec.validate()?;
        Ok(spec)
    }

    /// Validate all structural, numeric, and color invariants of the specification.
    ///
    /// # Errors
    /// Returns [`AlterationError::InvalidSpec`] when any field is out of range or malformed.
    pub fn validate(&self) -> Result<()> {
        let err = |reason: &str| AlterationError::InvalidSpec {
            // CLONE_REASON: error variant owns spec name for diagnostic reporting
            name: self.name.clone(),
            reason: reason.to_owned(),
        };

        if self.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(err("unsupported schema_version (expected 1)"));
        }
        if self.name.trim().is_empty() {
            return Err(err("name cannot be empty"));
        }
        if self.canvas.width == 0 || self.canvas.height == 0 {
            return Err(err("canvas dimensions must be greater than zero"));
        }
        if !is_valid_hex_color(&self.canvas.background_color) {
            return Err(err("canvas.background_color must be #RRGGBB"));
        }
        if !(0.0..=100.0).contains(&self.subject.x_percent)
            || !(0.0..=100.0).contains(&self.subject.y_percent)
        {
            return Err(err("subject coordinates must be within 0.0..=100.0"));
        }
        if !self.subject.scale.is_finite() || self.subject.scale <= 0.0 {
            return Err(err("subject.scale must be a positive finite number"));
        }
        if !is_valid_hex_color(&self.subject.sticker_outline_color)
            || !is_valid_hex_color(&self.subject.glow_color)
        {
            return Err(err("subject outline/glow colors must be #RRGGBB"));
        }
        if self.headline.text.trim().is_empty() {
            return Err(err("headline.text cannot be empty"));
        }
        if self.headline.font_size_px == 0 {
            return Err(err("headline.font_size_px must be greater than zero"));
        }
        if !(1.0..=100.0).contains(&self.headline.max_width_percent) {
            return Err(err("headline.max_width_percent must be within 1.0..=100.0"));
        }
        if !is_valid_hex_color(&self.headline.fill_color)
            || !is_valid_hex_color(&self.headline.stroke_color)
        {
            return Err(err("headline colors must be #RRGGBB"));
        }
        if let Some(badge) = &self.badge {
            if badge.text.trim().is_empty() {
                return Err(err("badge.text cannot be empty when badge is present"));
            }
            if !is_valid_hex_color(&badge.bg_color) || !is_valid_hex_color(&badge.text_color) {
                return Err(err("badge colors must be #RRGGBB"));
            }
        }
        Ok(())
    }
}

/// Load and validate all `.toml` presets inside `dir`, sorted deterministically by name.
///
/// # Errors
/// Returns [`AlterationError::Io`], [`AlterationError::TomlParse`], or
/// [`AlterationError::InvalidSpec`].
pub fn load_presets_dir(dir: &Path) -> Result<Vec<ThumbnailSpec>> {
    let entries = fs::read_dir(dir).map_err(|source| AlterationError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    let mut specs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| AlterationError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            specs.push(ThumbnailSpec::from_file(&path)?);
        }
    }
    specs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(specs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_presets_all_parse_and_validate() -> Result<()> {
        let presets = load_presets_dir(Path::new("presets"))?;
        assert!(
            presets.len() >= 4,
            "expected at least 4 bundled presets, got {}",
            presets.len()
        );
        for spec in &presets {
            assert_eq!(spec.canvas.width, 1280);
            assert_eq!(spec.canvas.height, 720);
        }
        Ok(())
    }

    #[test]
    fn hex_color_validation_handles_edge_cases() {
        assert!(is_valid_hex_color("#FFFFFF"));
        assert!(is_valid_hex_color("#0a1b2c"));
        assert!(!is_valid_hex_color("FFFFFF"));
        assert!(!is_valid_hex_color("#FFF"));
        assert!(!is_valid_hex_color("#GGGGGG"));
        assert!(!is_valid_hex_color(""));
    }

    #[test]
    fn empty_headline_is_rejected() -> Result<()> {
        let mut spec = ThumbnailSpec::from_file(Path::new("presets/character_left.toml"))?;
        spec.headline.text = "   ".to_owned();
        assert!(matches!(
            spec.validate(),
            Err(AlterationError::InvalidSpec { .. })
        ));
        Ok(())
    }
}
