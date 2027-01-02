//! What the last run said.

use codearena_core::execution::report::{CaseResult, CaseStatus, Outcome, RunMode, RunReport};
use gpui_kit::base::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::announced::announced;
use crate::logic::results::{error_title, status_label, summary};
use crate::theme::tokens;

/// The last run of an exercise.
pub enum LastRun {
    None,
    Running,
    Failed(SharedString),
    Done(Box<RunReport>),
}

pub fn test_results(run: &LastRun, num_cases: usize, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let message = |text: &'static str| {
        Label::new(text)
            .id("results-message")
            .px(px(24.))
            .py(px(20.))
            .text_size(px(14.))
            .text_color(t.text_muted)
    };
    let announcement: SharedString = match run {
        LastRun::None => "".into(),
        LastRun::Running => "Ejecutando…".into(),
        LastRun::Failed(error) => error.clone(),
        LastRun::Done(r) if r.outcome == Outcome::CompileError => error_title(r.language).into(),
        LastRun::Done(r) => summary(r).into(),
    };
    div()
        .id("results")
        .size_full()
        .overflow_y_scrollbar()
        // Always present, so screen readers announce each change; the table
        // is read on demand instead of being announced in full.
        .child(
            div()
                .absolute()
                .size(px(1.))
                .overflow_hidden()
                .opacity(0.)
                .child(announced("results-announcement", announcement, |region| {
                    region
                })),
        )
        .when(num_cases == 0, |content| {
            content.child(notice(
                "no-cases",
                "Este ejercicio todavía no tiene casos de prueba.",
                cx,
            ))
        })
        .map(|content| match run {
            LastRun::None => content.child(message(
                "Pulsa Ejecutar para probar tu solución con los casos visibles.",
            )),
            LastRun::Running => content.child(message("Ejecutando…")),
            LastRun::Failed(error) => content.child(
                div()
                    .id("run-error")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .mx(px(24.))
                    .my(px(16.))
                    .px(px(16.))
                    .py(px(12.))
                    .rounded(px(8.))
                    .bg(t.err_bg)
                    .text_color(t.err_text)
                    .text_size(px(14.))
                    .child(error.clone()),
            ),
            LastRun::Done(report) if report.outcome == Outcome::CompileError => content.child(
                div()
                    .px(px(24.))
                    .py(px(16.))
                    .child(
                        Label::new(error_title(report.language))
                            .id("compile-error")
                            .mb(px(10.))
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.err_text),
                    )
                    .child(mono_block(
                        "compile-output",
                        report.compile_output.clone().unwrap_or_default(),
                        cx,
                    )),
            ),
            LastRun::Done(report) => content.child(done(report, cx)),
        })
}

fn done(report: &RunReport, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .children(
            report
                .progress_error
                .clone()
                .map(|error| notice("progress-error", error, cx)),
        )
        .when(report.revealed, |results| {
            results.child(notice(
                "revealed",
                "Se muestran los casos ocultos porque llevas 5 envíos fallidos en este ejercicio.",
                cx,
            ))
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .child(score(report, cx))
                .child(cases(report, cx)),
        )
        .when(!report.output.is_empty(), |results| {
            let title = if report.output_truncated {
                "SALIDA DEL PROGRAMA (recortada)"
            } else {
                "SALIDA DEL PROGRAMA"
            };
            results.child(
                div()
                    .px(px(24.))
                    .py(px(16.))
                    .child(caption("output-title", title, cx).mb(px(10.)))
                    .child(mono_block("output", report.output.clone(), cx)),
            )
        })
        .text_color(t.text_soft)
}

fn score(report: &RunReport, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let (title, value, of) = match report.mode {
        RunMode::Submit => ("PUNTUACIÓN", report.score.unwrap_or(0) as usize, 100),
        RunMode::Run => ("CASOS VISIBLES", report.passed, report.total),
    };
    div()
        .flex_none()
        // Wider if the summary needs it.
        .min_w(px(240.))
        .px(px(24.))
        .py(px(20.))
        .border_r_1()
        .border_color(t.border)
        .child(caption("score-title", title, cx).mb(px(6.)))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(4.))
                .mb(px(12.))
                .child(
                    Label::new(value.to_string())
                        .id("score")
                        .text_size(px(44.))
                        .line_height(px(48.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text),
                )
                .child(
                    Label::new(format!("/ {of}"))
                        .id("score-of")
                        .text_size(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_muted),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(4.))
                .mb(px(12.))
                .children(report.cases.iter().map(|case| {
                    let colour = match case.status {
                        CaseStatus::Passed => t.ok,
                        CaseStatus::NotRun => t.text_faint,
                        _ => t.err,
                    };
                    div().flex_1().h(px(8.)).rounded(px(2.)).bg(colour)
                })),
        )
        .child(
            Label::new(summary(report))
                .id("summary")
                .text_size(px(14.))
                .whitespace_nowrap()
                .text_color(t.text_soft),
        )
}

const COLUMNS: [&str; 5] = ["Caso", "Entrada", "Esperado", "Obtenido", "Resultado"];

/// Gives a cell the width of its column.
fn sized<E: Styled>(cell: E, column: usize) -> E {
    let cell = cell.flex().items_center().min_h(px(34.)).pr(px(12.));
    match column {
        0 => cell.flex_none().w(px(52.)),
        4 => cell.flex_none().w(px(140.)),
        _ => cell.flex_1().w(px(0.)).min_w_0(),
    }
}

fn cases(report: &RunReport, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .flex_1()
        .min_w(px(420.))
        .px(px(24.))
        .pt(px(8.))
        .pb(px(16.))
        .child(
            Table::new("cases")
                .accessibility_label("Casos de prueba")
                .row_count(report.cases.len() + 1)
                .column_count(COLUMNS.len())
                .w_full()
                .text_size(px(13.))
                .child(
                    TableHeader::new("cases-head").child(
                        TableRow::new("cases-head-row", 1)
                            .flex()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_muted)
                            .children(COLUMNS.into_iter().enumerate().map(|(i, name)| {
                                TableHead::new(("cases-column", i), i + 1)
                                    .aria_label(name)
                                    .map(|cell| sized(cell, i))
                                    .child(name.to_uppercase())
                            })),
                    ),
                )
                .child(
                    TableBody::new("cases-body").children(
                        report
                            .cases
                            .iter()
                            .enumerate()
                            .map(|(i, case)| row(i, case, report.revealed, cx)),
                    ),
                ),
        )
}

fn row(ix: usize, case: &CaseResult, revealed: bool, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let mono = cx.theme().mono_font_family.clone();
    let hidden = case.hidden && !revealed;
    let value = |text: &Option<String>| text.clone().unwrap_or("—".into());
    let cell = |i: usize| sized(TableCell::new(("cell", i), i + 1), i);
    let text = |i: usize, text: String, faint: bool| {
        cell(i).font_family(mono.clone()).child(
            Label::new(text)
                .id(("value", i))
                .min_w_0()
                .text_color(if faint { t.text_faint } else { t.text_soft }),
        )
    };
    let (icon, colour) = match case.status {
        CaseStatus::Passed => ("✓ ", t.ok),
        CaseStatus::Failed => ("✕ ", t.err),
        CaseStatus::Error => ("", t.err_text),
        CaseStatus::Timeout => ("", t.warn_text),
        CaseStatus::NotRun => ("", t.text_faint),
    };
    TableRow::new(("case", ix), ix + 2)
        .border_t_1()
        .border_color(t.divider)
        .child(
            div()
                .flex()
                .child(text(0, case.number.to_string(), false))
                .map(|row| {
                    if hidden {
                        row.child(
                            cell(1).italic().child(
                                Label::new("Caso oculto")
                                    .id("hidden")
                                    .text_color(t.text_faint),
                            ),
                        )
                        .child(text(2, "—".into(), true))
                        .child(text(3, "—".into(), true))
                    } else {
                        row.child(text(1, value(&case.input), false))
                            .child(text(2, value(&case.expected), false))
                            .child(text(3, value(&case.actual), false))
                    }
                })
                .child(
                    cell(4).font_weight(FontWeight::SEMIBOLD).child(
                        div().flex().text_color(colour).child(icon).child(
                            Label::new(status_label(case.status))
                                .id("status")
                                .text_color(colour),
                        ),
                    ),
                ),
        )
        .children(case.message.clone().map(|message| {
            Label::new(message)
                .id("message")
                .pl(px(52.))
                .pb(px(8.))
                .font_family(mono.clone())
                .text_size(px(12.))
                .text_color(t.text_muted)
        }))
}

fn caption(id: &'static str, text: &'static str, cx: &App) -> Label {
    Label::new(text)
        .id(id)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens(cx).text_muted)
}

fn notice(id: &'static str, text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .mt(px(16.))
        .mx(px(24.))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(t.warn_bg)
        .text_size(px(14.))
        .text_color(t.warn_text)
        .child(announced(id, text, |region| region.text_color(t.warn_text)))
}

pub fn mono_block(id: &'static str, text: String, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    div()
        .px(px(14.))
        .py(px(12.))
        .border_1()
        .border_color(t.border)
        .rounded(px(8.))
        .bg(t.terminal_bg)
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(12.))
        .line_height(px(19.))
        .child(
            Label::new(text)
                .id(id)
                .selectable(true)
                .text_color(t.text_soft),
        )
}
