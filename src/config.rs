//! Configuration system for Deck.
//!
//! Loads configuration from ~/.config/deck/config.toml

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Main configuration structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// General application settings.
    pub general: GeneralConfig,
    /// Theme settings.
    pub theme: ThemeConfig,
    /// Keybinding settings.
    pub keybindings: KeybindingsConfig,
    /// Service-specific settings.
    #[serde(default)]
    pub services: std::collections::HashMap<String, ServiceConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            theme: ThemeConfig::default(),
            keybindings: KeybindingsConfig::default(),
            services: std::collections::HashMap::new(),
        }
    }
}

/// General application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// Whether to auto-start all services on launch.
    pub auto_start: bool,
    /// Maximum number of log lines to keep per service.
    pub log_buffer_size: usize,
    /// Metrics update interval in milliseconds.
    pub metrics_interval_ms: u64,
    /// Shutdown timeout in seconds.
    pub shutdown_timeout_secs: u64,
    /// Enable debug logging.
    pub debug: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            auto_start: true,
            log_buffer_size: 1000,
            metrics_interval_ms: 1000,
            shutdown_timeout_secs: 5,
            debug: false,
        }
    }
}

/// Theme configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    /// Theme name (dark, light, dracula, nord, gruvbox, tokyo_night).
    pub name: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            name: "dark".to_string(),
        }
    }
}

/// Keybinding configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KeybindingsConfig {
    /// Key to quit the application.
    pub quit: String,
    /// Key to restart selected service.
    pub restart: String,
    /// Key to start selected service.
    pub start: String,
    /// Key to stop selected service.
    pub stop: String,
    /// Key to start all services.
    pub start_all: String,
    /// Key to stop all services.
    pub stop_all: String,
    /// Key to toggle auto-scroll.
    pub toggle_auto_scroll: String,
    /// Key to clear logs.
    pub clear_logs: String,
    /// Key to search logs.
    pub search: String,
    /// Key to open service details.
    pub details: String,
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        Self {
            quit: "q".to_string(),
            restart: "r".to_string(),
            start: "s".to_string(),
            stop: "x".to_string(),
            start_all: "S".to_string(),
            stop_all: "X".to_string(),
            toggle_auto_scroll: "a".to_string(),
            clear_logs: "c".to_string(),
            search: "/".to_string(),
            details: "i".to_string(),
        }
    }
}

/// Per-service configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServiceConfig {
    /// Environment variables for this service.
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
    /// Health check URL or command.
    pub health_check: Option<String>,
    /// Health check interval in seconds.
    pub health_interval: Option<u64>,
    /// Whether to auto-restart on failure.
    pub restart_on_failure: bool,
    /// Maximum restart attempts.
    pub max_restarts: Option<u32>,
    /// Delay between restarts in seconds.
    pub restart_delay: Option<u64>,
    /// Services this one depends on.
    #[serde(default)]
    pub depends_on: Vec<String>,
}

impl Config {
    /// Load configuration from the default path.
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path()?;

        if config_path.exists() {
            let contents = fs::read_to_string(&config_path)
                .with_context(|| format!("Failed to read config file: {:?}", config_path))?;

            let config: Config = toml::from_str(&contents)
                .with_context(|| format!("Failed to parse config file: {:?}", config_path))?;

            Ok(config)
        } else {
            // Return default config if file doesn't exist
            Ok(Config::default())
        }
    }

    /// Load configuration from a specific path.
    pub fn load_from(path: &PathBuf) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let config: Config = toml::from_str(&contents)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        Ok(config)
    }

    /// Save configuration to the default path.
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_path()?;

        // Create parent directory if it doesn't exist
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {:?}", parent))?;
        }

        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;

        fs::write(&config_path, contents)
            .with_context(|| format!("Failed to write config file: {:?}", config_path))?;

        Ok(())
    }

    /// Get the default configuration file path.
    pub fn config_path() -> Result<PathBuf> {
        let proj_dirs = ProjectDirs::from("com", "deck", "deck")
            .context("Failed to determine config directory")?;

        Ok(proj_dirs.config_dir().join("config.toml"))
    }

    /// Generate a default configuration file.
    pub fn generate_default() -> Result<String> {
        let config = Config::default();
        toml::to_string_pretty(&config).context("Failed to serialize default config")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(config.general.auto_start);
        assert_eq!(config.general.log_buffer_size, 1000);
        assert_eq!(config.theme.name, "dark");
    }

    #[test]
    fn test_parse_config() {
        let toml_str = r#"
[general]
auto_start = false
log_buffer_size = 500

[theme]
name = "dracula"

[keybindings]
quit = "Q"

[services.frontend]
health_check = "http://localhost:3000/health"
restart_on_failure = true
depends_on = ["backend"]
"#;

        let config: Config = toml::from_str(toml_str).unwrap();
        assert!(!config.general.auto_start);
        assert_eq!(config.general.log_buffer_size, 500);
        assert_eq!(config.theme.name, "dracula");
        assert_eq!(config.keybindings.quit, "Q");

        let frontend = config.services.get("frontend").unwrap();
        assert_eq!(frontend.health_check, Some("http://localhost:3000/health".to_string()));
        assert!(frontend.restart_on_failure);
        assert_eq!(frontend.depends_on, vec!["backend"]);
    }

    #[test]
    fn test_generate_default() {
        let result = Config::generate_default();
        assert!(result.is_ok());
        let toml_str = result.unwrap();
        assert!(toml_str.contains("[general]"));
        assert!(toml_str.contains("[theme]"));
    }
}
