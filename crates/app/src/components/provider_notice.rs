//! Warns that no AI provider is set up, with the way to the settings.

use std::rc::Rc;

use gpui_kit::component::label::Label;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::announced::announced;
use crate::components::button::button;
use crate::logic::generation::ai_configured;
use crate::theme::tokens;

/// Opens Ajustes › IA and calls back when they close.
pub type OpenAiSettings = Rc<dyn Fn(OnClosed, &mut Window, &mut App)>;
pub type OnClosed = Box<dyn Fn(&mut App)>;

pub struct ProviderNotice {
    text: &'static str,
    missing: bool,
    open_settings: OpenAiSettings,
}

impl ProviderNotice {
    pub fn new(text: &'static str, open_settings: OpenAiSettings, cx: &mut Context<Self>) -> Self {
        let mut notice = Self {
            text,
            missing: false,
            open_settings,
        };
        notice.check(cx);
        notice
    }

    /// Known to be missing: if the check fails, generating will say why.
    pub fn missing(&self) -> bool {
        self.missing
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        let configured = Backend::call(cx, |core| async move {
            let keys = core.ai_key_status().await?;
            Ok(ai_configured(&core.config().ai, &keys))
        });
        cx.spawn(async move |this, cx| {
            let configured = configured.await.unwrap_or(true);
            this.update(cx, |this, cx| {
                this.missing = !configured;
                cx.notify();
            })
        })
        .detach();
    }

    pub fn open_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let closed: OnClosed = Box::new(move |cx| _ = this.update(cx, |this, cx| this.check(cx)));
        (self.open_settings)(closed, window, cx);
    }
}

impl Render for ProviderNotice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const OPEN: &str = "Abrir Ajustes › IA";
        let t = tokens(cx);
        warning(cx)
            .child(div().flex_1().min_w_0().child(announced(
                "provider-notice",
                self.text,
                |region| region,
            )))
            .child(
                button("provider-settings", OPEN, cx)
                    .min_h(px(36.))
                    .px(px(12.))
                    .bg(t.warn)
                    .text_color(t.on_accent)
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)))
                    .child(OPEN),
            )
    }
}

fn warning(cx: &App) -> Div {
    let t = tokens(cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(12.))
        .bg(t.warn_bg)
        .text_color(t.warn_text)
        .text_size(px(14.))
}

/// Why some inputs of the AI are not in the draft.
pub fn discarded(reasons: &[String], cx: &App) -> Option<impl IntoElement> {
    if reasons.is_empty() {
        return None;
    }
    let title = format!("Se descartaron {} entradas:", reasons.len());
    let reasons = reasons.iter().enumerate().map(|(i, reason)| {
        Label::new(format!("•  {reason}"))
            .id(("discarded", i))
            .pl(px(6.))
    });
    Some(
        warning(cx)
            .flex_col()
            .items_start()
            .gap(px(6.))
            .child(announced("discarded", title, |region| region))
            .children(reasons),
    )
}
