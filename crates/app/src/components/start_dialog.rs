//! Asks how to solve an exercise: freely or against the clock.

use std::rc::Rc;

use codearena_core::exercises::loading::ExerciseSummary;
use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::component::label::Label;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::button::{button, focus_ring};
use crate::components::difficulty_badge::difficulty_badge;
use crate::logic::timed::minute_options;
use crate::theme::tokens;

/// Called with the time limit; `None` for none.
type OnStart = Rc<dyn Fn(Option<u32>, &mut Window, &mut App)>;

pub struct StartDialog {
    exercise: ExerciseSummary,
    max_minutes: u32,
    timed: bool,
    minutes: u32,
    free: FocusHandle,
    on_start: OnStart,
}

impl StartDialog {
    pub fn open(
        exercise: ExerciseSummary,
        max_minutes: u32,
        on_start: impl Fn(Option<u32>, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let free = cx.focus_handle();
        let content = cx.new(|_| StartDialog {
            exercise,
            max_minutes,
            timed: false,
            minutes: max_minutes,
            free: free.clone(),
            on_start: Rc::new(on_start),
        });
        window.open_dialog(cx, move |dialog, _, cx| {
            let t = tokens(cx);
            dialog
                .w(px(480.))
                .margin_top(px(140.))
                .p(px(28.))
                .rounded(px(16.))
                .border_color(t.border_strong)
                .bg(t.surface)
                // The kit's close button is named in English.
                .close_button(false)
                // Enter only acts on the focused control.
                .on_ok(|_, _, _| false)
                .child(content.clone())
        });
        free.focus(window, cx);
    }

    fn header(&self, cx: &App) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .min_w_0()
                    .child(
                        Label::new("COMENZAR EJERCICIO")
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_muted),
                    )
                    .child(
                        div()
                            .id("start-title")
                            .test_support()
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(self.exercise.title.clone())
                            .line_height(px(27.))
                            .text_size(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.highlight)
                            .child(self.exercise.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .children(self.exercise.difficulty.map(|d| difficulty_badge(d, cx)))
                            .child(
                                Label::new(self.exercise.topic.clone())
                                    .text_size(px(13.))
                                    .text_color(t.text_muted),
                            ),
                    ),
            )
            .child(
                button("start-close", "Cerrar", cx)
                    .size(px(44.))
                    .hover(|style| style.bg(t.surface_raised))
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .child(
                        svg()
                            .path("icons/close.svg")
                            .size(px(18.))
                            .text_color(t.text_muted),
                    ),
            )
    }

    fn mode(
        &self,
        timed: bool,
        label: &'static str,
        hint: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = tokens(cx);
        let on = self.timed == timed;
        Radio::new(if timed { "mode-timed" } else { "mode-free" })
            .checked(on)
            .accessibility_label(format!("{label}. {hint}"))
            .when(!timed, |radio| radio.track_focus(&self.free))
            .on_change({
                let dialog = cx.weak_entity();
                move |_, _, _, cx| {
                    _ = dialog.update(cx, |dialog, cx| {
                        dialog.timed = timed;
                        cx.notify();
                    });
                }
            })
            .flex()
            .items_start()
            .gap(px(12.))
            .px(px(16.))
            .py(px(14.))
            .rounded(px(12.))
            .border_1()
            .border_color(if on { t.primary } else { t.border })
            .when(on, |card| card.bg(t.primary.opacity(0.08)))
            .cursor_pointer()
            .focus_visible(|style| style.shadow(focus_ring(t)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .mt(px(2.))
                    .size(px(18.))
                    .rounded_full()
                    .map(|circle| {
                        if on {
                            circle
                                .bg(t.primary)
                                .child(div().size(px(6.)).rounded_full().bg(t.on_primary))
                        } else {
                            circle.border_2().border_color(t.text_faint)
                        }
                    }),
            )
            .child(
                // The radio's name already says both texts.
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .line_height(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .child(
                        div()
                            .line_height(px(16.))
                            .text_size(px(13.))
                            .text_color(t.text_muted)
                            .child(hint),
                    ),
            )
    }

    fn time(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let options = minute_options(self.max_minutes).into_iter().map(|m| {
            let on = m == self.minutes;
            let max = if m == self.max_minutes {
                " (máx.)"
            } else {
                ""
            };
            let label = format!("{m} min{max}");
            button(("minutes", m), label.clone(), cx)
                .aria_toggled(on.into())
                .min_h(px(44.))
                .px(px(14.))
                .border_1()
                .border_color(if on { t.primary } else { t.border_strong })
                .when(on, |button| button.bg(t.primary).text_color(t.on_primary))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(move |dialog, _, _, cx| {
                    dialog.minutes = m;
                    cx.notify();
                }))
                .child(label)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .border_1()
            .border_color(t.border)
            .rounded(px(12.))
            .bg(t.bg)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        Label::new("Tiempo disponible")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(4.))
                            .text_size(px(13.))
                            .child(
                                Label::new("Máximo para este ejercicio:").text_color(t.text_soft),
                            )
                            .child(
                                Label::new(format!("{} min", self.max_minutes))
                                    .font_family(crate::theme::CODE_FONT)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(t.highlight),
                            ),
                    ),
            )
            .child(
                div()
                    .id("minutes")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Minutos")
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(options.collect::<Vec<_>>()),
            )
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let start = if self.timed {
            format!("Comenzar · {} min", self.minutes)
        } else {
            "Comenzar".to_string()
        };
        div()
            .flex()
            .justify_end()
            .gap(px(10.))
            .child(
                button("start-cancel", "Cancelar", cx)
                    .min_h(px(44.))
                    .px(px(18.))
                    .border_1()
                    .border_color(t.border_strong)
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .child("Cancelar"),
            )
            .child(
                button("start-confirm", start.clone(), cx)
                    .min_h(px(44.))
                    .px(px(18.))
                    .bg(t.primary)
                    .hover(|style| style.bg(t.primary_hover))
                    .text_color(t.on_primary)
                    .font_weight(FontWeight::BOLD)
                    .on_click(cx.listener(|dialog, _, window, cx| {
                        window.close_dialog(cx);
                        (dialog.on_start)(dialog.timed.then_some(dialog.minutes), window, cx);
                    }))
                    .child(
                        svg()
                            .path("icons/play.svg")
                            .size(px(16.))
                            .text_color(t.on_primary),
                    )
                    .child(start),
            )
    }
}

impl Render for StartDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const QUESTION: &str = "¿Cómo quieres resolverlo?";
        // The kit can only name a dialog with its own title, in its own place.
        div()
            .id("start-dialog")
            .test_support()
            .role(Role::Group)
            .aria_label(self.exercise.title.clone())
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(self.header(cx))
            .child(
                div()
                    .id("start-modes")
                    .test_support()
                    .role(Role::Group)
                    .aria_label(QUESTION)
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("start-question")
                            .test_support()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(QUESTION),
                    )
                    .child(
                        RadioGroup::new("mode")
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(self.mode(
                                false,
                                "Sin límite de tiempo",
                                "Practica a tu ritmo.",
                                cx,
                            ))
                            .child(self.mode(
                                true,
                                "Con tiempo límite",
                                "Pon a prueba tu velocidad. Al agotarse el tiempo se envía tu última versión.",
                                cx,
                            )),
                    ),
            )
            .when(self.timed, |dialog| dialog.child(self.time(cx)))
            .child(self.footer(cx))
    }
}
