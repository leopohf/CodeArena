//! The terminal's colours, from the design tokens.

use gpui_kit::{rgb, Hsla, Rgba};

use crate::theme::Tokens;

#[derive(Clone)]
pub struct Palette {
    pub background: Hsla,
    pub foreground: Hsla,
    pub cursor: Hsla,
    pub selection: Hsla,
    /// The eight ANSI colours and their bright versions.
    pub ansi: [Hsla; 16],
}

pub fn palette(t: &Tokens) -> Palette {
    let light = luminance(t.terminal_bg) > 0.5;
    // Cyan has no design token; one shade per theme, readable on its background.
    let (cyan, bright_cyan) = if light {
        (0x0f7c8c, 0x0b6370)
    } else {
        (0x89ddff, 0xb2ebff)
    };
    let pick = |on_light, on_dark| if light { on_light } else { on_dark };
    Palette {
        background: t.terminal_bg,
        foreground: t.text,
        cursor: t.accent,
        selection: t.selected,
        ansi: [
            // On a dark background "black" is a dim grey and "white" the soft
            // text; on white they swap so neither disappears.
            pick(t.text, t.border_strong),
            t.err,
            // `ok` and `warn` are too pale on white for text (under 4.5:1).
            pick(t.ok_text, t.ok),
            pick(t.warn_text, t.warn),
            t.syntax_function,
            t.syntax_keyword,
            rgb(cyan).into(),
            pick(t.text_muted, t.text_soft),
            pick(t.text_soft, t.text_faint),
            t.err_text,
            t.ok_text,
            t.warn_text,
            t.accent,
            t.syntax_keyword,
            rgb(bright_cyan).into(),
            pick(t.text_faint, t.text),
        ],
    }
}

impl Palette {
    /// One of xterm's 256 colours.
    pub fn indexed(&self, index: u8) -> Hsla {
        match index {
            0..=15 => self.ansi[index as usize],
            16..=231 => {
                let level = |n: u32| if n == 0 { 0 } else { 55 + n * 40 };
                let i = u32::from(index) - 16;
                rgb(level(i / 36) << 16 | level(i / 6 % 6) << 8 | level(i % 6)).into()
            }
            232..=255 => rgb((8 + (u32::from(index) - 232) * 10) * 0x01_01_01).into(),
        }
    }
}

/// WCAG relative luminance, 0 to 1.
fn luminance(colour: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = colour.into();
    let linear = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

#[cfg(test)]
mod tests {
    use super::{luminance, palette};
    use crate::theme::Tokens;
    use gpui_kit::{rgb, Hsla};

    /// WCAG contrast ratio, 1 to 21.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn maps_tokens_to_the_palette() {
        let dark = palette(&Tokens::dark());
        assert_eq!(dark.background, rgb(0x0a0c0f).into());
        assert_eq!(dark.foreground, rgb(0xe7e9ee).into());
        assert_eq!(dark.cursor, rgb(0x7ab4ff).into());
        assert_eq!(dark.selection, rgb(0x1f2633).into());
        assert_eq!(dark.ansi[1], rgb(0xff8a7a).into());
        assert_eq!(dark.ansi[2], rgb(0x4fd18b).into());
        assert_eq!(dark.ansi[4], rgb(0x82aaff).into());
        assert_eq!(dark.ansi[5], rgb(0xc792ea).into());

        let light = palette(&Tokens::light());
        assert_eq!(light.background, rgb(0xffffff).into());
        assert_eq!(light.foreground, rgb(0x14171c).into());
        // On white, "black" must be the darkest text colour, not the background.
        assert_eq!(light.ansi[0], rgb(0x14171c).into());
    }

    #[test]
    fn no_ansi_colour_is_invisible() {
        for tokens in [Tokens::dark(), Tokens::light()] {
            let palette = palette(&tokens);
            assert!(palette.ansi.iter().all(|c| *c != palette.background));
        }
    }

    #[test]
    fn light_terminal_colours_have_contrast() {
        let light = palette(&Tokens::light());
        // Black and white are the default text and background: their use is
        // set by programs, so only the coloured ones are checked.
        for (i, colour) in light.ansi[1..7].iter().enumerate() {
            let ratio = contrast(*colour, light.background);
            assert!(ratio >= 4.5, "colour {}: {ratio}", i + 1);
        }
        assert!(contrast(light.foreground, light.background) >= 7.);
    }

    #[test]
    fn the_256_colours_follow_xterm() {
        let palette = palette(&Tokens::dark());
        assert_eq!(palette.indexed(16), rgb(0x000000).into());
        assert_eq!(palette.indexed(196), rgb(0xff0000).into());
        assert_eq!(palette.indexed(231), rgb(0xffffff).into());
        assert_eq!(palette.indexed(232), rgb(0x080808).into());
        assert_eq!(palette.indexed(255), rgb(0xeeeeee).into());
    }
}
