//! Stands in for a screen that is not migrated yet.

use gpui_kit::component::label::Label;
use gpui_kit::*;

use crate::theme::tokens;

pub fn unavailable(title: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            Label::new(title)
                .text_size(px(28.))
                .font_weight(FontWeight::BOLD),
        )
        .child(
            Label::new("Esta pantalla aún no está disponible en la versión de prueba.")
                .text_color(t.text_muted),
        )
}
