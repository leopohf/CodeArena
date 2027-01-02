use codearena_core::exercises::model::Difficulty;
use gpui_kit::component::label::Label;
use gpui_kit::*;

use crate::theme::tokens;

pub fn label(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}

pub fn difficulty_badge(difficulty: Difficulty, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let (background, text) = match difficulty {
        Difficulty::Easy => (t.ok_bg, t.ok_text),
        Difficulty::Medium => (t.warn_bg, t.warn_text),
        Difficulty::Hard => (t.err_bg, t.err_text),
    };
    Label::new(label(difficulty))
        .flex_none()
        .px(px(10.))
        .py(px(4.))
        .rounded_full()
        .line_height(px(15.))
        .bg(background)
        .text_color(text)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
}
