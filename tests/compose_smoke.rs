//! Mốc 2 smoke tests: real PNG output into `E:\AI\izumi-alteration-out\m2-smoke\`
//! (falling back to the temp directory when that drive is unavailable).

use std::path::{Path, PathBuf};

use anyhow::Result;
use image::{Rgba, RgbaImage};
use tempfile::TempDir;

use izumi_alteration::config::{AppConfig, OutputFormat, RenderConfig};
use izumi_alteration::render::{
    ComposeAssets, FontSet, compose_thumbnail, dilate_mask, render_preview, render_text_spike,
};
use izumi_alteration::spec::{Placement, ThumbnailSpec};

fn smoke_dir() -> PathBuf {
    let cfg = AppConfig::default();
    let dir = cfg.paths.output_dir.join("m2-smoke");
    if std::fs::create_dir_all(&dir).is_ok() {
        dir
    } else {
        let fallback = std::env::temp_dir().join("izumi-alteration-m2-smoke");
        let _ = std::fs::create_dir_all(&fallback);
        fallback
    }
}

fn load_fonts() -> Result<FontSet> {
    Ok(FontSet::load(&AppConfig::default().paths.fonts_dir)?)
}

/// Whether the font registry can draw CJK glyphs. Local Windows has Noto Sans JP /
/// Yu Gothic / Meiryo; a stripped CI image might not, in which case glyph coverage
/// assertions are skipped while geometry/overlay assertions still run.
fn has_cjk_font(fonts: &FontSet) -> bool {
    const CJK_FAMILIES: &[&str] = &[
        "Noto Sans JP",
        "Yu Gothic",
        "Yu Gothic UI",
        "Meiryo",
        "Meiryo UI",
        "MS Gothic",
        "MS PGothic",
    ];
    fonts.families().iter().any(|family| {
        CJK_FAMILIES
            .iter()
            .any(|known| family.eq_ignore_ascii_case(known))
    })
}

fn count_diff_pixels(a: &RgbaImage, b: &RgbaImage) -> usize {
    a.pixels()
        .zip(b.pixels())
        .filter(|(left, right)| left.0 != right.0)
        .count()
}

#[test]
fn compose_preset_writes_1280x720_safe_zone_and_preview() -> Result<()> {
    let dir = smoke_dir();
    let spec = ThumbnailSpec::from_file(Path::new("presets/character_left.toml"))?;
    let fonts = load_fonts()?;
    let render_cfg = RenderConfig::default();

    let output = compose_thumbnail(
        &spec,
        &render_cfg,
        &fonts,
        &ComposeAssets::default(),
        &dir,
        "smoke_character_left",
        OutputFormat::Png,
    )?;

    let main = image::open(&output.main_path)?.to_rgba8();
    assert_eq!(main.dimensions(), (1280, 720));
    if has_cjk_font(&fonts) {
        assert!(
            output.uncovered_chars.is_empty(),
            "preset text has uncovered glyphs: {:?}",
            output.uncovered_chars
        );
    }

    let safe_zone = image::open(&output.safe_zone_path)?.to_rgba8();
    assert_eq!(safe_zone.dimensions(), (1280, 720));
    // The bottom-right badge zone must be visibly marked.
    let mut marked = 0usize;
    for y in (720 - 110)..720 {
        for x in (1280 - 230)..1280 {
            if safe_zone.get_pixel(x, y) != main.get_pixel(x, y) {
                marked += 1;
            }
        }
    }
    assert!(
        marked > 10_000,
        "safe-zone overlay barely changed pixels: {marked}"
    );

    let preview = image::open(&output.preview_path)?.to_rgba8();
    assert_eq!(preview.dimensions(), (168, 95));

    // The text layer really painted something on the canvas.
    let background_only = RgbaImage::from_pixel(1280, 720, Rgba([0x12, 0x18, 0x26, 0xFF]));
    assert!(count_diff_pixels(&main, &background_only) > 5_000);

    Ok(())
}

#[test]
fn spike_renders_vietnamese_diacritics_and_dense_kanji() -> Result<()> {
    let dir = smoke_dir();
    let fonts = load_fonts()?;
    let path = dir.join("spike_diacritics_kanji.png");
    let report = render_text_spike(&fonts, &path, 1280, 720)?;
    assert_eq!((report.width, report.height), (1280, 720));
    if has_cjk_font(&fonts) {
        assert!(
            report.uncovered_chars.is_empty(),
            "spike characters without a glyph: {:?}",
            report.uncovered_chars
        );
    }
    // Vietnamese diacritics must never go uncovered on any Windows runner.
    for missing in &report.uncovered_chars {
        assert!(
            !"ệổữắồdễhiểu".contains(missing.as_str()),
            "Vietnamese diacritic `{missing}` was not covered"
        );
    }
    let image = image::open(&path)?.to_rgba8();
    assert_eq!(image.dimensions(), (1280, 720));
    Ok(())
}

#[test]
fn compose_with_character_applies_sticker_outline() -> Result<()> {
    let dir = smoke_dir();
    let fonts = load_fonts()?;
    let spec = ThumbnailSpec::from_file(Path::new("presets/character_left.toml"))?;
    let render_cfg = RenderConfig::default();

    // Synthetic RGBA cut-out: opaque square in the middle of a transparent field.
    let mut character = RgbaImage::new(320, 480);
    for y in 120..360 {
        for x in 80..240 {
            character.put_pixel(x, y, Rgba([240, 120, 200, 255]));
        }
    }
    let temp = TempDir::new()?;
    let character_path = temp.path().join("character_test.png");
    character.save(&character_path)?;

    let plain = compose_thumbnail(
        &spec,
        &render_cfg,
        &fonts,
        &ComposeAssets::default(),
        &dir,
        "smoke_no_character",
        OutputFormat::Png,
    )?;
    let with_character = compose_thumbnail(
        &spec,
        &render_cfg,
        &fonts,
        &ComposeAssets {
            background: None,
            character: Some(character_path.clone()),
        },
        &dir,
        "smoke_with_character",
        OutputFormat::Png,
    )?;

    let plain_img = image::open(&plain.main_path)?.to_rgba8();
    let character_img = image::open(&with_character.main_path)?.to_rgba8();
    let changed = count_diff_pixels(&plain_img, &character_img);
    assert!(
        changed > 50_000,
        "character layer barely changed the canvas: {changed} pixels"
    );

    // Sticker outline must be white pixels around the magenta square.
    let white_pixels = character_img
        .pixels()
        .filter(|p| p.0[0] > 235 && p.0[1] > 235 && p.0[2] > 235)
        .count();
    assert!(
        white_pixels > 3_000,
        "no white sticker outline: {white_pixels}"
    );

    // placement = "none" declares no character layer, so the asset must be ignored.
    let mut spec_no_subject = spec.clone();
    spec_no_subject.subject.placement = Placement::None;
    let none_output = compose_thumbnail(
        &spec_no_subject,
        &render_cfg,
        &fonts,
        &ComposeAssets {
            background: None,
            character: Some(character_path),
        },
        &dir,
        "smoke_placement_none",
        OutputFormat::Png,
    )?;
    let none_img = image::open(&none_output.main_path)?.to_rgba8();
    assert_eq!(
        count_diff_pixels(&plain_img, &none_img),
        0,
        "placement = none must not draw the character layer"
    );

    Ok(())
}

#[test]
fn compose_webp_output_is_written() -> Result<()> {
    let dir = smoke_dir();
    let fonts = load_fonts()?;
    let spec = ThumbnailSpec::from_file(Path::new("presets/kanji_focus.toml"))?;
    let output = compose_thumbnail(
        &spec,
        &RenderConfig::default(),
        &fonts,
        &ComposeAssets::default(),
        &dir,
        "smoke_kanji_focus",
        OutputFormat::Webp,
    )?;
    assert_eq!(output.format, "webp");
    let bytes = std::fs::read(&output.main_path)?;
    assert!(
        bytes.len() > 5_000,
        "webp output too small: {}",
        bytes.len()
    );
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WEBP");
    Ok(())
}

#[test]
fn dilate_mask_is_round() {
    let (w, h) = (21usize, 21usize);
    let mut mask = vec![0u8; w * h];
    mask[10 * w + 10] = 255;
    let grown = dilate_mask(&mask, w, h, 4);
    assert_eq!(grown[10 * w + 10], 255);
    assert!(grown[10 * w + 14] > 100);
    assert_eq!(grown[10 * w + 15], 0);
    assert_eq!(grown[14 * w + 14], 0);
}

#[test]
fn preview_keeps_ratio() {
    let canvas = RgbaImage::from_pixel(1280, 720, Rgba([1, 2, 3, 255]));
    assert_eq!(render_preview(&canvas, 168).dimensions(), (168, 95));
}
