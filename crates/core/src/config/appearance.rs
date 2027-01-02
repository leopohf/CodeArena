//! Theme, monospace font and terminal shell.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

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
    fn theme_values_are_english() {
        let json = serde_json::to_value(Appearance::default()).unwrap();
        assert_eq!(json["theme"], "dark");
        assert_eq!(json["monoFont"], "jetbrains");
        assert_eq!(json["fontSize"], 14);
    }
}
