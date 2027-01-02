//! Buttons as the web version draws them. The kit's own scale their text with
//! the theme and do not take the focus on a click, so a dialog opened from one
//! could not give it back.

use gpui_kit::base::Button;
use gpui_kit::*;

use crate::theme::{tokens, Tokens};

/// A button without colours; `label` is its accessible name.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let t = tokens(cx);
    Button::new(id)
        .accessibility_label(label)
        .flex_none()
        .gap(px(8.))
        .rounded(px(8.))
        .text_size(px(14.))
        .cursor_pointer()
        .focus_visible(|style| style.shadow(focus_ring(t)))
}

/// Drawn inside the element: no space taken, and nothing clips it.
pub fn focus_ring(t: Tokens) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: t.accent,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }]
}

/// A button at the foot of a form or a dialog.
pub fn action(id: &'static str, label: impl Into<SharedString>, cx: &App) -> Button {
    let t = tokens(cx);
    let label = label.into();
    button(id, label.clone(), cx)
        .min_h(px(40.))
        .px(px(16.))
        .border_1()
        .border_color(t.border_strong)
        .bg(t.surface)
        .text_color(t.text)
        .styles(|styles| styles.disabled(|style| style.opacity(0.5).cursor_default()))
        .child(label)
}

/// The action that the form or the dialog is for.
pub fn primary_action(id: &'static str, label: impl Into<SharedString>, cx: &App) -> Button {
    let t = tokens(cx);
    action(id, label, cx)
        .border_color(t.primary)
        .bg(t.primary)
        .text_color(t.on_primary)
        .font_weight(FontWeight::SEMIBOLD)
}
