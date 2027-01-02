//! A statement, written in Markdown.

use gpui_kit::base::text::{TextView, TextViewStyle};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::theme::tokens;

/// Statements come from files anyone can share and from the AI: links lead
/// nowhere and no image is requested.
pub fn statement_text(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let mono = cx.theme().mono_font_family.clone();
    let mut inline = StyleRefinement::default()
        .font_family(mono.clone())
        .text_size(px(13.))
        .bg(t.surface_raised)
        .rounded(px(4.))
        .text_color(t.text);
    inline = inline.px(px(6.)).py(px(2.));
    let block = StyleRefinement::default()
        .px(px(16.))
        .py(px(14.))
        .border_1()
        .border_color(t.border)
        .rounded(px(8.))
        .bg(t.bg)
        .font_family(mono)
        .text_size(px(13.))
        .line_height(px(22.))
        .text_color(t.text_soft);
    let style = TextViewStyle::from_theme(&gpui_kit::base::Theme::global(cx))
        .with_foreground(t.text_soft)
        .with_strong(HighlightStyle {
            color: Some(t.text),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        })
        .with_paragraph_gap(rems(1.))
        .with_code_block(block)
        .with_inline_code_style(inline);

    TextView::markdown("statement-text", text)
        .style(style)
        .scrollable(false)
        .selectable(true)
        .link(|_, _| None)
        .image_source(|uri| {
            if uri.starts_with("data:") {
                uri.clone().into()
            } else {
                ImageSource::Custom(std::sync::Arc::new(|_, _| None))
            }
        })
}
