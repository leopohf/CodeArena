//! Every run of an exercise, and the detail of one.

use codearena_core::execution::report::CaseStatus;
use codearena_core::exercises::templates::Language;
use codearena_core::progress::attempts::Attempt;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::button::button;
use crate::logic::history::{attempt_action, attempt_state, format_attempt_date, AttemptState};
use crate::logic::progress_stats::{self, language_label};
use crate::logic::results::{format_ms, status_label};
use crate::logic::timed::format_clock;
use crate::theme::tokens;

pub enum HistoryEvent {
    /// Show the code of this run over the editor.
    View(Attempt),
    /// Put the code of this run in the editor.
    Restore(Attempt),
}

pub struct AttemptHistory {
    /// Newest first; `None` while it loads.
    attempts: Option<Vec<Attempt>>,
    error: Option<SharedString>,
    language: Language,
    /// The student's pick; `None` follows the newest run.
    picked: Option<u32>,
}

impl EventEmitter<HistoryEvent> for AttemptHistory {}

const WIDTHS: [f32; 6] = [40., 72., 60., 44., 52., 94.];

impl AttemptHistory {
    pub fn new(language: Language) -> Self {
        Self {
            attempts: None,
            error: None,
            language,
            picked: None,
        }
    }

    pub fn show(&mut self, attempts: Result<Vec<Attempt>, SharedString>, cx: &mut Context<Self>) {
        let newest = |list: &Option<Vec<Attempt>>| list.as_ref()?.first().map(|a| a.number);
        let before = newest(&self.attempts);
        match attempts {
            Ok(attempts) => {
                self.attempts = Some(attempts);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        if newest(&self.attempts) != before {
            self.picked = None;
        }
        cx.notify();
    }

    pub fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.language = language;
        cx.notify();
    }

    pub fn count(&self) -> usize {
        self.attempts.as_ref().map_or(0, Vec::len)
    }

    fn list(&self, attempts: &[Attempt], chosen: u32, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let head = [
            "#",
            "FECHA",
            "ACCIÓN",
            "CASOS",
            "PUNTOS",
            "TIEMPO",
            "RESULTADO",
        ];
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(t.border)
            .child(
                columns()
                    .flex_none()
                    .min_h(px(32.))
                    .px(px(16.))
                    .text_color(t.text_muted)
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .children(
                        head.into_iter()
                            .enumerate()
                            .map(|(i, name)| column(i, name)),
                    ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("attempts")
                        .role(Role::List)
                        .aria_label("Historial de ejecuciones")
                        .size_full()
                        .overflow_y_scrollbar()
                        .child(
                            div()
                                .px(px(8.))
                                .pb(px(8.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .children(attempts.iter().map(|a| self.row(a, chosen, cx))),
                        ),
                ),
            )
    }

    fn row(&self, a: &Attempt, chosen: u32, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let mono = cx.theme().mono_font_family.clone();
        let number = a.number;
        let state = attempt_state(a);
        let date = format_attempt_date(&a.date, progress_stats::now());
        let cases = format!("{}/{}", a.passed, a.total);
        let time = match (a.time_used_sec, a.time_limit_sec) {
            (Some(used), limit) => {
                let limit = (limit.unwrap_or(0) as f64 / 60.).round();
                format!("{} / {limit}m", format_clock(used))
            }
            _ => "Sin límite".into(),
        };
        let action = attempt_action(a);
        let label = format!(
            "#{number} {date} {action} {cases} {} {time} {}",
            a.score,
            state.label()
        );
        let picked = number == chosen;
        let timed = a.time_used_sec.is_some();
        button(("attempt", number as usize), label, cx)
            .aria_toggled(if picked {
                Toggled::True
            } else {
                Toggled::False
            })
            .w_full()
            .min_h(px(44.))
            .px(px(8.))
            .border_1()
            .border_color(if picked {
                t.brand_border
            } else {
                transparent_black()
            })
            .when(picked, |row| row.bg(t.selected))
            .text_size(px(13.))
            .text_color(t.text)
            .on_click(cx.listener(move |history, _, _, cx| {
                history.picked = Some(number);
                cx.notify();
            }))
            .child(
                columns()
                    .w_full()
                    .child(
                        column(0, format!("#{number}"))
                            .font_family(mono.clone())
                            .text_color(t.text_muted),
                    )
                    .child(column(1, date))
                    .child(column(2, action))
                    .child(column(3, cases).font_family(mono.clone()))
                    .child(
                        column(4, a.score.to_string())
                            .font_family(mono.clone())
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(column(5, time).map(|cell| {
                        if timed {
                            cell.font_family(mono).text_color(t.warn_text)
                        } else {
                            cell.text_size(px(12.)).text_color(t.text_muted)
                        }
                    }))
                    .child(
                        div()
                            .id("state")
                            .test_support()
                            .flex_1()
                            .min_w(px(76.))
                            .child(div().flex().child(pill(state, cx))),
                    ),
            )
    }

    fn detail(&self, a: &Attempt, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let mono = cx.theme().mono_font_family.clone();
        let language = language_label(a.language);
        let other = a.language != self.language;
        let (viewed, restored) = (a.clone(), a.clone());
        let date = format_attempt_date(&a.date, progress_stats::now());
        let title = format!("Ejecución #{} · {}", a.number, attempt_action(a));
        let facts = format!("{date} · {language} · {}", format_ms(a.duration_ms));
        let timed = a.time_used_sec.is_some();
        let small = |id: &'static str, text: String| {
            Label::new(text)
                .id(id)
                .text_size(px(12.))
                .text_color(t.text_muted)
        };
        let action = |id: &'static str, label: &'static str, cx: &App| {
            button(id, label, cx)
                .min_h(px(44.))
                .px(px(8.))
                .border_1()
                .border_color(t.border_strong)
                .rounded(px(6.))
                .text_color(t.text)
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .styles(|styles| styles.disabled(|style| style.opacity(0.5).cursor_default()))
                .child(label)
        };
        div()
            .flex_none()
            .w(px(380.))
            .h_full()
            .flex()
            .flex_col()
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("attempt-detail")
                        .size_full()
                        .overflow_y_scrollbar()
                        .child(
                            div()
                                .px(px(20.))
                                .pt(px(16.))
                                .pb(px(8.))
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .justify_between()
                                        .gap(px(12.))
                                        .child(
                                            div()
                                                .id("attempt-title")
                                                .test_support()
                                                .role(Role::Heading)
                                                .aria_level(3)
                                                .aria_label(title.clone())
                                                .text_size(px(15.))
                                                .font_weight(FontWeight::BOLD)
                                                .child(title),
                                        )
                                        .child(small("attempt-facts", facts)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(14.))
                                        .child(
                                            div()
                                                .flex()
                                                .items_baseline()
                                                .gap(px(4.))
                                                .child(
                                                    Label::new(a.score.to_string())
                                                        .id("attempt-score")
                                                        .text_size(px(30.))
                                                        .font_weight(FontWeight::BOLD),
                                                )
                                                .child(
                                                    Label::new("/ 100")
                                                        .id("attempt-of")
                                                        .text_size(px(14.))
                                                        .text_color(t.text_muted),
                                                ),
                                        )
                                        .child(pill(attempt_state(a), cx)),
                                )
                                .child(
                                    div()
                                        .px(px(12.))
                                        .py(px(8.))
                                        .border_1()
                                        .rounded(px(8.))
                                        .text_size(px(13.))
                                        .map(|clock| {
                                            if timed {
                                                clock.bg(t.warn_bg).border_color(t.warn_bg)
                                            } else {
                                                clock.bg(t.bg).border_color(t.border)
                                            }
                                        })
                                        .child(
                                            Label::new(clock(a)).id("attempt-clock").text_color(
                                                if timed { t.warn_text } else { t.text_muted },
                                            ),
                                        ),
                                )
                                .child(chips(a, cx))
                                .children(a.note.clone().map(|note| {
                                    div()
                                        .px(px(12.))
                                        .py(px(10.))
                                        .border_1()
                                        .border_color(t.border)
                                        .rounded(px(8.))
                                        .bg(t.bg)
                                        .font_family(mono)
                                        .text_size(px(12.))
                                        .line_height(px(18.))
                                        .child(
                                            Label::new(note)
                                                .id("attempt-note")
                                                .text_color(t.text_soft),
                                        )
                                }))
                                .when(other, |detail| {
                                    detail.child(small("attempt-language", other_language(a)))
                                }),
                        ),
                ),
            )
            // Always in view, however long the detail is.
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .gap(px(8.))
                    .mx(px(20.))
                    .pt(px(8.))
                    .pb(px(12.))
                    .border_t_1()
                    .border_color(t.border)
                    .child(
                        action("attempt-view", "Ver código de esta ejecución", cx).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(HistoryEvent::View(viewed.clone()));
                            }),
                        ),
                    )
                    .child(
                        action("attempt-restore", "Restaurar en el editor", cx)
                            .disabled(other)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(HistoryEvent::Restore(restored.clone()));
                            })),
                    ),
            )
    }
}

impl Render for AttemptHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let empty = |text: &'static str| {
            div().px(px(24.)).py(px(16.)).child(
                Label::new(text)
                    .id("history-empty")
                    .text_color(t.text_muted),
            )
        };
        if let Some(error) = &self.error {
            let text = format!("No se pudo cargar el historial: {error}");
            return div()
                .id("history-error")
                .test_support()
                .role(Role::Alert)
                .aria_label(text.clone())
                .mx(px(24.))
                .my(px(16.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(8.))
                .bg(t.err_bg)
                .text_color(t.err_text)
                .child(text)
                .into_any_element();
        }
        let Some(attempts) = &self.attempts else {
            return empty("Cargando historial…").into_any_element();
        };
        let picked = attempts.iter().find(|a| Some(a.number) == self.picked);
        let Some(chosen) = picked.or(attempts.first()) else {
            return empty("Todavía no hay ejecuciones de este ejercicio.").into_any_element();
        };
        div()
            .size_full()
            .flex()
            .child(self.list(attempts, chosen.number, cx))
            .child(self.detail(chosen, cx))
            .into_any_element()
    }
}

pub fn other_language(a: &Attempt) -> String {
    let language = language_label(a.language);
    format!("Esta ejecución es de {language}: cambia el lenguaje del editor para restaurarla.")
}

fn columns() -> Div {
    div().flex().items_center().gap(px(8.))
}

fn column(ix: usize, text: impl Into<SharedString>) -> Div {
    let cell = div().whitespace_nowrap().child(text.into());
    match WIDTHS.get(ix) {
        Some(width) => cell.flex_none().w(px(*width)),
        None => cell.flex_1().min_w(px(76.)),
    }
}

fn pill(state: AttemptState, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let (background, text) = match state {
        AttemptState::Passed => (t.ok_bg, t.ok_text),
        AttemptState::Partial => (t.warn_bg, t.warn_text),
        AttemptState::Error | AttemptState::Failed => (t.err_bg, t.err_text),
    };
    Label::new(state.label())
        .id("pill")
        .flex_none()
        .px(px(10.))
        .py(px(2.))
        .rounded_full()
        .bg(background)
        .text_color(text)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
}

fn clock(a: &Attempt) -> String {
    let (Some(used), Some(limit)) = (a.time_used_sec, a.time_limit_sec) else {
        return "Intento sin límite de tiempo".into();
    };
    let time = format!(
        "{} de {} (con tiempo límite)",
        format_clock(used),
        format_clock(limit)
    );
    if attempt_state(a) == AttemptState::Passed {
        format!("Resuelto en {time}")
    } else {
        format!("Tiempo empleado hasta esta ejecución: {time}")
    }
}

fn chips(a: &Attempt, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .id("attempt-cases")
        .role(Role::List)
        .aria_label("Resultado por caso")
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(a.cases.iter().map(|case| {
            let (background, text) = match case.status {
                CaseStatus::Passed => (t.ok_bg, t.ok_text),
                CaseStatus::NotRun => (t.surface_raised, t.text_muted),
                _ => (t.err_bg, t.err_text),
            };
            let status = status_label(case.status).to_lowercase();
            div()
                .id(("case", case.number))
                .test_support()
                .role(Role::ListItem)
                .aria_label(format!("Caso {}: {status}", case.number))
                .w(px(32.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .bg(background)
                .text_color(text)
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(case.number.to_string())
        }))
}
