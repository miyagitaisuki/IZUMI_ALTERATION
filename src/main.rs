//! CLI entrypoint for `izumi-alteration`.

use std::path::PathBuf;

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use izumi_alteration::config::{AppConfig, OutputFormat};
use izumi_alteration::render::{ComposeAssets, FontSet, compose_thumbnail, render_text_spike};
use izumi_alteration::spec::{ThumbnailSpec, load_presets_dir};

#[derive(Debug, Parser)]
#[command(
    name = "izumi-alteration",
    version,
    about = "Pure Rust headless YouTube thumbnail engine & MCP server for local NetaYume"
)]
struct Cli {
    /// Optional path to `config.toml`.
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print resolved runtime configuration as JSON.
    ShowConfig,
    /// List all validated thumbnail presets in `presets_dir`.
    ListPresets,
    /// Validate a specific `thumb.toml` specification file.
    ValidateSpec {
        /// Path to the `thumb.toml` file.
        path: PathBuf,
    },
    /// Compose a 1280x720 thumbnail offline (no ComfyUI required).
    Compose {
        /// Path to the `thumb.toml` preset.
        #[arg(long)]
        preset: PathBuf,
        /// Optional background image, cover-fitted to the canvas.
        #[arg(long)]
        background: Option<PathBuf>,
        /// Optional transparent character PNG that receives the sticker outline/glow.
        #[arg(long)]
        character: Option<PathBuf>,
        /// Output directory (defaults to `paths.output_dir` from config).
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// Base file name without extension (defaults to the preset name).
        #[arg(long)]
        stem: Option<String>,
        /// Output format: `png` or `webp`.
        #[arg(long, default_value = "png")]
        format: String,
    },
    /// Render the Vietnamese diacritics + dense Kanji stroke spike image.
    SpikeText {
        /// Output PNG path (defaults to `<output_dir>/m2-smoke/spike_diacritics_kanji.png`).
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

/// Map a CLI format string to [`OutputFormat`].
fn parse_format(value: &str) -> anyhow::Result<OutputFormat> {
    match value.trim().to_ascii_lowercase().as_str() {
        "png" => Ok(OutputFormat::Png),
        "webp" => Ok(OutputFormat::Webp),
        other => bail!("unsupported output format `{other}` (expected `png` or `webp`)"),
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let cfg = AppConfig::load_or_default(cli.config.as_deref())
        .context("failed to load application configuration")?;

    match cli.command {
        Command::ShowConfig => {
            let json = serde_json::to_string_pretty(&cfg)
                .context("failed to serialize resolved configuration")?;
            println!("{json}");
        }
        Command::ListPresets => {
            let presets = load_presets_dir(&cfg.paths.presets_dir)
                .context("failed to load presets directory")?;
            for preset in presets {
                println!(
                    "{} ({}x{}) — {}",
                    preset.name, preset.canvas.width, preset.canvas.height, preset.description
                );
            }
        }
        Command::ValidateSpec { path } => {
            let spec = ThumbnailSpec::from_file(&path)
                .with_context(|| format!("failed to validate spec `{}`", path.display()))?;
            println!(
                "OK: {} ({}x{}, headline: \"{}\")",
                spec.name, spec.canvas.width, spec.canvas.height, spec.headline.text
            );
        }
        Command::Compose {
            preset,
            background,
            character,
            out_dir,
            stem,
            format,
        } => {
            let spec = ThumbnailSpec::from_file(&preset)
                .with_context(|| format!("failed to load preset `{}`", preset.display()))?;
            let fonts = FontSet::load(&cfg.paths.fonts_dir).context("failed to load fonts")?;
            let format = parse_format(&format)?;
            let out_dir = out_dir.unwrap_or_else(|| cfg.paths.output_dir.clone());
            let stem = stem.unwrap_or_else(|| spec.name.clone());
            let assets = ComposeAssets {
                background,
                character,
            };
            let output =
                compose_thumbnail(&spec, &cfg.render, &fonts, &assets, &out_dir, &stem, format)?;
            let json = serde_json::to_string_pretty(&output)
                .context("failed to serialize compose output")?;
            println!("{json}");
        }
        Command::SpikeText { out } => {
            let fonts = FontSet::load(&cfg.paths.fonts_dir).context("failed to load fonts")?;
            let out_path = out.unwrap_or_else(|| {
                cfg.paths
                    .output_dir
                    .join("m2-smoke")
                    .join("spike_diacritics_kanji.png")
            });
            let report = render_text_spike(&fonts, &out_path, cfg.render.width, cfg.render.height)?;
            let json = serde_json::to_string_pretty(&report)
                .context("failed to serialize spike report")?;
            println!("{json}");
        }
    }

    Ok(())
}
