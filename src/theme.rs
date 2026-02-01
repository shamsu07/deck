//! Color theme system for Deck TUI.
//!
//! Provides built-in themes and a structure for custom themes.

use ratatui::style::Color;
use serde::{Deserialize, Serialize};

/// A complete color theme for the application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    /// Theme name for display.
    pub name: String,
    /// Background color.
    pub bg: Color,
    /// Primary foreground/text color.
    pub fg: Color,
    /// Accent color for highlights and active elements.
    pub accent: Color,
    /// Success/running state color.
    pub success: Color,
    /// Warning state color.
    pub warning: Color,
    /// Error state color.
    pub error: Color,
    /// Muted/disabled/stopped state color.
    pub muted: Color,
    /// Selection highlight background.
    pub highlight_bg: Color,
    /// Selection highlight foreground.
    pub highlight_fg: Color,
    /// Border color.
    pub border: Color,
    /// Tab bar background.
    pub tab_bg: Color,
    /// Active tab color.
    pub tab_active: Color,
    /// Inactive tab color.
    pub tab_inactive: Color,
    /// Sparkline color.
    pub sparkline: Color,
    /// Log timestamp color.
    pub log_timestamp: Color,
    /// Log info level color.
    pub log_info: Color,
    /// Log warning level color.
    pub log_warn: Color,
    /// Log error level color.
    pub log_error: Color,
    /// Log debug level color.
    pub log_debug: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Dark theme (default) - vibrant colors on dark background.
    pub fn dark() -> Self {
        Self {
            name: "Dark".to_string(),
            bg: Color::Reset,
            fg: Color::White,
            accent: Color::Cyan,
            success: Color::Green,
            warning: Color::Yellow,
            error: Color::Red,
            muted: Color::DarkGray,
            highlight_bg: Color::DarkGray,
            highlight_fg: Color::White,
            border: Color::Gray,
            tab_bg: Color::Reset,
            tab_active: Color::Cyan,
            tab_inactive: Color::DarkGray,
            sparkline: Color::Cyan,
            log_timestamp: Color::DarkGray,
            log_info: Color::Blue,
            log_warn: Color::Yellow,
            log_error: Color::Red,
            log_debug: Color::DarkGray,
        }
    }

    /// Light theme - muted colors on light background.
    pub fn light() -> Self {
        Self {
            name: "Light".to_string(),
            bg: Color::White,
            fg: Color::Black,
            accent: Color::Blue,
            success: Color::Rgb(0, 128, 0),      // Dark green
            warning: Color::Rgb(204, 102, 0),    // Dark orange
            error: Color::Rgb(180, 0, 0),        // Dark red
            muted: Color::Gray,
            highlight_bg: Color::Rgb(230, 230, 230),
            highlight_fg: Color::Black,
            border: Color::Gray,
            tab_bg: Color::Rgb(245, 245, 245),
            tab_active: Color::Blue,
            tab_inactive: Color::Gray,
            sparkline: Color::Blue,
            log_timestamp: Color::Gray,
            log_info: Color::Blue,
            log_warn: Color::Rgb(204, 102, 0),
            log_error: Color::Rgb(180, 0, 0),
            log_debug: Color::Gray,
        }
    }

    /// Dracula theme - popular dark purple theme.
    pub fn dracula() -> Self {
        Self {
            name: "Dracula".to_string(),
            bg: Color::Rgb(40, 42, 54),          // Background
            fg: Color::Rgb(248, 248, 242),       // Foreground
            accent: Color::Rgb(189, 147, 249),   // Purple
            success: Color::Rgb(80, 250, 123),   // Green
            warning: Color::Rgb(255, 184, 108),  // Orange
            error: Color::Rgb(255, 85, 85),      // Red
            muted: Color::Rgb(98, 114, 164),     // Comment
            highlight_bg: Color::Rgb(68, 71, 90),// Current Line
            highlight_fg: Color::Rgb(248, 248, 242),
            border: Color::Rgb(98, 114, 164),    // Comment
            tab_bg: Color::Rgb(40, 42, 54),
            tab_active: Color::Rgb(189, 147, 249),
            tab_inactive: Color::Rgb(98, 114, 164),
            sparkline: Color::Rgb(139, 233, 253),// Cyan
            log_timestamp: Color::Rgb(98, 114, 164),
            log_info: Color::Rgb(139, 233, 253), // Cyan
            log_warn: Color::Rgb(255, 184, 108), // Orange
            log_error: Color::Rgb(255, 85, 85),  // Red
            log_debug: Color::Rgb(98, 114, 164), // Comment
        }
    }

    /// Nord theme - arctic, bluish color palette.
    pub fn nord() -> Self {
        Self {
            name: "Nord".to_string(),
            bg: Color::Rgb(46, 52, 64),          // Polar Night
            fg: Color::Rgb(236, 239, 244),       // Snow Storm
            accent: Color::Rgb(136, 192, 208),   // Frost
            success: Color::Rgb(163, 190, 140),  // Aurora Green
            warning: Color::Rgb(235, 203, 139),  // Aurora Yellow
            error: Color::Rgb(191, 97, 106),     // Aurora Red
            muted: Color::Rgb(76, 86, 106),      // Polar Night 3
            highlight_bg: Color::Rgb(59, 66, 82),// Polar Night 1
            highlight_fg: Color::Rgb(236, 239, 244),
            border: Color::Rgb(76, 86, 106),
            tab_bg: Color::Rgb(46, 52, 64),
            tab_active: Color::Rgb(136, 192, 208),
            tab_inactive: Color::Rgb(76, 86, 106),
            sparkline: Color::Rgb(129, 161, 193),// Frost 2
            log_timestamp: Color::Rgb(76, 86, 106),
            log_info: Color::Rgb(129, 161, 193),
            log_warn: Color::Rgb(235, 203, 139),
            log_error: Color::Rgb(191, 97, 106),
            log_debug: Color::Rgb(76, 86, 106),
        }
    }

    /// Gruvbox theme - retro groove color scheme.
    pub fn gruvbox() -> Self {
        Self {
            name: "Gruvbox".to_string(),
            bg: Color::Rgb(40, 40, 40),          // bg0
            fg: Color::Rgb(235, 219, 178),       // fg
            accent: Color::Rgb(250, 189, 47),    // yellow
            success: Color::Rgb(152, 151, 26),   // green
            warning: Color::Rgb(254, 128, 25),   // orange
            error: Color::Rgb(204, 36, 29),      // red
            muted: Color::Rgb(146, 131, 116),    // gray
            highlight_bg: Color::Rgb(80, 73, 69),// bg2
            highlight_fg: Color::Rgb(235, 219, 178),
            border: Color::Rgb(146, 131, 116),
            tab_bg: Color::Rgb(40, 40, 40),
            tab_active: Color::Rgb(250, 189, 47),
            tab_inactive: Color::Rgb(146, 131, 116),
            sparkline: Color::Rgb(131, 165, 152),// aqua
            log_timestamp: Color::Rgb(146, 131, 116),
            log_info: Color::Rgb(69, 133, 136),  // blue
            log_warn: Color::Rgb(254, 128, 25),
            log_error: Color::Rgb(204, 36, 29),
            log_debug: Color::Rgb(146, 131, 116),
        }
    }

    /// Tokyo Night theme - clean, dark theme with vibrant accents.
    pub fn tokyo_night() -> Self {
        Self {
            name: "Tokyo Night".to_string(),
            bg: Color::Rgb(26, 27, 38),
            fg: Color::Rgb(192, 202, 245),
            accent: Color::Rgb(122, 162, 247),   // Blue
            success: Color::Rgb(158, 206, 106),  // Green
            warning: Color::Rgb(224, 175, 104),  // Yellow
            error: Color::Rgb(247, 118, 142),    // Red
            muted: Color::Rgb(86, 95, 137),
            highlight_bg: Color::Rgb(41, 46, 66),
            highlight_fg: Color::Rgb(192, 202, 245),
            border: Color::Rgb(86, 95, 137),
            tab_bg: Color::Rgb(26, 27, 38),
            tab_active: Color::Rgb(122, 162, 247),
            tab_inactive: Color::Rgb(86, 95, 137),
            sparkline: Color::Rgb(125, 207, 255),// Cyan
            log_timestamp: Color::Rgb(86, 95, 137),
            log_info: Color::Rgb(125, 207, 255),
            log_warn: Color::Rgb(224, 175, 104),
            log_error: Color::Rgb(247, 118, 142),
            log_debug: Color::Rgb(86, 95, 137),
        }
    }

    /// Get a theme by name.
    pub fn from_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "light" => Self::light(),
            "dracula" => Self::dracula(),
            "nord" => Self::nord(),
            "gruvbox" => Self::gruvbox(),
            "tokyo_night" | "tokyo-night" | "tokyonight" => Self::tokyo_night(),
            _ => Self::dark(),
        }
    }

    /// List all available theme names.
    pub fn available_themes() -> Vec<&'static str> {
        vec!["dark", "light", "dracula", "nord", "gruvbox", "tokyo_night"]
    }
}

use std::sync::OnceLock;

/// Global theme state for the application.
static CURRENT_THEME: OnceLock<Theme> = OnceLock::new();

/// Get the current theme.
pub fn current_theme() -> &'static Theme {
    CURRENT_THEME.get_or_init(Theme::default)
}

/// Initialize the theme (can only be called once at startup).
pub fn init_theme(theme: Theme) {
    let _ = CURRENT_THEME.set(theme);
}

/// Initialize theme by name (can only be called once at startup).
pub fn init_theme_by_name(name: &str) {
    init_theme(Theme::from_name(name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_from_name() {
        let dark = Theme::from_name("dark");
        assert_eq!(dark.name, "Dark");

        let light = Theme::from_name("light");
        assert_eq!(light.name, "Light");

        let dracula = Theme::from_name("dracula");
        assert_eq!(dracula.name, "Dracula");

        // Unknown name should default to dark
        let unknown = Theme::from_name("unknown");
        assert_eq!(unknown.name, "Dark");
    }

    #[test]
    fn test_available_themes() {
        let themes = Theme::available_themes();
        assert!(themes.contains(&"dark"));
        assert!(themes.contains(&"light"));
        assert!(themes.contains(&"dracula"));
        assert!(themes.contains(&"nord"));
        assert!(themes.contains(&"gruvbox"));
    }
}
