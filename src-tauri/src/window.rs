//! Paints the window for the theme before the page loads.

use codearena_core::config::appearance::Theme;
use tauri::window::Color;

/// `--bg` of each theme in `src/styles/tokens.css`: the window is painted
/// with it before the page loads, so there is no flash of the other theme.
pub const DARK_BACKGROUND: Color = Color(0x0e, 0x10, 0x14, 0xff);
pub const LIGHT_BACKGROUND: Color = Color(0xf7, 0xf8, 0xfa, 0xff);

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
}
