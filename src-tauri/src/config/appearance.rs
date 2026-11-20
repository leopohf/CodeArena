//! Theme, monospace font and terminal shell.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::window::Color;

use crate::error::{AppError, AppResult};

/// `--bg` of each theme in `src/styles/tokens.css`: the window is painted
/// with it before the page loads, so there is no flash of the other theme.
pub const DARK_BACKGROUND: Color = Color(0x0e, 0x10, 0x14, 0xff);
pub const LIGHT_BACKGROUND: Color = Color(0xf7, 0xf8, 0xfa, 0xff);

pub const MIN_FONT_SIZE: u8 = 11;
pub const MAX_FONT_SIZE: u8 = 24;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonoFont {
    /// Bundled JetBrains Mono.
    #[default]
    Jetbrains,
    /// The system's monospace font.
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub theme: Theme,
    pub mono_font: MonoFont,
    /// Editor and terminal, in px.
    pub font_size: u8,
    /// Shell for the terminal instead of the user's default one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell: Option<PathBuf>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            mono_font: MonoFont::default(),
            font_size: 14,
            shell: None,
        }
    }
}

pub fn validate_font_size(size: u8) -> AppResult<u8> {
    if (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size) {
        Ok(size)
    } else {
        Err(AppError::Validation(format!(
            "El tamaño de letra debe estar entre {MIN_FONT_SIZE} y {MAX_FONT_SIZE}."
        )))
    }
}

/// Paints `window` for `theme` (the OS theme decides for "Sistema").
pub fn apply_to_window(window: &tauri::WebviewWindow, theme: Theme) {
    // The theme first: with "Sistema" the window must stop forcing the old
    // one before it can report what the OS shows.
    let (forced, _) = window_colors(theme, true);
    let _ = window.set_theme(forced);
    let os_dark = window
        .theme()
        .map(|t| t == tauri::Theme::Dark)
        .unwrap_or(true);
    let (_, background) = window_colors(theme, os_dark);
    let _ = window.set_background_color(Some(background));
}

/// Window theme (`None` follows the OS) and background colour.
pub fn window_colors(theme: Theme, os_dark: bool) -> (Option<tauri::Theme>, Color) {
    match theme {
        Theme::Dark => (Some(tauri::Theme::Dark), DARK_BACKGROUND),
        Theme::Light => (Some(tauri::Theme::Light), LIGHT_BACKGROUND),
        Theme::System if os_dark => (None, DARK_BACKGROUND),
        Theme::System => (None, LIGHT_BACKGROUND),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_dark_jetbrains_14() {
        let a = Appearance::default();
        assert_eq!(a.theme, Theme::Dark);
        assert_eq!(a.mono_font, MonoFont::Jetbrains);
        assert_eq!(a.font_size, 14);
        assert_eq!(a.shell, None);
    }

    #[test]
    fn font_size_out_of_range_is_rejected() {
        let ok = |size| validate_font_size(size).is_ok();
        assert!(ok(11) && ok(14) && ok(24));
        assert!(!ok(10) && !ok(25));
    }

    #[test]
    fn window_colors_follow_theme() {
        let (theme, bg) = window_colors(Theme::Dark, false);
        assert_eq!(theme, Some(tauri::Theme::Dark));
        assert_eq!(bg, DARK_BACKGROUND);
        let (theme, bg) = window_colors(Theme::Light, true);
        assert_eq!(theme, Some(tauri::Theme::Light));
        assert_eq!(bg, LIGHT_BACKGROUND);
        // "Sistema" lets the OS decide and paints what the OS shows now.
        assert_eq!(window_colors(Theme::System, true), (None, DARK_BACKGROUND));
        assert_eq!(
            window_colors(Theme::System, false),
            (None, LIGHT_BACKGROUND)
        );
    }

    #[test]
    fn theme_values_are_english() {
        let json = serde_json::to_value(Appearance::default()).unwrap();
        assert_eq!(json["theme"], "dark");
        assert_eq!(json["monoFont"], "jetbrains");
        assert_eq!(json["fontSize"], 14);
    }
}
