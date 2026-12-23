//! CLI entrypoint for `izumi-alteration`.

use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use izumi_alteration::config::AppConfig;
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
    }

    Ok(())
}
