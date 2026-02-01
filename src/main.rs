//! Deck: Command your localhost.
//!
//! A TUI application for managing local development services defined in a Procfile.

use crate::process::ProcessManager;
use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
use tokio::sync::mpsc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use app::App;
use config::Config;
use state::AppState;

mod app;
mod config;
mod health;
mod process;
mod procfile;
mod state;
mod theme;
mod ui;

/// Deck: Command your localhost.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path to the Procfile
    #[arg(short, long, default_value = "Procfile")]
    procfile: PathBuf,

    /// Path to configuration file
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,

    /// Generate default configuration file
    #[arg(long)]
    generate_config: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Handle config generation
    if args.generate_config {
        let config_str = Config::generate_default()?;
        println!("{}", config_str);
        return Ok(());
    }

    // Load configuration
    let config = if let Some(ref path) = args.config {
        Config::load_from(path)?
    } else {
        Config::load().unwrap_or_default()
    };

    // Initialize logging
    let log_level = if args.debug || config.general.debug {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stderr)
                .with_ansi(false)
                .compact()
        )
        .with(tracing_subscriber::filter::LevelFilter::from_level(log_level))
        .init();

    tracing::info!("Starting Deck v{}", env!("CARGO_PKG_VERSION"));

    // Initialize theme
    theme::init_theme_by_name(&config.theme.name);

    // Parse Procfile
    let services = procfile::parse(&args.procfile)?;
    tracing::info!("Loaded {} services from {:?}", services.len(), args.procfile);

    // Read Procfile contents for display
    let procfile_contents = std::fs::read_to_string(&args.procfile).unwrap_or_default();

    // Initialize application state
    let mut state = AppState::new();
    state.services = services;
    state.procfile_path = Some(args.procfile.clone());
    state.procfile_contents = procfile_contents;
    state.next_service();

    // Create communication channels
    let (tx_action, rx_action) = mpsc::channel(32);
    let (tx_event, rx_event) = mpsc::channel(100);

    // Spawn Process Manager
    let mut pm = ProcessManager::new(rx_action, tx_event);
    tokio::spawn(async move {
        pm.run().await;
    });

    // Launch the TUI application
    let mut app = App::new(state, tx_action, rx_event);
    app.run().await?;

    tracing::info!("Deck shutdown complete");
    Ok(())
}
