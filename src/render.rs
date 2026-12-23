//! Offline 1280×720 thumbnail compositor.
//!
//! The text layer (headline with outer stroke, subtext, badge pill) is laid out and
//! rasterised by [`takumi`] from HTML + CSS, then composited with pure-Rust image
//! operations: background cover-fit, character sticker outline (alpha dilation through
//! a squared Euclidean distance transform), outer glow (separable box blur), the
//! bottom-right YouTube safe-zone overlay, and the 168px sidebar preview.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use serde::Serialize;
use takumi::prelude::{
    FontResource, Fonts, FromHtmlOptions, GenericFamily, RenderOptions, StylePresets, StyleSheet,
    Viewport,
};
use takumi::{parse_html, render, uncovered_characters};

use crate::config::{OutputFormat, RenderConfig};
use crate::error::{AlterationError, Result};
use crate::spec::{
    BadgeAnchor, BadgeSpec, CanvasOverlay, Placement, TextAlign, ThumbnailSpec, is_valid_hex_color,
};

/// Font files probed in the Windows system font directory (resolved from `%WINDIR%`).
///
/// Order matters: the first registered font becomes the generic `sans-serif` face, and
/// later families act as per-glyph fallbacks (Latin/Vietnamese from Segoe UI, Kanji from
/// Noto Sans JP / Yu Gothic).
const SYSTEM_FONT_FILES: &[&str] = &[
    "NotoSansJP-VF.ttf",
    "seguibl.ttf",
    "segoeuib.ttf",
    "segoeui.ttf",
    "ariblk.ttf",
    "YuGothB.ttc",
    "YuGothM.ttc",
    "meiryo.ttc",
    "arialbd.ttf",
    "arial.ttf",
];

/// Fallback families appended to a CSS `font-family` stack when they were registered.
const FALLBACK_FAMILIES: &[&str] = &["Segoe UI", "Noto Sans JP", "Yu Gothic", "Meiryo", "Arial"];

/// Character layer height as a fraction of the canvas height at `scale = 1.0`.
const CHARACTER_HEIGHT_RATIO: f32 = 0.86;
/// Glow opacity as a percentage of the blurred sticker mask.
const GLOW_OPACITY_PERCENT: u32 = 85;

/// A loaded font registry plus the family names it can serve.
#[derive(Clone)]
pub struct FontSet {
    fonts: Fonts,
    families: Vec<String>,
}

impl FontSet {
    /// Register fonts from `fonts_dir` (`.ttf`, `.otf`, `.ttc`) and, as fallback, the
    /// preferred system fonts found under `%WINDIR%\Fonts`.
    ///
    /// # Errors
    /// Returns [`AlterationError::Io`] when a candidate font file cannot be read,
    /// [`AlterationError::Font`] when registration fails or no font is available.
    pub fn load(fonts_dir: &Path) -> Result<Self> {
        let mut fonts = Fonts::default();
        let mut families = BTreeSet::new();
        let mut needs_generic = true;

        if fonts_dir.is_dir() {
            let mut files = font_files_in(fonts_dir)?;
            files.sort();
            for path in files {
                let generic = needs_generic.then_some(GenericFamily::SANS_SERIF);
                register_font_file(&mut fonts, &mut families, &path, generic)?;
                needs_generic = false;
            }
        }

        if let Some(dir) = system_fonts_dir() {
            for name in SYSTEM_FONT_FILES {
                let path = dir.join(name);
                if path.is_file() {
                    let generic = needs_generic.then_some(GenericFamily::SANS_SERIF);
                    register_font_file(&mut fonts, &mut families, &path, generic)?;
                    needs_generic = false;
                }
            }
        }

        if families.is_empty() {
            return Err(AlterationError::Font {
                path: fonts_dir.to_path_buf(),
                reason:
                    "no usable .ttf/.otf/.ttc font found in fonts_dir or the system font directory"
                        .to_owned(),
            });
        }

        Ok(Self {
            fonts,
            families: families.into_iter().collect(),
        })
    }

    /// Family names currently registered, in deterministic order.
    #[must_use]
    pub fn families(&self) -> &[String] {
        &self.families
    }

    /// Build a CSS `font-family` stack: `preferred` first, then known fallbacks.
    #[must_use]
    pub fn font_stack(&self, preferred: &str) -> String {
        let mut stack: Vec<String> = Vec::new();
        push_family(&mut stack, &self.families, preferred);
        for name in FALLBACK_FAMILIES {
            push_family(&mut stack, &self.families, name);
        }
        for name in &self.families {
            push_family(&mut stack, &self.families, name);
        }
        stack.push("sans-serif".to_owned());
        stack.join(", ")
    }
}

/// Add `name` (quoted) to `stack` when it is registered and not already present.
fn push_family(stack: &mut Vec<String>, families: &[String], name: &str) {
    let registered = families.iter().any(|f| f.eq_ignore_ascii_case(name));
    let present = stack.iter().any(|f| f.eq_ignore_ascii_case(name));
    if registered && !present {
        stack.push(format!("\"{name}\""));
    }
}

/// Register one font file, collecting the family names it provides.
fn register_font_file(
    fonts: &mut Fonts,
    families: &mut BTreeSet<String>,
    path: &Path,
    generic: Option<GenericFamily>,
) -> Result<()> {
    let bytes = fs::read(path).map_err(|source| AlterationError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut resource = FontResource::new(bytes);
    if let Some(family) = generic {
        resource = resource.generic_family(family);
    }
    let registered = fonts
        .register(resource)
        .map_err(|source| AlterationError::Font {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?;
    for family in registered {
        families.insert(family.name);
    }
    Ok(())
}

/// List `.ttf`, `.otf`, and `.ttc` files directly inside `dir`.
fn font_files_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = fs::read_dir(dir).map_err(|source| AlterationError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| AlterationError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let is_font = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("ttf")
                    || ext.eq_ignore_ascii_case("otf")
                    || ext.eq_ignore_ascii_case("ttc")
            });
        if is_font && path.is_file() {
            files.push(path);
        }
    }
    Ok(files)
}

/// Resolve the Windows system font directory from the environment (never hardcoded).
fn system_fonts_dir() -> Option<PathBuf> {
    let root = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot"))?;
    let dir = PathBuf::from(root).join("Fonts");
    dir.is_dir().then_some(dir)
}

/// Optional raster assets composited under the text layer.
#[derive(Debug, Default, Clone)]
pub struct ComposeAssets {
    /// Background photo/illustration; cover-fitted to the canvas when present.
    pub background: Option<PathBuf>,
    /// Transparent PNG character cut-out that receives the sticker outline and glow.
    pub character: Option<PathBuf>,
}

/// Result of one `compose_thumbnail` run.
#[derive(Debug, Clone, Serialize)]
pub struct ComposeOutput {
    /// Preset name from the `thumb.toml`.
    pub preset: String,
    /// Main thumbnail file.
    pub main_path: PathBuf,
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Output format label (`png` or `webp`).
    pub format: String,
    /// Copy with the bottom-right YouTube badge zone highlighted.
    pub safe_zone_path: PathBuf,
    /// Sidebar preview rendered at `preview_width`.
    pub preview_path: PathBuf,
    /// Width of the sidebar preview in pixels.
    pub preview_width: u32,
    /// Characters that no registered font could draw.
    pub uncovered_chars: Vec<String>,
}

/// Report from the Vietnamese diacritics + Kanji stroke spike.
#[derive(Debug, Clone, Serialize)]
pub struct SpikeReport {
    /// Written PNG path.
    pub path: PathBuf,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Characters that no registered font could draw.
    pub uncovered_chars: Vec<String>,
    /// Registered font families.
    pub families: Vec<String>,
}

/// Compose one 1280×720 thumbnail from `spec`, writing the main image plus the
/// `_safe_zone` debug copy and the `_168px` sidebar preview into `out_dir`.
///
/// # Errors
/// Returns [`AlterationError::Image`] for unreadable assets, [`AlterationError::Render`]
/// for layout/raster failures, and [`AlterationError::Io`] for output write failures.
pub fn compose_thumbnail(
    spec: &ThumbnailSpec,
    render_cfg: &RenderConfig,
    fonts: &FontSet,
    assets: &ComposeAssets,
    out_dir: &Path,
    stem: &str,
    format: OutputFormat,
) -> Result<ComposeOutput> {
    let (width, height) = (spec.canvas.width, spec.canvas.height);
    spec.validate()?;

    let mut canvas = match &assets.background {
        Some(path) => load_background(path, width, height)?,
        None => RgbaImage::from_pixel(
            width,
            height,
            parse_hex_color(&spec.canvas.background_color)?,
        ),
    };

    if let Some(overlay) = &spec.canvas.overlay {
        draw_fade_overlay(&mut canvas, overlay)?;
    }

    // `placement = "none"` means the preset declares no character layer at all.
    if spec.subject.placement != Placement::None
        && let Some(path) = &assets.character
    {
        let layer = prepare_character_layer(path, spec, height)?;
        let (layer_w, layer_h) = layer.dimensions();
        let center_x = spec.subject.x_percent / 100.0 * width as f32;
        let center_y = spec.subject.y_percent / 100.0 * height as f32;
        let dx = (center_x - layer_w as f32 / 2.0).round() as i64;
        let dy = (center_y - layer_h as f32 / 2.0).round() as i64;
        imageops::overlay(&mut canvas, &layer, dx, dy);
    }

    let (text_layer, uncovered) = render_text_layer(spec, fonts)?;
    imageops::overlay(&mut canvas, &text_layer, 0, 0);

    fs::create_dir_all(out_dir).map_err(|source| AlterationError::Io {
        path: out_dir.to_path_buf(),
        source,
    })?;

    let extension = match format {
        OutputFormat::Png => "png",
        OutputFormat::Webp => "webp",
    };
    let main_path = out_dir.join(format!("{stem}.{extension}"));
    save_image(&canvas, &main_path, format)?;

    let mut safe_zone = canvas.clone();
    draw_safe_zone_warning(
        &mut safe_zone,
        render_cfg.safe_zone_right_px,
        render_cfg.safe_zone_bottom_px,
    );
    let safe_zone_path = out_dir.join(format!("{stem}_safe_zone.{extension}"));
    save_image(&safe_zone, &safe_zone_path, format)?;

    let preview = render_preview(&canvas, render_cfg.preview_width);
    let preview_path = out_dir.join(format!("{stem}_{}px.png", render_cfg.preview_width));
    save_image(&preview, &preview_path, OutputFormat::Png)?;

    Ok(ComposeOutput {
        preset: spec.name.clone(),
        main_path,
        width,
        height,
        format: extension.to_owned(),
        safe_zone_path,
        preview_path,
        preview_width: render_cfg.preview_width,
        uncovered_chars: uncovered.iter().map(|c| c.to_string()).collect(),
    })
}

/// Render the diacritics + Kanji stroke spike: `ệ ổ ữ ắ ồ` mixed with dense Kanji
/// (`縁 取 文法`) under a thick `-webkit-text-stroke` with `paint-order: stroke fill`
/// and `stroke-linejoin: round`.
///
/// # Errors
/// Returns [`AlterationError::Render`] / [`AlterationError::Image`] on failure.
pub fn render_text_spike(
    fonts: &FontSet,
    out_path: &Path,
    width: u32,
    height: u32,
) -> Result<SpikeReport> {
    let stack = fonts.font_stack("Noto Sans JP");
    let mut css = String::new();
    css.push_str("* { box-sizing: border-box; margin: 0px; padding: 0px; }\n");
    css.push_str(&format!(
        ".stage {{ position: absolute; left: 0px; top: 0px; width: {width}px; height: {height}px; }}\n"
    ));
    css.push_str(&format!(
        ".line {{ position: absolute; left: 40px; width: {}px; text-align: center; font-family: {stack}; font-weight: 800; color: #FFE94D; -webkit-text-stroke: 9px #FF2D55; paint-order: stroke fill; stroke-linejoin: round; }}\n",
        width.saturating_sub(80)
    ));
    css.push_str(".l0 { top: 14px; font-size: 92px; }\n");
    css.push_str(".l1 { top: 170px; font-size: 128px; }\n");
    css.push_str(".l2 { top: 340px; font-size: 62px; }\n");
    css.push_str(".l3 { top: 440px; font-size: 64px; }\n");
    css.push_str(".l4 { top: 535px; font-size: 60px; }\n");

    let html = "<div class=\"stage\">\
        <div class=\"line l0\">Tiếng Việt: ệ ổ ữ ắ ồ</div>\
        <div class=\"line l1\">縁 取 文法</div>\
        <div class=\"line l2\">Học dễ hiểu ở ệ ổ ữ ắ ồ — Nhớ trong 30 giây</div>\
        <div class=\"line l3\">縁を見取る文法・取り扱い注意</div>\
        <div class=\"line l4\">PHÂN BIỆT わけ vs はず — ữ ổ ệ ắ ồ</div>\
        </div>";

    let (layer, uncovered) = render_html_layer(html, &css, fonts, width, height)?;
    let mut canvas = RgbaImage::from_pixel(width, height, Rgba([0x12, 0x18, 0x26, 0xFF]));
    imageops::overlay(&mut canvas, &layer, 0, 0);
    save_image(&canvas, out_path, OutputFormat::Png)?;

    Ok(SpikeReport {
        path: out_path.to_path_buf(),
        width,
        height,
        uncovered_chars: uncovered.iter().map(|c| c.to_string()).collect(),
        families: fonts.families().to_vec(),
    })
}

/// Render the badge + headline + subtext of `spec` into a transparent canvas-sized layer.
///
/// # Errors
/// Returns [`AlterationError::Render`] when HTML/CSS parsing or rasterisation fails.
pub fn render_text_layer(spec: &ThumbnailSpec, fonts: &FontSet) -> Result<(RgbaImage, Vec<char>)> {
    let (width, height) = (spec.canvas.width, spec.canvas.height);
    let (html, css) = build_text_layer(spec, fonts);
    render_html_layer(&html, &css, fonts, width, height)
}

/// Lay out and rasterise an HTML fragment with its stylesheet into an RGBA image.
fn render_html_layer(
    html: &str,
    css: &str,
    fonts: &FontSet,
    width: u32,
    height: u32,
) -> Result<(RgbaImage, Vec<char>)> {
    let html_options = FromHtmlOptions::builder()
        .presets(StylePresets::chromium())
        .build();
    let parsed = parse_html(html, html_options).map_err(|source| AlterationError::Render {
        reason: format!("html parse failed: {source:?}"),
    })?;
    let mut sheet_css = parsed.css.join("\n");
    if !sheet_css.is_empty() {
        sheet_css.push('\n');
    }
    sheet_css.push_str(css);
    let sheet = StyleSheet::parse(&sheet_css).map_err(|source| AlterationError::Render {
        reason: format!("stylesheet parse failed: {source:?}"),
    })?;

    let uncovered = uncovered_characters(
        RenderOptions::builder()
            .viewport(Viewport::new((width, height)))
            .node(parsed.node.clone())
            .fonts(&fonts.fonts)
            .stylesheet(sheet.clone().into())
            .build(),
    )
    .map_err(|source| AlterationError::Render {
        reason: format!("uncovered-character scan failed: {source}"),
    })?;

    let bitmap = render(
        RenderOptions::builder()
            .viewport(Viewport::new((width, height)))
            .node(parsed.node)
            .fonts(&fonts.fonts)
            .stylesheet(sheet.into())
            .build(),
    )
    .map_err(|source| AlterationError::Render {
        reason: format!("raster render failed: {source}"),
    })?;

    let (bitmap_w, bitmap_h) = (bitmap.width(), bitmap.height());
    let image = RgbaImage::from_raw(bitmap_w, bitmap_h, bitmap.into_raw()).ok_or_else(|| {
        AlterationError::Render {
            reason: format!("takumi bitmap buffer mismatch ({bitmap_w}x{bitmap_h})"),
        }
    })?;
    Ok((image, uncovered))
}

/// Build the HTML fragment and CSS for a preset's text layer.
#[must_use]
pub fn build_text_layer(spec: &ThumbnailSpec, fonts: &FontSet) -> (String, String) {
    let width = spec.canvas.width as f32;
    let height = spec.canvas.height as f32;
    let stack = fonts.font_stack(&spec.headline.font_family);
    let headline = &spec.headline;

    let box_width = (headline.max_width_percent / 100.0 * width).max(1.0);
    let (left, text_align) = match headline.align {
        TextAlign::Left => (headline.x_percent / 100.0 * width, "left"),
        TextAlign::Center => (
            headline.x_percent / 100.0 * width - box_width / 2.0,
            "center",
        ),
    };
    let top = headline.y_percent / 100.0 * height;
    let shadow = headline.shadow_offset_px;

    let mut css = String::new();
    css.push_str("* { box-sizing: border-box; margin: 0px; padding: 0px; }\n");
    css.push_str(&format!(
        ".stage {{ position: absolute; left: 0px; top: 0px; width: {width}px; height: {height}px; }}\n"
    ));
    css.push_str(&format!(
        ".textbox {{ position: absolute; left: {left:.1}px; top: {top:.1}px; width: {box_width:.1}px; text-align: {text_align}; }}\n"
    ));
    css.push_str(&format!(
        ".headline {{ font-family: {stack}; font-weight: {}; font-size: {}px; line-height: {:.2}; color: {}; -webkit-text-stroke: {}px {}; paint-order: stroke fill; stroke-linejoin: round; text-shadow: {shadow}px {shadow}px 0px rgba(0, 0, 0, 0.6); text-align: {text_align}; text-wrap: balance; }}\n",
        headline.font_weight,
        headline.font_size_px,
        headline.line_height,
        headline.fill_color,
        headline.stroke_width_px,
        headline.stroke_color
    ));
    css.push_str(&format!(
        ".hline {{ display: block; color: {}; }}\n",
        headline.fill_color
    ));

    let uses_lines = !headline.lines.is_empty();
    if uses_lines {
        for (index, line) in headline.lines.iter().enumerate() {
            if let Some(color) = &line.fill_color {
                css.push_str(&format!(".hl{index} {{ color: {color}; }}\n"));
            }
        }
    }

    let subtext = headline.subtext.trim();
    if !subtext.is_empty() {
        let sub_px = headline
            .subtext_font_size_px
            .unwrap_or_else(|| (headline.font_size_px as f32 * 0.42).round().max(24.0) as u32);
        let gap = headline
            .subtext_margin_top_px
            .unwrap_or_else(|| (headline.font_size_px as f32 * 0.14).round().max(4.0) as u32);
        if let Some(bg) = &headline.subtext_bg_color {
            let pad_x = headline.subtext_padding_x_px.unwrap_or(28);
            let pad_y = headline.subtext_padding_y_px.unwrap_or(10);
            let radius = headline.subtext_radius_px.unwrap_or(22);
            let text_color = headline.subtext_text_color.as_deref().unwrap_or("#FFFFFF");
            css.push_str(&format!(
                ".subtext {{ display: inline-block; margin-top: {gap}px; padding: {pad_y}px {pad_x}px; background-color: {bg}; color: {text_color}; border-radius: {radius}px; font-family: {stack}; font-weight: 700; font-size: {sub_px}px; line-height: 1.15; text-align: {text_align}; -webkit-text-stroke: 0px transparent; text-shadow: none; }}\n"
            ));
        } else {
            let sub_stroke = (headline.stroke_width_px / 2).max(2);
            let sub_shadow = (shadow / 4).max(2);
            css.push_str(&format!(
                ".subtext {{ margin-top: {gap}px; font-family: {stack}; font-weight: 700; font-size: {sub_px}px; line-height: 1.15; color: #FFFFFF; -webkit-text-stroke: {sub_stroke}px {}; paint-order: stroke fill; stroke-linejoin: round; text-shadow: {sub_shadow}px {sub_shadow}px 0px rgba(0, 0, 0, 0.55); text-align: {text_align}; }}\n",
                headline.stroke_color
            ));
        }
    }

    let mut body = String::new();
    if let Some(badge) = &spec.badge {
        body.push_str(&build_badge(badge, width, height, &stack, &mut css));
    }

    body.push_str("<div class=\"textbox\"><div class=\"headline\">");
    if uses_lines {
        for (index, line) in headline.lines.iter().enumerate() {
            body.push_str(&format!(
                "<div class=\"hline hl{index}\">{}</div>",
                escape_html(&line.text)
            ));
        }
    } else {
        body.push_str(&format!(
            "<div class=\"hline\">{}</div>",
            escape_html(&headline.text)
        ));
    }
    body.push_str("</div>");
    if !subtext.is_empty() {
        body.push_str("<div class=\"subtext\">");
        body.push_str(&escape_html(subtext));
        body.push_str("</div>");
    }
    body.push_str("</div>");

    let html = format!("<div class=\"stage\">{body}</div>");
    (html, css)
}

/// Append badge CSS and return the badge HTML pill.
fn build_badge(
    badge: &BadgeSpec,
    width: f32,
    height: f32,
    stack: &str,
    css: &mut String,
) -> String {
    let font_px = badge.font_size_px.unwrap_or(30) as f32;
    let pill_height = (font_px * 1.93).round().max(font_px + 16.0);
    let padding = (font_px * 0.85).round();
    let pill_width = (estimate_text_width(&badge.text, font_px) + padding * 2.0).max(150.0);
    let left = match badge.anchor {
        BadgeAnchor::Left => badge.x_percent / 100.0 * width,
        BadgeAnchor::Center => badge.x_percent / 100.0 * width - pill_width / 2.0,
    };
    let top = badge.y_percent / 100.0 * height - pill_height / 2.0;
    let radius = pill_height / 2.0;

    css.push_str(&format!(
        ".badge {{ position: absolute; left: {left:.1}px; top: {top:.1}px; width: {pill_width:.1}px; height: {pill_height:.0}px; background-color: {}; border-radius: {radius:.0}px; display: flex; align-items: center; justify-content: center; font-family: {stack}; font-size: {font_px:.0}px; font-weight: 800; color: {}; text-align: center; white-space: nowrap; }}\n",
        badge.bg_color, badge.text_color
    ));
    format!("<div class=\"badge\">{}</div>", escape_html(&badge.text))
}

/// Rough advance-width estimate used to size the badge pill to its text.
fn estimate_text_width(text: &str, font_px: f32) -> f32 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                font_px * 0.56
            } else {
                font_px * 0.9
            }
        })
        .sum()
}

/// Escape text for safe HTML element content.
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Parse a strict `#RRGGBB` hex color into an opaque RGBA pixel.
fn parse_hex_color(value: &str) -> Result<Rgba<u8>> {
    if !is_valid_hex_color(value) {
        return Err(AlterationError::InvalidHexColor {
            value: value.to_owned(),
        });
    }
    let digits = value.trim_start_matches('#');
    let parse = |range: std::ops::Range<usize>| -> Result<u8> {
        u8::from_str_radix(&digits[range], 16).map_err(|_| AlterationError::InvalidHexColor {
            value: value.to_owned(),
        })
    };
    Ok(Rgba([parse(0..2)?, parse(2..4)?, parse(4..6)?, 0xFF]))
}

/// Load an image and cover-fit it into an exact `width × height` canvas.
fn load_background(path: &Path, width: u32, height: u32) -> Result<RgbaImage> {
    let source = image::open(path)
        .map_err(|source| AlterationError::Image {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?
        .to_rgba8();
    let (src_w, src_h) = source.dimensions();
    if src_w == 0 || src_h == 0 {
        return Err(AlterationError::Image {
            path: path.to_path_buf(),
            reason: "background image has zero dimensions".to_owned(),
        });
    }
    let scale = (width as f32 / src_w as f32).max(height as f32 / src_h as f32);
    let scaled_w = ((src_w as f32 * scale).ceil() as u32).max(width);
    let scaled_h = ((src_h as f32 * scale).ceil() as u32).max(height);
    let resized = imageops::resize(&source, scaled_w, scaled_h, FilterType::Lanczos3);
    let offset_x = (scaled_w - width) / 2;
    let offset_y = (scaled_h - height) / 2;
    Ok(imageops::crop_imm(&resized, offset_x, offset_y, width, height).to_image())
}

/// Scale, pad, and decorate a character cut-out: glow → sticker outline → artwork.
fn prepare_character_layer(
    path: &Path,
    spec: &ThumbnailSpec,
    canvas_height: u32,
) -> Result<RgbaImage> {
    let source = image::open(path)
        .map_err(|source| AlterationError::Image {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?
        .to_rgba8();
    let (src_w, src_h) = source.dimensions();
    if src_w == 0 || src_h == 0 {
        return Err(AlterationError::Image {
            path: path.to_path_buf(),
            reason: "character image has zero dimensions".to_owned(),
        });
    }

    let target_h = ((canvas_height as f32 * CHARACTER_HEIGHT_RATIO * spec.subject.scale).round()
        as u32)
        .max(1);
    let target_w = ((src_w as f32 * target_h as f32 / src_h as f32).round() as u32).max(1);
    let resized = imageops::resize(&source, target_w, target_h, FilterType::Lanczos3);

    let outline_px = spec.subject.sticker_outline_px;
    let glow_px = spec.subject.glow_radius_px;
    let pad = outline_px + glow_px * 2 + 4;
    let layer_w = target_w + pad * 2;
    let layer_h = target_h + pad * 2;
    let mut padded = RgbaImage::new(layer_w, layer_h);
    imageops::overlay(&mut padded, &resized, i64::from(pad), i64::from(pad));

    let mask: Vec<u8> = padded.pixels().map(|pixel| pixel.0[3]).collect();
    let outline_mask = dilate_mask(&mask, layer_w as usize, layer_h as usize, outline_px);
    let glow_mask = box_blur(
        &outline_mask,
        layer_w as usize,
        layer_h as usize,
        glow_px as usize,
    );

    let outline_color = parse_hex_color(&spec.subject.sticker_outline_color)?.0;
    let glow_color = parse_hex_color(&spec.subject.glow_color)?.0;

    let mut buffer = vec![0u8; (layer_w as usize) * (layer_h as usize) * 4];
    for (index, pixel) in padded.pixels().enumerate() {
        let mut dst = [0u8, 0, 0, 0];
        let glow_alpha = (u32::from(glow_mask[index]) * GLOW_OPACITY_PERCENT / 100).min(255) as u8;
        blend_over(
            &mut dst,
            &[glow_color[0], glow_color[1], glow_color[2], glow_alpha],
        );
        blend_over(
            &mut dst,
            &[
                outline_color[0],
                outline_color[1],
                outline_color[2],
                outline_mask[index],
            ],
        );
        blend_over(&mut dst, &pixel.0);
        buffer[index * 4..index * 4 + 4].copy_from_slice(&dst);
    }

    RgbaImage::from_raw(layer_w, layer_h, buffer).ok_or_else(|| AlterationError::Render {
        reason: "character layer buffer size mismatch".to_owned(),
    })
}

/// Grow `mask` by `radius` pixels using a rounded (Euclidean) dilation with 1px AA.
#[must_use]
pub fn dilate_mask(mask: &[u8], width: usize, height: usize, radius: u32) -> Vec<u8> {
    if radius == 0 {
        return mask.to_vec();
    }
    let distances = distance_to_opaque(mask, width, height);
    let reach = radius as f32 + 0.5;
    distances
        .iter()
        .map(|&distance| {
            let coverage = (reach - distance).clamp(0.0, 1.0);
            (coverage * 255.0).round() as u8
        })
        .collect()
}

/// Euclidean distance from every pixel to the nearest pixel with `alpha >= 128`.
fn distance_to_opaque(mask: &[u8], width: usize, height: usize) -> Vec<f32> {
    const BIG: f64 = 1.0e12;
    let mut grid: Vec<f64> = mask
        .iter()
        .map(|&alpha| if alpha >= 128 { 0.0 } else { BIG })
        .collect();

    let longest = width.max(height);
    let mut line = vec![0.0f64; longest];
    let mut output = vec![0.0f64; longest];
    let mut v = vec![0usize; longest];
    let mut z = vec![0.0f64; longest + 1];

    for x in 0..width {
        for y in 0..height {
            line[y] = grid[y * width + x];
        }
        edt_1d(
            &line[..height],
            &mut output[..height],
            &mut v[..height],
            &mut z[..height + 1],
        );
        for y in 0..height {
            grid[y * width + x] = output[y];
        }
    }

    for y in 0..height {
        line[..width].copy_from_slice(&grid[y * width..y * width + width]);
        edt_1d(
            &line[..width],
            &mut output[..width],
            &mut v[..width],
            &mut z[..width + 1],
        );
        for x in 0..width {
            grid[y * width + x] = output[x];
        }
    }

    grid.iter()
        .map(|&value| value.max(0.0).sqrt() as f32)
        .collect()
}

/// Felzenszwalb–Huttenlocher 1D squared distance transform.
fn edt_1d(f: &[f64], d: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;

    for q in 1..n {
        let mut s = intersection(f, v[k], q);
        while s <= z[k] {
            k -= 1;
            s = intersection(f, v[k], q);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }

    k = 0;
    for (q, slot) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        let delta = q as f64 - p as f64;
        *slot = delta * delta + f[p];
    }
}

/// Intersection abscissa of the parabolas rooted at `p` and `q`.
fn intersection(f: &[f64], p: usize, q: usize) -> f64 {
    let q_term = f[q] + (q * q) as f64;
    let p_term = f[p] + (p * p) as f64;
    (q_term - p_term) / (2.0 * (q as f64 - p as f64))
}

/// Separable box blur of an 8-bit mask with clamped edges.
#[must_use]
pub fn box_blur(source: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    if radius == 0 || width == 0 || height == 0 {
        return source.to_vec();
    }
    let reach = radius as isize;
    let mut horizontal = vec![0u8; width * height];
    let mut output = vec![0u8; width * height];
    let mut prefix = vec![0u32; width.max(height) + 1];

    for y in 0..height {
        prefix[0] = 0;
        for x in 0..width {
            prefix[x + 1] = prefix[x] + u32::from(source[y * width + x]);
        }
        for x in 0..width {
            let lo = (x as isize - reach).clamp(0, width as isize) as usize;
            let hi = (x as isize + reach + 1).clamp(0, width as isize) as usize;
            horizontal[y * width + x] = ((prefix[hi] - prefix[lo]) / (hi - lo) as u32) as u8;
        }
    }

    for x in 0..width {
        prefix[0] = 0;
        for y in 0..height {
            prefix[y + 1] = prefix[y] + u32::from(horizontal[y * width + x]);
        }
        for y in 0..height {
            let lo = (y as isize - reach).clamp(0, height as isize) as usize;
            let hi = (y as isize + reach + 1).clamp(0, height as isize) as usize;
            output[y * width + x] = ((prefix[hi] - prefix[lo]) / (hi - lo) as u32) as u8;
        }
    }

    output
}

/// Straight-alpha "source over destination" blend of one pixel.
fn blend_over(dst: &mut [u8; 4], src: &[u8; 4]) {
    let src_a = f32::from(src[3]) / 255.0;
    if src_a <= 0.0 {
        return;
    }
    let dst_a = f32::from(dst[3]) / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return;
    }
    let combine = |s: u8, d: u8| -> u8 {
        let value = (f32::from(s) * src_a + f32::from(d) * dst_a * (1.0 - src_a)) / out_a;
        value.round().clamp(0.0, 255.0) as u8
    };
    dst[0] = combine(src[0], dst[0]);
    dst[1] = combine(src[1], dst[1]);
    dst[2] = combine(src[2], dst[2]);
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Paint a left-anchored horizontal scrim over `image` so left-aligned text stays
/// readable on top of a busy illustration.
fn draw_fade_overlay(image: &mut RgbaImage, overlay: &CanvasOverlay) -> Result<()> {
    let color = parse_hex_color(&overlay.color)?.0;
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Ok(());
    }
    let hold_px = overlay.hold_percent / 100.0 * width as f32;
    let fade_px = overlay.fade_end_percent / 100.0 * width as f32;
    for x in 0..width {
        let xf = x as f32;
        let factor = if xf <= hold_px {
            overlay.opacity
        } else if xf >= fade_px {
            0.0
        } else {
            overlay.opacity * (fade_px - xf) / (fade_px - hold_px)
        };
        if factor <= 0.0 {
            continue;
        }
        let alpha = (factor.clamp(0.0, 1.0) * 255.0).round() as u8;
        for y in 0..height {
            let pixel = image.get_pixel_mut(x, y);
            let mut dst = pixel.0;
            blend_over(&mut dst, &[color[0], color[1], color[2], alpha]);
            pixel.0 = dst;
        }
    }
    Ok(())
}

/// Highlight the bottom-right YouTube duration-badge zone (`right_px × bottom_px`).
pub fn draw_safe_zone_warning(image: &mut RgbaImage, right_px: u32, bottom_px: u32) {
    let (width, height) = image.dimensions();
    let x0 = width.saturating_sub(right_px);
    let y0 = height.saturating_sub(bottom_px);
    let marker = [255u8, 41, 41];

    for y in y0..height {
        for x in x0..width {
            let border = x < x0 + 4
                || x >= width.saturating_sub(4)
                || y < y0 + 4
                || y >= height.saturating_sub(4);
            let hatch = (x + y) % 28 < 4;
            let alpha_byte: u8 = if border {
                220
            } else if hatch {
                140
            } else {
                56
            };
            let pixel = image.get_pixel_mut(x, y);
            let mut dst = pixel.0;
            blend_over(&mut dst, &[marker[0], marker[1], marker[2], alpha_byte]);
            pixel.0 = dst;
        }
    }
}

/// Downscale `image` to `width` pixels wide, preserving aspect ratio.
#[must_use]
pub fn render_preview(image: &RgbaImage, width: u32) -> RgbaImage {
    let (src_w, src_h) = image.dimensions();
    let target_w = width.max(1);
    if src_w == 0 || src_h == 0 {
        return RgbaImage::new(target_w, target_w);
    }
    let target_h = ((src_h as f32 * target_w as f32 / src_w as f32).round() as u32).max(1);
    imageops::resize(image, target_w, target_h, FilterType::Lanczos3)
}

/// Encode `image` to `path` using the requested [`OutputFormat`].
fn save_image(image: &RgbaImage, path: &Path, format: OutputFormat) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| AlterationError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let image_format = match format {
        OutputFormat::Png => image::ImageFormat::Png,
        OutputFormat::Webp => image::ImageFormat::WebP,
    };
    image
        .save_with_format(path, image_format)
        .map_err(|source| AlterationError::Image {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dilate_mask_grows_roundly_and_antialiases() {
        let (w, h) = (41usize, 41usize);
        let mut mask = vec![0u8; w * h];
        mask[20 * w + 20] = 255;

        let grown = dilate_mask(&mask, w, h, 5);
        // Full coverage at the centre and just inside the radius.
        assert_eq!(grown[20 * w + 20], 255);
        assert_eq!(grown[20 * w + 24], 255);
        // Anti-aliased edge at exactly the radius.
        assert!(grown[20 * w + 25] > 100 && grown[20 * w + 25] < 200);
        // Outside the radius is empty.
        assert_eq!(grown[20 * w + 26], 0);
        // Round shape: the square corner (dist ≈ 7.07) stays empty.
        assert_eq!(grown[25 * w + 25], 0);
    }

    #[test]
    fn box_blur_spreads_mass_symmetrically() {
        let (w, h) = (21usize, 21usize);
        let mut mask = vec![0u8; w * h];
        mask[10 * w + 10] = 255;
        let blurred = box_blur(&mask, w, h, 2);
        // A single seed pixel becomes a flat 5x5 box after the two separable passes.
        assert!(blurred[10 * w + 10] > 0);
        assert_eq!(blurred[10 * w + 10], blurred[10 * w + 12]);
        assert_eq!(blurred[10 * w + 10], blurred[10 * w + 8]);
        assert_eq!(blurred[10 * w + 10], blurred[8 * w + 10]);
        assert_eq!(blurred[10 * w + 15], 0);
    }

    #[test]
    fn preview_keeps_aspect_ratio() {
        let canvas = RgbaImage::from_pixel(1280, 720, Rgba([1, 2, 3, 255]));
        let preview = render_preview(&canvas, 168);
        assert_eq!(preview.dimensions(), (168, 95));
    }

    #[test]
    fn hex_parser_rejects_bad_values() {
        assert!(parse_hex_color("#FFE94D").is_ok());
        assert!(matches!(
            parse_hex_color("FFE94D"),
            Err(AlterationError::InvalidHexColor { .. })
        ));
    }

    #[test]
    fn fade_overlay_is_opaque_until_hold_then_fades_to_zero() -> Result<()> {
        let mut image = RgbaImage::from_pixel(100, 1, Rgba([255, 255, 255, 255]));
        let overlay = CanvasOverlay {
            color: "#000000".to_owned(),
            opacity: 1.0,
            hold_percent: 20.0,
            fade_end_percent: 60.0,
        };
        draw_fade_overlay(&mut image, &overlay)?;
        assert_eq!(image.get_pixel(0, 0).0[0], 0);
        assert_eq!(image.get_pixel(19, 0).0[0], 0);
        let mid = image.get_pixel(40, 0).0[0];
        assert!((100..=160).contains(&mid), "mid fade value {mid}");
        assert_eq!(image.get_pixel(60, 0).0[0], 255);
        assert_eq!(image.get_pixel(99, 0).0[0], 255);
        Ok(())
    }

    #[test]
    fn explicit_headline_lines_are_emitted_with_per_line_colors() -> Result<()> {
        let spec = ThumbnailSpec::from_file(Path::new("presets/izumi_podcast_left.toml"))?;
        let fonts = FontSet::load(Path::new("E:/nonexistent-fonts-dir"))?;
        let (html, css) = build_text_layer(&spec, &fonts);
        assert!(html.contains("ÔNG GIÀ"), "html: {html}");
        assert!(css.contains(".hl2 { color: #FFD66E; }"), "css: {css}");
        assert!(css.contains("text-align: left"));
        assert!(css.contains("display: inline-block"));
        Ok(())
    }
}
