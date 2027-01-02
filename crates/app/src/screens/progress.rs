//! "Mi progreso": the statistics and the submission history.

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use codearena_core::exercises::loading::ExerciseSummary;
use codearena_core::progress::export::ExportFormat;
use codearena_core::progress::store::Submission;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::menu_button::{plain_button, Chosen, MenuButton};
use crate::components::sidebar;
use crate::logic::progress_stats::{
    self, by_difficulty, by_topic, format_date, format_day, history, is_solved, language_label,
    overview, BarRow, Overview,
};
use crate::theme::tokens;

/// Thousands of submissions would make a slow table: newest first, in pages.
const PAGE: usize = 50;
const FORMATS: [ExportFormat; 2] = [ExportFormat::Json, ExportFormat::Yaml];
/// Name and share of the width of each column.
const COLUMNS: [(&str, f32); 6] = [
    ("Ejercicio", 0.267),
    ("Fecha", 0.155),
    ("Lenguaje", 0.148),
    ("Casos", 0.114),
    ("Puntuación", 0.169),
    ("Estado", 0.147),
];

type OnOpen = Rc<dyn Fn(String, &mut Window, &mut App)>;

struct Loaded {
    stats: Overview,
    difficulty: Vec<BarRow>,
    topics: Vec<BarRow>,
    rows: Vec<Submission>,
    /// Exercises that still exist and have no errors.
    openable: HashSet<String>,
}

impl Loaded {
    fn new(subs: &[Submission], exercises: &[ExerciseSummary]) -> Self {
        Self {
            stats: overview(subs, exercises),
            difficulty: by_difficulty(subs, exercises),
            topics: by_topic(subs, exercises),
            rows: history(subs),
            openable: exercises
                .iter()
                .filter(|e| e.errors.is_empty())
                .map(|e| e.id.clone())
                .collect(),
        }
    }
}

pub struct ProgressScreen {
    on_open: OnOpen,
    now: jiff::civil::DateTime,
    name: Option<String>,
    /// `None` while it loads.
    history: Option<Result<Loaded, String>>,
    recovered_from: Option<String>,
    shown: usize,
    export_button: Entity<MenuButton>,
    /// Where the export was saved, or why it was not.
    export_result: Option<Result<String, String>>,
    _loading: Task<()>,
    _export: Subscription,
}

impl ProgressScreen {
    pub fn new(
        on_open: impl Fn(String, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let export_button = cx.new(|cx| {
            MenuButton::new(
                "export",
                "icons/codearena/download.svg",
                "Exportar",
                "Formato de exportación",
                &["JSON", "YAML"],
                window,
                cx,
            )
        });
        let loading = Backend::call(cx, |core| async move {
            Ok((core.progress().await?, core.exercises().await?))
        });
        Self {
            on_open: Rc::new(on_open),
            now: progress_stats::now(),
            name: None,
            history: None,
            recovered_from: None,
            shown: PAGE,
            export_result: None,
            _export: cx.subscribe(&export_button, |this, _, Chosen(item), cx| {
                this.export(FORMATS[*item], cx);
            }),
            export_button,
            _loading: cx.spawn(async move |this, cx| {
                let result = loading.await;
                this.update(cx, |this, cx| {
                    this.history = Some(match result {
                        Ok((progress, exercises)) => {
                            this.name = Backend::core(cx).config().name;
                            this.recovered_from = progress.recovered_from;
                            Ok(Loaded::new(&progress.submissions, &exercises))
                        }
                        Err(e) => Err(e.to_string()),
                    });
                    cx.notify();
                })
                .ok();
            }),
        }
    }

    /// Asks where to save and writes the export there.
    fn export(&mut self, format: ExportFormat, cx: &mut Context<Self>) {
        self.export_result = None;
        self.export_button.update(cx, |button, cx| {
            button.set_state("Exportando…", true, cx);
        });
        cx.notify();
        // Without a starting folder macOS shows an empty "Where" and no Save.
        let documents = dirs::document_dir().unwrap_or_default();
        let name = format!("codearena-progress.{}", format.extension());
        let picked = cx.prompt_for_new_path(&documents, Some(&name));
        // Detached: leaving the screen must not lose an export under way.
        cx.spawn(async move |this, cx| {
            let result = match picked.await {
                Ok(Ok(Some(path))) => Some(write_export(format, path, cx).await),
                Ok(Err(e)) => Some(Err(e.to_string())),
                Ok(Ok(None)) | Err(_) => None,
            };
            this.update(cx, |this, cx| {
                this.export_result = result;
                this.export_button.update(cx, |button, cx| {
                    button.set_state("Exportar", false, cx);
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn header(&self, cx: &App) -> impl IntoElement {
        let t = tokens(cx);
        let stats = match &self.history {
            Some(Ok(loaded)) => Some(&loaded.stats),
            _ => None,
        };
        let last = stats.and_then(|s| Some((s.main_language?, s.last_date.as_ref()?)));
        let title = self.name.clone().unwrap_or("Mi progreso".into());
        let initial = self.name.as_ref().and_then(|name| name.chars().next());
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(72.))
                            .rounded_full()
                            .bg(t.brand_alt)
                            .text_color(t.on_brand_alt)
                            .text_size(px(28.))
                            .font_weight(FontWeight::BOLD)
                            .map(|avatar| match initial {
                                Some(initial) => avatar.child(initial.to_uppercase().to_string()),
                                None => avatar.child(
                                    svg()
                                        .path("icons/codearena/avatar.svg")
                                        .size(px(32.))
                                        .text_color(t.on_brand_alt),
                                ),
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .min_w_0()
                            .child(
                                heading("title", 1, title)
                                    .text_size(px(28.))
                                    .font_weight(FontWeight::BOLD),
                            )
                            .when_some(last, |this, (language, date)| {
                                this.child(
                                    text(format!(
                                        "Lenguaje principal: {} · Último envío: {}",
                                        language_label(language),
                                        format_day(date, self.now)
                                    ))
                                    .text_color(t.text_muted),
                                )
                            }),
                    ),
            )
            .child(self.export_button.clone())
    }

    fn results(&self, loaded: &Loaded, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let left = loaded.rows.len().saturating_sub(self.shown);
        div()
            .id("results")
            .role(Role::Region)
            .aria_label("Resultados de mis ejercicios")
            // After the export menu, which is painted last of all.
            .tab_index(1)
            .tab_group()
            .tab_stop(false)
            .child(
                heading("results-title", 2, "Resultados de mis ejercicios")
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb_3(),
            )
            .child(
                div()
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(12.))
                    .bg(t.surface)
                    .overflow_hidden()
                    .child(
                        div().id("results-table").overflow_x_scrollbar().child(
                            Table::new()
                                .accessibility_label("Resultados de mis ejercicios")
                                .min_w(px(720.))
                                .bg(transparent_black())
                                .text_size(px(14.))
                                .child(
                                    TableHeader::new()
                                        .bg(transparent_black())
                                        .child(columns(cx)),
                                )
                                .child(
                                    TableBody::new().children(
                                        loaded
                                            .rows
                                            .iter()
                                            .take(self.shown)
                                            .enumerate()
                                            .map(|(i, row)| self.row(i, row, loaded, cx)),
                                    ),
                                ),
                        ),
                    ),
            )
            .when(left > 0, |this| {
                this.child(
                    div().flex().justify_center().mt_3().child(
                        plain_button("more", t.surface_raised, cx)
                            .accessibility_label(format!("Ver más ({left} restantes)"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shown += PAGE;
                                cx.notify();
                            }))
                            .h(px(40.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .child(format!("Ver más ({left} restantes)")),
                            ),
                    ),
                )
            })
    }

    fn row(&self, i: usize, row: &Submission, loaded: &Loaded, cx: &App) -> TableRow {
        let t = tokens(cx);
        let title = if loaded.openable.contains(&row.exercise) {
            let (id, on_open) = (row.exercise.clone(), self.on_open.clone());
            Button::new(("open", i))
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(t.link)
                        .hover_foreground(t.link_hover),
                )
                .px_0()
                .accessibility_label(row.title.clone())
                .on_click(move |_, window, cx| on_open(id.clone(), window, cx))
                .h_auto()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    div()
                        .text_size(px(14.))
                        .whitespace_normal()
                        .child(row.title.clone()),
                )
                .into_any_element()
        } else {
            text(row.title.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element()
        };
        let solved = is_solved(row);
        let (pill_bg, pill_text) = if solved {
            (t.ok_bg, t.ok_text)
        } else {
            (t.warn_bg, t.warn_text)
        };
        let soft = |value: String| text(value).text_color(t.text_muted);
        let cell = |column: usize| {
            TableCell::new()
                .w(relative(COLUMNS[column].1))
                .min_h(px(52.))
                .px(px(20.))
                .py_0()
        };
        TableRow::new()
            .id(("row", i))
            .when(i > 0, |this| this.border_t_1().border_color(t.divider))
            .child(cell(0).child(title))
            .child(cell(1).child(soft(format_date(&row.date, self.now))))
            .child(cell(2).child(soft(language_label(row.language).into())))
            .child(cell(3).child(mono(format!("{}/{}", row.passed, row.total), cx)))
            .child(cell(4).text_right().child(mono(row.score.to_string(), cx)))
            .child(
                cell(5).child(
                    text(if solved { "Resuelto" } else { "Parcial" })
                        .px(px(10.))
                        .py(px(3.))
                        .rounded_full()
                        .bg(pill_bg)
                        .text_color(pill_text)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD),
                ),
            )
    }
}

async fn write_export(
    format: ExportFormat,
    path: PathBuf,
    cx: &mut AsyncApp,
) -> Result<String, String> {
    let saved = format!("Guardado en {}", path.display());
    cx.update(|cx| {
        Backend::call(cx, move |core| async move {
            core.export_progress(format, path).await
        })
    })
    .await
    .map(|()| saved)
    .map_err(|e| e.to_string())
}

/// Text that screen readers can read, with the line height of the web version.
/// Its identity is the line that calls it, so repeated parts need an id.
#[track_caller]
fn text(value: impl Into<SharedString>) -> Label {
    Label::new(value)
        .text_size(px(14.))
        .line_height(relative(1.21))
}

#[track_caller]
fn mono(value: String, cx: &App) -> Label {
    text(value)
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(tokens(cx).text_soft)
}

fn heading(
    id: &'static str,
    level: usize,
    title: impl Into<SharedString>,
) -> impl IntoElement + Styled {
    let title = title.into();
    div()
        .id(id)
        .test_support()
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(title.clone())
        .line_height(relative(1.21))
        .child(title)
}

/// A message in place of the statistics. Errors interrupt a screen reader.
fn notice(id: &'static str, message: impl Into<SharedString>, error: bool, cx: &App) -> LiveRegion {
    let t = tokens(cx);
    LiveRegion::new(id, message)
        .when(error, LiveRegion::assertive)
        .p(px(20.))
        .border_1()
        .rounded(px(12.))
        .line_height(relative(1.21))
        .map(|notice| {
            if error {
                notice
                    .bg(t.err_bg)
                    .text_color(t.err_text)
                    .border_color(transparent_black())
            } else {
                notice
                    .bg(t.surface)
                    .text_color(t.text_muted)
                    .border_color(t.border)
            }
        })
}

fn panel(cx: &App) -> Div {
    let t = tokens(cx);
    div()
        .p(px(20.))
        .min_w_0()
        .border_1()
        .border_color(t.border)
        .rounded(px(12.))
        .bg(t.surface)
}

fn card(label: &'static str, value: String, unit: Option<String>, cx: &App) -> impl IntoElement {
    let muted = tokens(cx).text_muted;
    panel(cx)
        .id(label)
        .child(
            text(label)
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted),
        )
        .child(
            div()
                .flex()
                .items_end()
                .mt_2()
                .child(
                    text(value)
                        .text_size(px(34.))
                        .line_height(relative(1.1))
                        .font_weight(FontWeight::BOLD),
                )
                .children(unit.map(|unit| {
                    text(unit)
                        // Down to the baseline of the value.
                        .mb(px(2.))
                        .text_size(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                })),
        )
}

fn cards(stats: &Overview, columns: u16, cx: &App) -> impl IntoElement {
    let total = Some(format!("/ {}", stats.total));
    let percent = stats.cases_passed_percent.to_string();
    div()
        .grid()
        .grid_cols(columns)
        .gap_4()
        .child(card(
            "Ejercicios resueltos",
            stats.solved.to_string(),
            total,
            cx,
        ))
        .child(card(
            "Puntuación media",
            stats.average_score.to_string(),
            None,
            cx,
        ))
        .child(card(
            "Envíos realizados",
            stats.submissions.to_string(),
            None,
            cx,
        ))
        .child(card("Casos superados", percent, Some("%".into()), cx))
}

/// The bar of a row, described in words for screen readers.
fn bar(row: &BarRow, height: f32, colour: Hsla, cx: &App) -> impl IntoElement {
    div()
        .id("bar")
        .role(Role::Image)
        .aria_label(format!(
            "{}: {} de {} resueltos",
            row.label, row.solved, row.total
        ))
        .h(px(height))
        .rounded_full()
        .bg(tokens(cx).surface_raised)
        .child(
            div()
                .h_full()
                .w(relative(row.solved as f32 / row.total.max(1) as f32))
                .rounded_full()
                .bg(colour),
        )
}

fn bar_panel(id: &'static str, title: &'static str, cx: &App) -> Stateful<Div> {
    panel(cx)
        .id(id)
        .role(Role::Region)
        .aria_label(title)
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            heading("heading", 2, title)
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .mb(px(2.)),
        )
}

fn panels(loaded: &Loaded, columns: u16, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let count = |row: &BarRow| mono(format!("{}/{}", row.solved, row.total), cx);
    let difficulty = loaded.difficulty.iter().zip([t.ok, t.warn, t.err]);
    div()
        .grid()
        .grid_cols(columns)
        .gap_4()
        .child(bar_panel("by-difficulty", "Por complejidad", cx).children(
            difficulty.enumerate().map(|(i, (row, colour))| {
                div()
                    .id(i)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .mb_2()
                            .child(text(row.label.clone()))
                            .child(count(row)),
                    )
                    .child(bar(row, 10., colour, cx))
            }),
        ))
        .child(
            bar_panel("by-topic", "Por tema", cx)
                .when(loaded.topics.is_empty(), |this| {
                    this.child(text("No hay temas.").text_color(t.text_muted))
                })
                .children(loaded.topics.iter().enumerate().map(|(i, row)| {
                    div()
                        .id(i)
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(text(row.label.clone()).flex_none().w(px(170.)).truncate())
                        .child(div().flex_1().child(bar(row, 8., t.accent, cx)))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .justify_end()
                                .w(px(44.))
                                .child(count(row)),
                        )
                })),
        )
}

fn columns(cx: &App) -> TableRow {
    let t = tokens(cx);
    TableRow::new().children(COLUMNS.iter().enumerate().map(|(i, (name, width))| {
        TableHead::new()
            .w(relative(*width))
            .px(px(20.))
            .py(px(14.))
            .when(i == 4, TableHead::text_right)
            .child(
                text(name.to_uppercase())
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_muted),
            )
    }))
}

/// How many columns of at least `min` pixels fit, with gaps of 16.
fn fitting(width: Pixels, min: f32, most: u16) -> u16 {
    (((width.as_f32() + 16.) / (min + 16.)) as u16).clamp(1, most)
}

impl Render for ProgressScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let width = window.viewport_size().width - sidebar::WIDTH - px(96.);
        div()
            .id("progress")
            .size_full()
            .overflow_y_scrollbar()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .px(px(48.))
                    .py(px(40.))
                    .text_size(px(14.))
                    .child(self.header(cx))
                    .children(self.export_result.as_ref().map(|result| {
                        let (message, colour) = match result {
                            Ok(message) => (message, t.ok_text),
                            Err(message) => (message, t.err_text),
                        };
                        LiveRegion::new("export-result", message.clone())
                            .when(result.is_err(), LiveRegion::assertive)
                            .mt(px(-12.))
                            .text_color(colour)
                            .line_height(relative(1.21))
                    }))
                    .children(self.recovered_from.as_ref().map(|path| {
                        let message = format!(
                            "Tu historial anterior estaba dañado y no se pudo leer. \
                             Se guardó una copia en {path}."
                        );
                        notice("recovered", message, true, cx)
                    }))
                    .map(|this| match &self.history {
                        None => this.child(notice("notice", "Cargando progreso…", false, cx)),
                        Some(Err(e)) => {
                            let message = format!("No se pudo cargar tu progreso: {e}");
                            this.child(notice("notice", message, true, cx))
                        }
                        Some(Ok(loaded)) if loaded.rows.is_empty() => this.child(notice(
                            "notice",
                            "Todavía no has enviado ninguna solución.",
                            false,
                            cx,
                        )),
                        Some(Ok(loaded)) => this
                            .child(cards(&loaded.stats, fitting(width, 200., 4), cx))
                            .child(panels(loaded, fitting(width, 320., 2), cx))
                            .child(self.results(loaded, cx)),
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    use codearena_core::exercises::templates::Language;
    use codearena_core::progress::store::{ProgressStore, Submission};
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{px, size, AppContext as _, Role, TestAppContext, VisualTestContext, Window};

    use super::ProgressScreen;
    use crate::backend::Backend;
    use crate::testing::{open_app, TestApp};

    fn submission(exercise: &str, title: &str, date: &str, passed: usize) -> Submission {
        Submission {
            exercise: exercise.into(),
            title: title.into(),
            date: date.into(),
            language: Language::Java,
            passed,
            total: 4,
            score: passed as u32 * 25,
            duration_ms: 80,
        }
    }

    fn two_submissions() -> Vec<Submission> {
        vec![
            submission(
                "reverse-string",
                "Invertir cadena",
                "2020-11-20T12:00:00Z",
                1,
            ),
            submission("two-sum", "Suma de dos", "2020-11-21T12:00:00Z", 4),
        ]
    }

    /// Whether a screen reader finds this text on the screen.
    fn shows(window: &Window, text: &str) -> bool {
        // As JSON writes the paths of Windows.
        let text = text.replace('\\', "\\\\");
        window
            .debug_a11y_tree_json()
            .is_some_and(|tree| tree.contains(&text))
    }

    /// The app of a student called Ana, with these submissions.
    fn app_with(submissions: Vec<Submission>, cx: &mut TestAppContext) -> TestApp {
        let app = open_app(cx);
        write_history(app.home(), submissions);
        app
    }

    fn write_history(folder: &Path, submissions: Vec<Submission>) {
        let store = ProgressStore::new(&folder.join("data"));
        for submission in submissions {
            store.record(submission).unwrap();
        }
    }

    fn open_progress(app: &TestApp, cx: &mut TestAppContext) {
        let naming = app.update(cx, |_, cx| {
            Backend::call(cx, |core| async move { core.set_name("Ana".into()).await })
        });
        cx.foreground_executor().block_test(naming).unwrap();
        let handle = app.update(cx, |window, _| window.window_handle());
        VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
        app.update(cx, |window, cx| window.click("nav-progress", cx));
        app.wait_for(cx, |window, _| !shows(window, "Cargando progreso…"));
    }

    fn open_menu(app: &TestApp, cx: &mut TestAppContext) {
        open_progress(app, cx);
        app.update(cx, |window, cx| window.click("export", cx));
        app.update(cx, |window, _| {
            assert!(window.try_find("menu").is_some());
            assert_eq!(window.find("export").expanded(), Some(true));
        });
    }

    fn rows(window: &Window) -> usize {
        window.find_all_by_role(Role::Row).len() - 1
    }

    #[gpui_kit::test]
    fn shows_the_statistics_and_the_history(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_progress(&app, cx);
        app.update(cx, |window, _| {
            assert_eq!(window.find("nav-progress").selected(), Some(true));
            assert_eq!(window.find("title").label(), Some("Ana"));
            assert_eq!(window.find("title").role(), Some(Role::Heading));
            for text in [
                "Lenguaje principal: Java · Último envío: 21 nov 2020",
                "Envíos realizados",
                "Fácil: 1 de 4 resueltos",
                "Arreglos: 1 de 2 resueltos",
                "Suma de dos",
                "Invertir cadena",
                "Resuelto",
                "Parcial",
                "1/4",
            ] {
                assert!(shows(window, text), "{text}");
            }
            assert_eq!(rows(window), 2);
        });
    }

    #[gpui_kit::test]
    fn says_so_when_there_are_no_submissions(cx: &mut TestAppContext) {
        let app = app_with(Vec::new(), cx);
        open_progress(&app, cx);
        app.update(cx, |window, _| {
            assert!(shows(window, "Todavía no has enviado ninguna solución."));
        });
    }

    #[gpui_kit::test]
    fn exports_the_progress_as_json(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.click("JSON", cx));
        app.update(cx, |window, _| {
            assert_eq!(window.find("export").label(), Some("Exportando…"));
            assert_eq!(window.find("export").disabled(), Some(true));
        });

        let file = app.home().join("progreso.json");
        cx.simulate_new_path_selection(|folder| {
            assert_eq!(folder, dirs::document_dir().unwrap_or_default());
            Some(file.clone())
        });
        let saved = format!("Guardado en {}", file.display());
        app.wait_for(cx, |window, _| shows(window, &saved));

        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with('{'), "{text}");
        assert_eq!(text.matches("\"exercise\":").count(), 2, "{text}");
        app.update(cx, |window, _| {
            assert_eq!(window.find("export").label(), Some("Exportar"));
        });
    }

    #[gpui_kit::test]
    fn exports_the_progress_as_yaml(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| {
            window.press("down", cx);
            window.press("enter", cx);
        });
        let file = app.home().join("progreso.yaml");
        cx.simulate_new_path_selection(|_| Some(file.clone()));
        app.wait_for(cx, |window, _| shows(window, "Guardado en "));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("version: 1"), "{text}");
    }

    #[gpui_kit::test]
    fn a_failed_export_says_why(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.click("JSON", cx));
        let missing = app.home().join("missing/progreso.json");
        cx.simulate_new_path_selection(|_| Some(missing));
        app.wait_for(cx, |window, _| {
            shows(
                window,
                "No se pudo guardar la exportación: la carpeta no existe.",
            )
        });
    }

    #[gpui_kit::test]
    fn a_cancelled_export_says_nothing(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.click("JSON", cx));
        cx.simulate_new_path_selection(|_| None);
        app.wait_for(cx, |window, _| {
            window.find("export").label() == Some("Exportar")
        });
        app.update(cx, |window, _| assert!(!shows(window, "Guardado en")));
    }

    #[gpui_kit::test]
    fn the_export_menu_closes_with_escape(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.press("escape", cx));
        app.update(cx, |window, _| assert!(window.try_find("menu").is_none()));
    }

    #[gpui_kit::test]
    fn the_export_menu_works_with_the_keyboard(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| {
            assert_eq!(window.find("JSON").focused(), Some(true));
            window.press("down", cx);
            assert_eq!(window.find("YAML").focused(), Some(true));
            window.press("down", cx);
            assert_eq!(window.find("JSON").focused(), Some(true));
            window.press("up", cx);
            assert_eq!(window.find("YAML").focused(), Some(true));
            window.press("escape", cx);
        });
        app.update(cx, |window, _| {
            assert!(window.try_find("menu").is_none());
            assert_eq!(window.find("export").focused(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn tab_out_of_the_export_menu_closes_it(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| {
            // Inactive windows do not report focus changes.
            window.activate_window();
            window.press("tab", cx);
        });
        app.update(cx, |window, cx| {
            assert_eq!(window.find("YAML").focused(), Some(true));
            window.press("tab", cx);
        });
        app.wait_for(cx, |window, _| window.try_find("menu").is_none());
        app.update(cx, |window, _| {
            assert_eq!(window.find(("open", 0usize)).focused(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn a_click_outside_closes_the_export_menu(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.click("title", cx));
        app.update(cx, |window, _| assert!(window.try_find("menu").is_none()));
    }

    #[gpui_kit::test]
    fn a_second_click_on_the_button_closes_the_export_menu(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        open_menu(&app, cx);
        app.update(cx, |window, cx| window.click("export", cx));
        app.update(cx, |window, _| assert!(window.try_find("menu").is_none()));
    }

    #[gpui_kit::test]
    fn shows_the_history_in_pages(cx: &mut TestAppContext) {
        let one = submission("two-sum", "Suma de dos", "2026-11-21T10:00:00Z", 4);
        let app = app_with(vec![one; 60], cx);
        open_progress(&app, cx);
        app.update(cx, |window, cx| {
            assert_eq!(rows(window), 50);
            assert_eq!(window.find("more").label(), Some("Ver más (10 restantes)"));
            // It is below the fold: reach it as the keyboard does.
            window.press("shift-tab", cx);
        });
        app.update(cx, |window, cx| {
            for _ in 0..60 {
                if window.find("more").focused() == Some(true) {
                    break;
                }
                window.press("shift-tab", cx);
            }
            assert_eq!(window.find("more").focused(), Some(true));
            window.press("enter", cx);
        });
        app.update(cx, |window, _| {
            assert_eq!(rows(window), 60);
            assert!(window.try_find("more").is_none());
        });
    }

    #[gpui_kit::test]
    fn a_damaged_history_says_where_the_copy_is(cx: &mut TestAppContext) {
        let app = app_with(Vec::new(), cx);
        std::fs::create_dir_all(app.home().join("data")).unwrap();
        std::fs::write(app.home().join("data/progress.json"), "{").unwrap();
        open_progress(&app, cx);
        app.update(cx, |window, _| {
            assert!(shows(window, "Tu historial anterior estaba dañado"));
            assert!(shows(window, "progress.json.invalid."));
        });
    }

    #[gpui_kit::test]
    fn says_why_the_progress_cannot_load(cx: &mut TestAppContext) {
        let app = app_with(two_submissions(), cx);
        std::fs::remove_dir_all(app.home().join("Documents/CodeArena")).unwrap();
        open_progress(&app, cx);
        app.update(cx, |window, _| {
            assert!(shows(window, "No se pudo cargar tu progreso: la carpeta"));
        });
    }

    #[gpui_kit::test]
    fn opens_the_exercises_that_still_exist(cx: &mut TestAppContext) {
        let mut submissions = two_submissions();
        submissions.push(submission("gone", "Borrado", "2020-11-22T12:00:00Z", 4));
        let app = app_with(submissions, cx);
        let opened = Rc::new(RefCell::new(Vec::new()));
        let on_open = opened.clone();
        let window = cx.open_window(size(px(1280.), px(1000.)), |window, cx| {
            let screen = cx.new(|cx| {
                ProgressScreen::new(move |id, _, _| on_open.borrow_mut().push(id), window, cx)
            });
            gpui_kit::base::Root::new(screen, window, cx)
        });
        app.wait_for(cx, |_, cx| {
            cx.update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.try_find(("open", 1usize)).is_some()
            })
            .unwrap()
        });
        cx.update_window(window.into(), |_, window, cx| {
            assert_eq!(rows(window), 3);
            assert!(window.try_find(("open", 0usize)).is_none(), "deleted");
            window.click(("open", 1usize), cx);
        })
        .unwrap();
        assert_eq!(*opened.borrow(), ["two-sum"]);
    }

    #[gpui_kit::test]
    fn coming_back_reads_the_history_again(cx: &mut TestAppContext) {
        let app = app_with(Vec::new(), cx);
        open_progress(&app, cx);
        app.update(cx, |window, cx| window.click("nav-list", cx));
        write_history(app.home(), two_submissions());
        open_progress(&app, cx);
        app.update(cx, |window, _| assert_eq!(rows(window), 2));
    }
}
