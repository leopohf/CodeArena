//! Draws the screen of the terminal.

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Point as GridPoint;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use gpui_kit::*;

use super::shell::Listener;
use crate::logic::terminal_theme::Palette;

/// Font and cell of the grid.
#[derive(Clone, PartialEq)]
pub struct Metrics {
    pub font: Font,
    pub size: Pixels,
    pub cell: Size<Pixels>,
}

impl Metrics {
    pub fn new(family: SharedString, size: Pixels, window: &Window) -> Self {
        let mut font = font(family);
        // Nerd Fonts, when installed, draw the symbols of prompts like
        // Starship or powerlevel10k that the code font lacks.
        font.fallbacks = Some(FontFallbacks::from_fonts(
            [
                "JetBrainsMono Nerd Font",
                "Symbols Nerd Font Mono",
                "MesloLGS NF",
                "Hack Nerd Font",
            ]
            .map(String::from)
            .into(),
        ));
        let text = window.text_system();
        let id = text.resolve_font(&font);
        let width = text
            .advance(id, size, 'm')
            .map_or(size * 0.6, |advance| advance.width);
        // 1.2 times the natural height of the letters, as xterm.js does.
        let natural = text.ascent(id, size) + text.descent(id, size).abs();
        let height = (natural.ceil() * 1.2).floor();
        Metrics {
            font,
            size,
            cell: gpui_kit::size(width, height),
        }
    }
}

/// Text that starts at a given column. Characters that do not take exactly
/// one cell have a segment of their own, so the rest stays aligned.
struct Segment {
    row: usize,
    column: usize,
    text: String,
    runs: Vec<TextRun>,
    aligned: bool,
}

/// What is on screen at one moment, ready to paint.
pub struct Frame {
    metrics: Metrics,
    background: Hsla,
    fills: Vec<(usize, usize, Hsla)>,
    segments: Vec<Segment>,
    cursor: Option<(usize, usize, CursorShape)>,
    cursor_colour: Hsla,
}

pub fn rgb_of(colour: Hsla) -> Rgb {
    let Rgba { r, g, b, .. } = colour.into();
    let byte = |c: f32| (c * 255.).round() as u8;
    Rgb {
        r: byte(r),
        g: byte(g),
        b: byte(b),
    }
}

/// A colour as programs number them: 256 colours, text, background and cursor.
pub fn numbered(index: usize, palette: &Palette) -> Hsla {
    match index {
        0..=255 => palette.indexed(index as u8),
        i if i == NamedColor::Background as usize => palette.background,
        i if i == NamedColor::Cursor as usize => palette.cursor,
        _ => palette.foreground,
    }
}

fn colour(colour: Color, changed: &Colors, palette: &Palette) -> Hsla {
    let index = match colour {
        Color::Spec(c) => return rgb(u32::from_be_bytes([0, c.r, c.g, c.b])).into(),
        Color::Indexed(index) => index as usize,
        Color::Named(name) => name as usize,
    };
    match changed[index] {
        Some(c) => rgb(u32::from_be_bytes([0, c.r, c.g, c.b])).into(),
        None => numbered(index, palette),
    }
}

impl Frame {
    pub fn new(term: &Term<Listener>, metrics: Metrics, palette: &Palette, focused: bool) -> Self {
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let row_of = |point: GridPoint| usize::try_from(point.line.0 + offset).ok();
        let shape = match content.cursor.shape {
            CursorShape::Block if !focused => CursorShape::HollowBlock,
            shape => shape,
        };
        let cursor = row_of(content.cursor.point)
            .filter(|row| *row < term.screen_lines() && shape != CursorShape::Hidden)
            .map(|row| (row, content.cursor.point.column.0, shape));
        let mut frame = Frame {
            background: palette.background,
            fills: Vec::new(),
            segments: Vec::new(),
            cursor,
            cursor_colour: palette.cursor,
            metrics,
        };
        for cell in content.display_iter {
            let Some(row) = row_of(cell.point) else {
                continue;
            };
            let column = cell.point.column.0;
            let (mut text, mut fill) = (
                colour(cell.fg, content.colors, palette),
                colour(cell.bg, content.colors, palette),
            );
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut text, &mut fill);
            }
            if content.selection.is_some_and(|s| s.contains(cell.point)) {
                fill = palette.selection;
            }
            if cell.flags.contains(Flags::DIM) {
                text = text.opacity(0.6);
            }
            if frame.cursor == Some((row, column, CursorShape::Block)) {
                text = palette.background;
            }
            if fill != palette.background {
                frame.fills.push((row, column, fill));
            }
            frame.add(row, column, &cell, text);
        }
        frame
    }

    fn add(&mut self, row: usize, column: usize, cell: &Cell, colour: Hsla) {
        let hidden = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN;
        let underlined = cell.flags.intersects(Flags::ALL_UNDERLINES);
        let struck = cell.flags.contains(Flags::STRIKEOUT);
        if cell.flags.intersects(hidden) || (cell.c == ' ' && !underlined && !struck) {
            return;
        }
        let mut text = String::from(if cell.c == '\t' { ' ' } else { cell.c });
        text.extend(cell.zerowidth().into_iter().flatten());
        let aligned = !cell.flags.contains(Flags::WIDE_CHAR) && cell.zerowidth().is_none();

        let mut font = self.metrics.font.clone();
        if cell.flags.contains(Flags::BOLD) {
            font.weight = FontWeight::BOLD;
        }
        if cell.flags.contains(Flags::ITALIC) {
            font.style = FontStyle::Italic;
        }
        let run = TextRun {
            len: text.len(),
            font,
            color: colour,
            background_color: None,
            underline: underlined.then_some(UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: cell.flags.contains(Flags::UNDERCURL),
            }),
            strikethrough: struck.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
        };
        if let Some(last) = self.segments.last_mut() {
            let next = last.column + last.text.chars().count();
            if aligned && last.aligned && last.row == row && next == column {
                last.text.push_str(&text);
                match last.runs.last_mut() {
                    Some(previous)
                        if previous.font == run.font
                            && previous.color == run.color
                            && previous.underline == run.underline
                            && previous.strikethrough == run.strikethrough =>
                    {
                        previous.len += run.len;
                    }
                    _ => last.runs.push(run),
                }
                return;
            }
        }
        self.segments.push(Segment {
            row,
            column,
            text,
            runs: vec![run],
            aligned,
        });
    }

    /// `composing` is drawn at the cursor until the input method commits it.
    pub fn paint(self, origin: Point<Pixels>, composing: &str, window: &mut Window, cx: &mut App) {
        let cell = self.metrics.cell;
        let at = |row: usize, column: usize| {
            origin + point(cell.width * column as f32, cell.height * row as f32)
        };
        for (row, column, colour) in self.fills {
            window.paint_quad(fill(Bounds::new(at(row, column), cell), colour));
        }
        if let Some((row, column, shape)) = self.cursor {
            let whole = Bounds::new(at(row, column), cell);
            let colour = self.cursor_colour;
            window.paint_quad(match shape {
                CursorShape::HollowBlock => outline(whole, colour, BorderStyle::Solid),
                CursorShape::Beam => {
                    fill(Bounds::new(whole.origin, size(px(2.), cell.height)), colour)
                }
                CursorShape::Underline => fill(
                    Bounds::new(
                        whole.origin + point(px(0.), cell.height - px(2.)),
                        size(cell.width, px(2.)),
                    ),
                    colour,
                ),
                CursorShape::Block | CursorShape::Hidden => fill(whole, colour),
            });
        }
        let mut draw = |origin, text: String, runs: &[TextRun], width| {
            let text_system = window.text_system().clone();
            let line = text_system.shape_line(text.into(), self.metrics.size, runs, width);
            _ = line.paint(origin, cell.height, TextAlign::Left, None, window, cx);
        };
        for s in self.segments {
            let width = s.aligned.then_some(cell.width);
            draw(at(s.row, s.column), s.text, &s.runs, width);
        }
        if let (Some((row, column, _)), false) = (self.cursor, composing.is_empty()) {
            let run = TextRun {
                len: composing.len(),
                font: self.metrics.font,
                color: self.background,
                background_color: Some(self.cursor_colour),
                underline: None,
                strikethrough: None,
            };
            draw(at(row, column), composing.to_string(), &[run], None);
        }
    }
}

#[cfg(all(test, unix))]
impl Frame {
    /// The column and text of every segment.
    pub fn pieces(&self) -> Vec<(usize, &str)> {
        let pieces = self.segments.iter();
        pieces.map(|s| (s.column, s.text.as_str())).collect()
    }
}
