//! A generation in progress: what it is doing and the answer as it arrives.

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use codearena_core::ai::generate::{GenerationEvent, Stage};
use codearena_core::error::AppResult;
use codearena_core::Core;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use tokio::sync::mpsc::unbounded_channel;

use crate::backend::Backend;
use crate::components::announced::announced;
use crate::components::button::action;
use crate::logic::generation::stage_label;
use crate::theme::tokens;

pub type OnEvent = Box<dyn Fn(GenerationEvent) + Send + Sync>;

/// Dropping it cancels the generation.
pub struct GenerationStream {
    id: u32,
    stage: Stage,
    text: String,
    scroll: ScrollHandle,
    _events: Task<()>,
}

impl GenerationStream {
    /// Starts `work`, which gets the number of the generation and where to
    /// send its events.
    pub fn start<T, F>(
        work: impl FnOnce(Arc<Core>, u32, OnEvent) -> F,
        cx: &mut App,
    ) -> (Entity<Self>, Task<AppResult<T>>)
    where
        T: Send + 'static,
        F: Future<Output = AppResult<T>> + Send + 'static,
    {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, mut events) = unbounded_channel();
        let on_event: OnEvent = Box::new(move |event| _ = sender.send(event));
        let result = Backend::call(cx, |core| work(core, id, on_event));
        let stream = cx.new(|cx| {
            cx.on_release(|this: &mut Self, cx| this.cancel(cx))
                .detach();
            Self {
                id,
                stage: Stage::Requesting,
                text: String::new(),
                scroll: ScrollHandle::new(),
                _events: cx.spawn(async move |this, cx| {
                    while let Some(event) = events.recv().await {
                        let shown = this.update(cx, |this, cx| {
                            match event {
                                GenerationEvent::Text { text } => this.text += &text,
                                GenerationEvent::Stage { stage } => this.stage = stage,
                            }
                            this.scroll.scroll_to_bottom();
                            cx.notify();
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                }),
            }
        });
        (stream, result)
    }

    /// Its result arrives as `AppError::Cancelled`.
    pub fn cancel(&self, cx: &App) {
        Backend::core(cx).cancel_generation(self.id);
    }
}

impl Render for GenerationStream {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(announced("stage", stage_label(self.stage), |region| {
                region.font_weight(FontWeight::SEMIBOLD)
            }))
            .child(
                div()
                    .relative()
                    .h(px(280.))
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(8.))
                    .bg(t.terminal_bg)
                    .child(
                        div()
                            .id("answer")
                            .role(Role::Region)
                            .aria_label("Respuesta de la IA")
                            .size_full()
                            .track_scroll(&self.scroll)
                            .overflow_y_scroll()
                            .px(px(14.))
                            .py(px(12.))
                            .child(
                                Label::new(self.text.clone())
                                    .id("answer-text")
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(12.))
                                    .line_height(px(19.))
                                    .text_color(t.text_soft),
                            ),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div().flex().justify_end().child(
                    action("generation-cancel", "Cancelar", cx)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                ),
            )
    }
}

pub fn actions() -> Div {
    div().flex().flex_wrap().justify_end().gap(px(12.))
}

/// What went wrong, announced at once.
pub fn error_box(text: SharedString, cx: &App) -> Div {
    let t = tokens(cx);
    div()
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(t.err_bg)
        .text_color(t.err_text)
        .child(announced("generation-error", text, |region| {
            region.assertive()
        }))
}
