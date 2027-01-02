//! CodeArena's colours and fonts, and the kit's theme built from them.

use std::sync::Arc;

use codearena_core::config::appearance::{Appearance, MonoFont, Theme as ThemeChoice};
use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

pub const UI_FONT: &str = "Inter";
/// JetBrains Mono without ligatures: `=>` drawn as an arrow confuses learners.
pub const CODE_FONT: &str = "JetBrains Mono NL";

/// Defines one field per colour: `name: dark, light`.
macro_rules! tokens {
    ($($name:ident: $dark:literal, $light:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Tokens { $(pub $name: Hsla),* }

        impl Tokens {
            pub fn dark() -> Self { Tokens { $($name: rgb($dark).into()),* } }
            pub fn light() -> Self { Tokens { $($name: rgb($light).into()),* } }
        }

        /// Name, dark and light value of every token.
        #[cfg(test)]
        const TOKENS: &[(&str, u32, u32)] = &[$((stringify!($name), $dark, $light)),*];
    };
}

tokens! {
    bg: 0x0e1014, 0xf7f8fa;
    bg_sidebar: 0x13161c, 0xeef0f4;
    surface: 0x161920, 0xffffff;
    surface_raised: 0x1d212a, 0xf1f3f7;
    selected: 0x1f2633, 0xe3eaf6;
    border: 0x2a2f3a, 0xd5dae3;
    border_strong: 0x343a47, 0xc2c8d3;
    divider: 0x22262f, 0xe4e7ec;
    text: 0xe7e9ee, 0x14171c;
    text_soft: 0xc9ced8, 0x353b47;
    text_muted: 0xa0a8b8, 0x5a6272;
    text_faint: 0x5d6575, 0x8a92a2;
    accent: 0x7ab4ff, 0x1f5fbf;
    on_accent: 0x0e1014, 0xffffff;
    brand: 0x004d98, 0x004d98;
    brand_border: 0x2f6fb8, 0x004d98;
    on_brand: 0xffffff, 0xffffff;
    brand_alt: 0xa50044, 0xa50044;
    on_brand_alt: 0xffffff, 0xffffff;
    primary: 0xedbb00, 0xedbb00;
    primary_hover: 0xffd54a, 0xf5c92e;
    on_primary: 0x0e1014, 0x14171c;
    link: 0xedbb00, 0x004d98;
    link_hover: 0xffd54a, 0x003a73;
    highlight: 0xedbb00, 0x004d98;
    ok: 0x4fd18b, 0x1e8a52;
    ok_bg: 0x143224, 0xddf3e6;
    ok_text: 0x6fe0a2, 0x14663b;
    warn: 0xf2b45a, 0xb26a00;
    warn_bg: 0x3a2c12, 0xfbebd0;
    warn_text: 0xf5c46f, 0x7a4a00;
    err: 0xff8a7a, 0xc4372b;
    err_bg: 0x3d1a18, 0xfbe0dc;
    err_text: 0xff9c8f, 0x9a2a20;
    terminal_bg: 0x0a0c0f, 0xffffff;
    syntax_keyword: 0xc792ea, 0x8b3fbf;
    syntax_function: 0x82aaff, 0x1f5fbf;
    syntax_type: 0xffcb6b, 0x9a6400;
    syntax_string: 0xc3e88d, 0x2f7a1f;
    syntax_literal: 0xf78c6c, 0xb5461f;
    syntax_comment: 0x6b7385, 0x737b8c;
}

/// What the interface is painted with now.
struct Active {
    appearance: Appearance,
    tokens: Tokens,
}

impl Global for Active {}

/// The colours of the current theme.
pub fn tokens(cx: &App) -> Tokens {
    cx.global::<Active>().tokens
}

/// Applies the appearance settings to every window.
pub fn apply(appearance: &Appearance, cx: &mut App) {
    // First: with "Sistema" the app must stop forcing the old appearance
    // before it can report the system's.
    cx.set_window_appearance(match appearance.theme {
        ThemeChoice::Dark => Some(WindowAppearance::Dark),
        ThemeChoice::Light => Some(WindowAppearance::Light),
        ThemeChoice::System => None,
    });
    let dark = match appearance.theme {
        ThemeChoice::Dark => true,
        ThemeChoice::Light => false,
        ThemeChoice::System => is_dark(cx.window_appearance()),
    };
    paint(appearance, dark, cx);
}

/// With "Sistema", follows the system when it switches between light and dark.
pub fn system_changed(system: WindowAppearance, cx: &mut App) {
    let appearance = cx.global::<Active>().appearance.clone();
    if appearance.theme == ThemeChoice::System {
        paint(&appearance, is_dark(system), cx);
    }
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

fn paint(appearance: &Appearance, dark: bool, cx: &mut App) {
    let t = if dark {
        Tokens::dark()
    } else {
        Tokens::light()
    };
    cx.set_global(Active {
        appearance: appearance.clone(),
        tokens: t,
    });
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let code_font = match appearance.mono_font {
        MonoFont::Jetbrains => CODE_FONT.into(),
        MonoFont::System => Theme::default().mono_font_family,
    };
    let code_size = px(appearance.font_size.into());
    let highlight = editor_colours(&t, dark);
    Theme::update(cx, |theme| {
        theme.highlight_theme = highlight;
        theme.font_family = UI_FONT.into();
        theme.font_size = px(14.);
        theme.mono_font_family = code_font;
        theme.mono_font_size = code_size;
        theme.radius = px(8.);
        theme.radius_lg = px(12.);

        let c = &mut theme.colors;
        c.background = t.bg;
        c.foreground = t.text;
        c.border = t.border;
        c.input = t.border_strong;
        c.ring = t.accent;
        c.caret = t.primary;
        c.selection = t.selected;
        c.muted = t.surface_raised;
        c.muted_foreground = t.text_muted;
        c.accent = t.selected;
        c.accent_foreground = t.text;
        c.popover = t.surface;
        c.popover_foreground = t.text;
        c.primary = t.primary;
        c.primary_hover = t.primary_hover;
        c.primary_active = t.primary_hover;
        c.primary_foreground = t.on_primary;
        c.button_primary = t.primary;
        c.button_primary_hover = t.primary_hover;
        c.button_primary_active = t.primary_hover;
        c.button_primary_foreground = t.on_primary;
        c.secondary = t.surface;
        c.secondary_hover = t.surface_raised;
        c.secondary_active = t.selected;
        c.secondary_foreground = t.text;
        c.link = t.link;
        c.link_hover = t.link_hover;
        c.link_active = t.link_hover;
        c.overlay = black().opacity(0.55);
    });
}

/// The colours of the code. The kit only builds its theme from JSON.
fn editor_colours(t: &Tokens, dark: bool) -> Arc<HighlightTheme> {
    let colour = |c: Hsla| serde_json::json!({ "color": c });
    let theme = serde_json::json!({
        "name": "CodeArena",
        "appearance": if dark { "dark" } else { "light" },
        "style": {
            "editor.background": t.bg,
            "editor.foreground": t.text,
            "editor.active_line.background": t.selected.opacity(0.45),
            "editor.line_number": t.text_faint,
            "editor.active_line_number": t.text_muted,
            "syntax": {
                "keyword": colour(t.syntax_keyword),
                "function": colour(t.syntax_function),
                "constructor": colour(t.syntax_type),
                "type": colour(t.syntax_type),
                "string": colour(t.syntax_string),
                "number": colour(t.syntax_literal),
                "boolean": colour(t.syntax_literal),
                "constant": colour(t.syntax_literal),
                "comment": { "color": t.syntax_comment, "font_style": "italic" },
                "comment.doc": { "color": t.syntax_comment, "font_style": "italic" },
            },
        },
    });
    serde_json::from_value(theme).map_or_else(
        |e| {
            eprintln!("Could not build the colours of the editor: {e}");
            HighlightTheme::default_dark()
        },
        Arc::new,
    )
}

#[cfg(test)]
mod tests {
    // No glob of gpui_kit: it would shadow Rust's #[test].
    use super::{editor_colours, Tokens, TOKENS};

    #[test]
    fn the_editor_gets_our_colours() {
        for (tokens, dark) in [(Tokens::dark(), true), (Tokens::light(), false)] {
            let theme = editor_colours(&tokens, dark);
            assert_eq!(theme.name, "CodeArena");
            let keyword = theme.style("keyword").and_then(|style| style.color);
            assert_eq!(keyword, Some(tokens.syntax_keyword));
        }
    }

    /// The web interface is the reference until it is removed.
    #[test]
    fn tokens_match_tokens_css() {
        let css = include_str!("../../../src/styles/tokens.css");
        let (dark, light) = css.split_once(":root[data-theme='light']").unwrap();
        let parse = |block: &str| -> Vec<(String, u32)> {
            block
                .lines()
                .filter_map(|line| {
                    let (name, value) = line.trim().strip_prefix("--")?.split_once(": #")?;
                    let hex = value.trim_end_matches(';');
                    Some((name.replace('-', "_"), u32::from_str_radix(hex, 16).ok()?))
                })
                .collect()
        };
        let ours = |pick: fn(&(&str, u32, u32)) -> u32| -> Vec<(String, u32)> {
            TOKENS.iter().map(|t| (t.0.to_string(), pick(t))).collect()
        };
        assert_eq!(ours(|t| t.1), parse(dark));
        let mut expected = parse(light);
        let mut actual = ours(|t| t.2);
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected);
    }
}
