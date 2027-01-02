//! "Ejercicios": every exercise, with filters, sorting and best scores.

use std::collections::HashSet;
use std::path::PathBuf;

use codearena_core::error::AppResult;
use codearena_core::exercises::loading::ExerciseSummary;
use codearena_core::exercises::model::Difficulty;
use codearena_core::progress::api::ProgressView;
use gpui_kit::base::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::IndexPath;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::button::button;
use crate::components::difficulty_badge::{difficulty_badge, label as difficulty_label};
use crate::components::start_dialog::StartDialog;
use crate::logic::exercise_list::{
    best_scores, filter_exercises, solved_summary, sort_exercises, status, topics, Column,
    Direction, Filters, Scores, Status,
};
use crate::theme::{tokens, Tokens, CODE_FONT};

/// What the list asks the window to do.
#[derive(Clone, PartialEq, Debug)]
pub enum ListEvent {
    /// `minutes`: the time limit chosen in the start dialog, `None` for none.
    Open {
        id: String,
        minutes: Option<u32>,
    },
    /// "Nuevo ejercicio con IA".
    Generate,
    ConfigureEnvironment,
    DismissBanner,
}

/// An option of a filter; the one without value is "all".
#[derive(Clone)]
struct Choice<T> {
    title: SharedString,
    value: Option<T>,
}

impl<T: Clone + PartialEq> SearchableListItem for Choice<T> {
    type Value = Option<T>;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

type Choices<T> = SelectState<Vec<Choice<T>>>;

fn choices<T>(
    all: &'static str,
    options: impl Iterator<Item = (SharedString, T)>,
) -> Vec<Choice<T>> {
    let all = Choice {
        title: all.into(),
        value: None,
    };
    let options = options.map(|(title, value)| Choice {
        title,
        value: Some(value),
    });
    std::iter::once(all).chain(options).collect()
}

pub struct ExerciseList {
    /// `None` while loading.
    exercises: Option<Vec<ExerciseSummary>>,
    folder: PathBuf,
    error: Option<String>,
    scores: Scores,
    progress_error: Option<String>,
    search: Entity<InputState>,
    topic: Entity<Choices<String>>,
    difficulty: Entity<Choices<Difficulty>>,
    column: Column,
    direction: Direction,
    /// Exercises with their errors shown.
    expanded: HashSet<String>,
    /// Missing-environment notice, if any.
    banner: Option<SharedString>,
    window: AnyWindowHandle,
    loading: Option<[Task<()>; 2]>,
    _filters: [Subscription; 3],
}

impl EventEmitter<ListEvent> for ExerciseList {}

impl ExerciseList {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar ejercicio"));
        let first = Some(IndexPath::default());
        let topic =
            cx.new(|cx| SelectState::new(choices("Todos", std::iter::empty()), first, window, cx));
        let levels = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
        let levels = choices(
            "Todas",
            levels.map(|d| (difficulty_label(d).into(), d)).into_iter(),
        );
        let difficulty = cx.new(|cx| SelectState::new(levels, first, window, cx));
        let filters = [
            cx.subscribe(&search, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
            cx.subscribe(&topic, |_, _, _: &SelectEvent<_>, cx| cx.notify()),
            cx.subscribe(&difficulty, |_, _, _: &SelectEvent<_>, cx| cx.notify()),
        ];
        let mut list = Self {
            exercises: None,
            folder: PathBuf::new(),
            error: None,
            scores: Scores::new(),
            progress_error: None,
            search,
            topic,
            difficulty,
            column: Column::Difficulty,
            direction: Direction::Asc,
            expanded: HashSet::new(),
            banner: None,
            window: window.window_handle(),
            loading: None,
            _filters: filters,
        };
        list.load(cx);
        list
    }

    /// Reads the exercises and the scores.
    fn load(&mut self, cx: &mut Context<Self>) {
        let exercises = Backend::call(cx, |core| async move {
            Ok((core.exercises().await?, core.config().exercises_folder))
        });
        let progress = Backend::call(cx, |core| async move { core.progress().await });
        let window = self.window;
        self.loading = Some([
            cx.spawn(async move |list, cx| {
                let result = exercises.await;
                _ = window.update(cx, |_, window, cx| {
                    list.update(cx, |list, cx| list.exercises_loaded(result, window, cx))
                });
            }),
            cx.spawn(async move |list, cx| {
                let result = progress.await;
                _ = list.update(cx, |list, cx| list.progress_loaded(result, cx));
            }),
        ]);
        cx.notify();
    }

    fn exercises_loaded(
        &mut self,
        result: AppResult<(Vec<ExerciseSummary>, PathBuf)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((exercises, folder)) => {
                let options = topics(&exercises)
                    .into_iter()
                    .map(|t| (t.clone().into(), t));
                let options = choices("Todos", options);
                self.topic.update(cx, |topic, cx| {
                    topic.set_items(options, window, cx);
                    topic.set_selected_index(Some(IndexPath::default()), window, cx);
                });
                self.exercises = Some(exercises);
                self.folder = folder;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn progress_loaded(&mut self, result: AppResult<ProgressView>, cx: &mut Context<Self>) {
        match result {
            Ok(progress) => self.scores = best_scores(&progress.submissions),
            Err(e) => self.progress_error = Some(e.to_string()),
        }
        cx.notify();
    }

    pub fn set_banner(&mut self, banner: Option<String>, cx: &mut Context<Self>) {
        self.banner = banner.map(Into::into);
        cx.notify();
    }

    fn filters(&self, cx: &App) -> Filters {
        Filters {
            text: self.search.read(cx).value().to_string(),
            topic: self.topic.read(cx).selected_value().cloned().flatten(),
            difficulty: self.difficulty.read(cx).selected_value().copied().flatten(),
        }
    }

    fn choose_column(&mut self, column: Column, cx: &mut Context<Self>) {
        self.direction = if column == self.column && self.direction == Direction::Asc {
            Direction::Desc
        } else {
            Direction::Asc
        };
        self.column = column;
        cx.notify();
    }

    fn choose(&mut self, exercise: ExerciseSummary, window: &mut Window, cx: &mut Context<Self>) {
        let id = exercise.id.clone();
        let Some(max_minutes) = exercise.max_minutes else {
            return cx.emit(ListEvent::Open { id, minutes: None });
        };
        let list = cx.weak_entity();
        let on_start = move |minutes, _: &mut Window, cx: &mut App| {
            let id = id.clone();
            _ = list.update(cx, |_, cx| cx.emit(ListEvent::Open { id, minutes }));
        };
        StartDialog::open(exercise, max_minutes, on_start, window, cx);
    }

    fn header(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("title")
                            .test_support()
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label("Ejercicios")
                            .line_height(px(36.))
                            .text_size(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .child("Ejercicios"),
                    )
                    .child(
                        Label::new(
                            "Elige un problema, escribe tu solución y pásala por los casos de prueba.",
                        )
                        .text_size(px(15.))
                        .text_color(t.text_muted),
                    ),
            )
            .child(
                button("generate", "Nuevo ejercicio con IA", cx)
                    .min_h(px(44.))
                    .px(px(18.))
                    .bg(t.primary)
                    .text_color(t.on_primary)
                    .font_weight(FontWeight::BOLD)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::Generate)))
                    .child("Nuevo ejercicio con IA"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Input::new(&self.search)
                            .id("search")
                            .role(Role::SearchInput)
                            .aria_label("Buscar ejercicio")
                            .flex_none()
                            .w(px(246.))
                            .min_h(px(44.))
                            .px(px(14.))
                            .border_color(t.border)
                            .bg(t.surface)
                            .text_size(px(14.))
                            .prefix(
                                svg()
                                    .path("icons/search.svg")
                                    .size(px(16.))
                                    .text_color(t.text_muted),
                            ),
                    )
                    .child(filter("Tema", "topic", px(160.), &self.topic, window, cx))
                    .child(filter("Complejidad", "difficulty", px(90.), &self.difficulty, window, cx)),
            )
    }

    fn banner(&self, text: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .id("banner")
            .test_support()
            .role(Role::Group)
            .aria_label(text.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .mb(px(16.))
            .pl(px(16.))
            .pr(px(12.))
            .py(px(12.))
            .rounded(px(12.))
            .bg(t.warn_bg)
            .text_color(t.warn_text)
            .child(LiveRegion::new("banner-text", text).flex_1().min_w_0())
            .child(
                button("configure", "Configurar entorno", cx)
                    .min_h(px(36.))
                    .px(px(12.))
                    .bg(t.warn)
                    .text_color(t.on_accent)
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::ConfigureEnvironment)))
                    .child("Configurar entorno"),
            )
            .child(
                button("dismiss", "Cerrar aviso", cx)
                    .size(px(32.))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::DismissBanner)))
                    .child(
                        svg()
                            .path("icons/close.svg")
                            .size(px(16.))
                            .text_color(t.warn_text),
                    ),
            )
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        if let Some(error) = &self.error {
            let text = format!("No se pudieron cargar los ejercicios: {error}");
            return alert("list-error", text, t).into_any_element();
        }
        let Some(exercises) = &self.exercises else {
            return notice(t)
                .child(Label::new("Cargando ejercicios…").text_color(t.text_muted))
                .into_any_element();
        };
        if exercises.is_empty() {
            return notice(t)
                .child(no_exercises(&self.folder))
                .into_any_element();
        }
        let visible = sort_exercises(
            filter_exercises(exercises, &self.filters(cx)),
            self.column,
            self.direction,
            &self.scores,
        );
        let (solved, total) = solved_summary(&self.scores, exercises);
        let count = format!(
            "Mostrando {} de {} ejercicios",
            visible.len(),
            exercises.len()
        );
        div()
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .child(Label::new(count).text_color(t.text_muted))
                    .child(
                        Label::new(format!("{solved} de {total} resueltos"))
                            .text_color(t.text_muted),
                    ),
            )
            .children(self.progress_error.as_ref().map(|error| {
                let text = format!("No se pudo cargar tu progreso: {error}");
                alert("progress-error", text, t)
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(12.))
                    .bg(t.surface)
                    .overflow_hidden()
                    .child(
                        div()
                            .overflow_x_scrollbar()
                            .child(self.table(&visible, cx))
                            .when(visible.is_empty(), |table| {
                                table.child(
                                    div().flex().justify_center().p(px(32.)).child(
                                        Label::new("No hay ejercicios con estos filtros.")
                                            .text_color(t.text_muted),
                                    ),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn table(&self, visible: &[&ExerciseSummary], cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        Table::new("exercises")
            .accessibility_label("Ejercicios")
            .row_count(visible.len() + 1)
            .column_count(6)
            .w_full()
            .min_w(px(960.))
            .child(
                TableHeader::new("head").child(
                    TableRow::new("head-row", 1)
                        .flex()
                        .border_b_1()
                        .border_color(t.border)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            TableHead::new("column-status", 1)
                                .aria_label("Estado")
                                .map(|cell| sized(cell, 0))
                                .items_center()
                                .text_color(t.text_muted)
                                .child("ESTADO"),
                        )
                        .children(
                            [
                                (Column::Title, "Ejercicio"),
                                (Column::Topic, "Tema"),
                                (Column::Difficulty, "Complejidad"),
                                (Column::Time, "Tiempo máx."),
                                (Column::Score, "Mejor puntuación"),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(ix, (column, label))| {
                                self.column_header(ix + 1, column, label, cx)
                            })
                            .collect::<Vec<_>>(),
                        ),
                ),
            )
            .child(
                TableBody::new("body").children(
                    visible
                        .iter()
                        .enumerate()
                        .map(|(ix, exercise)| {
                            let last = ix + 1 == visible.len();
                            self.row(ix, last, exercise, cx)
                        })
                        .collect::<Vec<_>>(),
                ),
            )
    }

    fn column_header(
        &self,
        ix: usize,
        column: Column,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = tokens(cx);
        let active = self.column == column;
        // GPUI has no property for the order of a column.
        let (icon, order) = match (active, self.direction) {
            (false, _) => ("icons/chevrons-up-down.svg", "Sin ordenar"),
            (true, Direction::Asc) => ("icons/chevron-up.svg", "Orden ascendente"),
            (true, Direction::Desc) => ("icons/chevron-down.svg", "Orden descendente"),
        };
        TableHead::new(("column", ix), ix + 1)
            .aria_label(label)
            .aria_description(order)
            .map(|cell| sized(cell, ix))
            .px(px(12.))
            .py(px(6.))
            .child(
                button("sort", label, cx)
                    .aria_description(order)
                    .gap(px(6.))
                    .min_h(px(40.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .map(|button| {
                        if active {
                            button.bg(t.selected).text_color(t.text)
                        } else {
                            button.text_color(t.text_muted)
                        }
                    })
                    .on_click(cx.listener(move |list, _, _, cx| list.choose_column(column, cx)))
                    .child(label.to_uppercase())
                    .child(svg().path(icon).size(px(14.)).text_color(if active {
                        t.accent
                    } else {
                        t.text_faint
                    })),
            )
    }

    fn row(
        &self,
        ix: usize,
        last: bool,
        exercise: &ExerciseSummary,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let (icon, colour, state) = match status(&self.scores, &exercise.id) {
            Status::Solved => ("icons/check.svg", t.ok, "Resuelto"),
            Status::Attempted => ("icons/codearena/half-circle.svg", t.warn, "Intentado"),
            Status::New => ("icons/codearena/circle.svg", t.text_faint, "Sin intentar"),
        };
        let mono = |text: String| {
            Label::new(text)
                .font_family(CODE_FONT)
                .text_color(t.text_soft)
        };
        let minutes = exercise.max_minutes.map(|m| format!("{m} min"));
        let score = self.scores.get(&exercise.id).map(u32::to_string);
        let cell = |ix: usize| sized(TableCell::new(("cell", ix), ix + 1), ix).items_center();
        let expanded = self.expanded.contains(&exercise.id);
        TableRow::new(row_id(&exercise.id), ix + 2)
            .when(!last, |row| row.border_b_1().border_color(t.divider))
            .child(
                div()
                    .flex()
                    .min_h(px(56.))
                    .child(
                        cell(0).child(
                            div()
                                .id("status")
                                .test_support()
                                .role(Role::Image)
                                .aria_label(state)
                                .child(svg().path(icon).size(px(20.)).text_color(colour)),
                        ),
                    )
                    .child(
                        cell(1)
                            .flex_wrap()
                            .gap(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .children(self.title_cell(exercise, expanded, cx)),
                    )
                    .child(
                        cell(2).child(Label::new(exercise.topic.clone()).text_color(t.text_muted)),
                    )
                    .child(cell(3).children(exercise.difficulty.map(|d| difficulty_badge(d, cx))))
                    .child(cell(4).child(mono(minutes.unwrap_or("—".into()))))
                    .child(cell(5).child(mono(score.unwrap_or("—".into())))),
            )
            .when(expanded, |row| {
                row.child(
                    div()
                        .id("errors")
                        .test_support()
                        .flex()
                        .flex_col()
                        .pl(px(100.))
                        .pr(px(20.))
                        .pb(px(16.))
                        .children(exercise.errors.iter().enumerate().map(|(ix, message)| {
                            div()
                                .flex()
                                .gap(px(10.))
                                .font_family(CODE_FONT)
                                .text_size(px(13.))
                                .text_color(t.err_text)
                                .child("•")
                                .child(
                                    Label::new(message.clone())
                                        .id(("error", ix))
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(t.err_text),
                                )
                        })),
                )
            })
            .into_any_element()
    }

    /// The title, which opens the exercise unless it has errors.
    fn title_cell(
        &self,
        exercise: &ExerciseSummary,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = tokens(cx);
        let title = exercise.title.clone();
        if exercise.errors.is_empty() {
            let exercise = exercise.clone();
            return vec![button("open", title.clone(), cx)
                .flex_shrink(1.)
                .min_w_0()
                // Room for the focus ring, without moving the text.
                .mx(px(-6.))
                .px(px(6.))
                .py(px(4.))
                .line_height(px(17.))
                .text_color(t.link)
                .hover(|style| style.text_color(t.link_hover).underline())
                .on_click(cx.listener(move |list, _, window, cx| {
                    list.choose(exercise.clone(), window, cx);
                }))
                .child(title)
                .into_any_element()];
        }
        let id = exercise.id.clone();
        let details = if expanded {
            "Ocultar detalles"
        } else {
            "Ver detalles"
        };
        vec![
            Label::new(title).into_any_element(),
            Label::new("Con errores")
                .px(px(8.))
                .py(px(3.))
                .rounded_full()
                .line_height(px(15.))
                .bg(t.err_bg)
                .text_color(t.err_text)
                .text_size(px(12.))
                .into_any_element(),
            button("details", details, cx)
                .aria_expanded(expanded)
                .min_h(px(32.))
                .px(px(10.))
                .border_1()
                .border_color(t.border_strong)
                .rounded(px(6.))
                .text_color(t.text_soft)
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(move |list, _, _, cx| {
                    if !list.expanded.remove(&id) {
                        list.expanded.insert(id.clone());
                    }
                    cx.notify();
                }))
                .child(details)
                .into_any_element(),
        ]
    }
}

fn row_id(exercise: &str) -> ElementId {
    SharedString::from(format!("exercise-{exercise}")).into()
}

/// Gives a cell the width of its column; the title takes what is left.
fn sized<E: Styled>(cell: E, column: usize) -> E {
    let cell = cell.flex().px(px(20.));
    match column {
        0 => cell.flex_none().w(px(80.)),
        // Without a width of its own, a long title would widen the table.
        1 => cell.flex_1().w(px(0.)).min_w_0(),
        4 => cell.flex_none().w(px(150.)),
        5 => cell.flex_none().w(px(200.)).justify_end(),
        _ => cell.flex_none().w(px(160.)),
    }
}

/// A filter with its name inside the frame.
fn filter<T: Clone + PartialEq + 'static>(
    label: &'static str,
    id: &'static str,
    width: Pixels,
    state: &Entity<Choices<T>>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let t = tokens(cx);
    let focused = state.focus_handle(cx).contains_focused(window, cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(44.))
        .pl(px(14.))
        .pr(px(6.))
        .border_1()
        .border_color(if focused { t.accent } else { t.border })
        .rounded(px(8.))
        .bg(t.surface)
        .text_color(t.text_muted)
        .child(label)
        .child(
            div().w(width).child(
                Select::new(state)
                    .id(id)
                    .accessibility_label(label)
                    .appearance(false)
                    .menu_width(px(220.))
                    .text_size(px(14.))
                    .text_color(t.text)
                    .font_weight(FontWeight::SEMIBOLD),
            ),
        )
}

fn notice(t: Tokens) -> Div {
    div()
        .flex_none()
        .p(px(20.))
        .border_1()
        .border_color(t.border)
        .rounded(px(12.))
        .bg(t.surface)
        .text_color(t.text_muted)
}

/// An error, read aloud when it appears.
fn alert(id: &'static str, text: String, t: Tokens) -> impl IntoElement {
    notice(t)
        .id(id)
        .test_support()
        .role(Role::Alert)
        .aria_label(text.clone())
        .border_color(transparent_black())
        .bg(t.err_bg)
        .text_color(t.err_text)
        .child(LiveRegion::new("text", text).assertive())
}

/// One sentence for screen readers, with the folder in the code font.
fn no_exercises(folder: &std::path::Path) -> impl IntoElement {
    let before = "No hay ejercicios en ";
    let folder = folder.display().to_string();
    let text = format!("{before}{folder}.");
    div()
        .id("no-exercises")
        .test_support()
        .role(Role::Label)
        .aria_value(text.clone())
        .child(StyledText::new(text).with_font_family_overrides([(
            before.len()..before.len() + folder.len(),
            CODE_FONT.into(),
        )]))
}

impl Render for ExerciseList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(28.))
            .px(px(48.))
            .py(px(40.))
            .overflow_y_scrollbar()
            .child(self.header(window, cx))
            .children(self.banner.clone().map(|text| self.banner(text, cx)))
            .child(self.content(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{App, Role, TestAppContext, Window};

    use super::row_id;
    use crate::shortcuts::SETTINGS;
    use crate::testing::{open_app_with, TestApp};

    const EXERCISES: &str = "Documents/CodeArena";

    fn add_exercise(home: &Path, id: &str, yaml: &str) {
        let folder = home.join(EXERCISES).join(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("exercise.yaml"), yaml).unwrap();
    }

    fn yaml(title: &str, topic: &str, difficulty: &str, minutes: u32) -> String {
        format!(
            r#"version: 1
title: {title}
topic: {topic}
difficulty: {difficulty}
max_minutes: {minutes}
statement: Texto.
function:
  name: solve
  parameters:
    - {{ name: s, type: string }}
  returns: string
cases:
  - {{ input: ["a"], expected: "a", visible: true }}
"#
        )
    }

    /// The data of `e2e/fixtures/scenario.ts`.
    fn scenario(home: &Path) {
        for (id, title, topic, difficulty, minutes) in [
            ("two-sum", "Suma de dos", "Arreglos", "easy", 10),
            ("reverse", "Invertir cadena", "Cadenas", "medium", 30),
            ("paths", "Caminos en grafo", "Grafos", "hard", 45),
        ] {
            add_exercise(home, id, &yaml(title, topic, difficulty, minutes));
        }
        let broken = yaml("x", "x", "easy", 10).replace("title: x\n", "");
        add_exercise(home, "broken", &broken);
        fs::create_dir_all(home.join("data")).unwrap();
        fs::write(
            home.join("data/progress.json"),
            r#"{"version": 1, "submissions": [
                {"exercise": "reverse", "title": "Invertir cadena", "date": "2026-11-20T10:00:00Z",
                 "language": "java", "passed": 1, "total": 3, "score": 33, "duration_ms": 120},
                {"exercise": "two-sum", "title": "Suma de dos", "date": "2026-11-21T10:00:00Z",
                 "language": "java", "passed": 4, "total": 4, "score": 100, "duration_ms": 80}
            ]}"#,
        )
        .unwrap();
    }

    /// Whether the screen shows `text` (a label or the name of a control).
    fn shows(window: &Window, text: &str) -> bool {
        window
            .elements()
            .iter()
            .any(|e| e.visible() && (e.value() == Some(text) || e.label() == Some(text)))
    }

    fn open_list(cx: &mut TestAppContext) -> TestApp {
        let app = open_app_with(cx, scenario);
        app.wait_for(cx, |window, _| {
            shows(window, "Mostrando 4 de 4 ejercicios") && shows(window, "1 de 3 resueltos")
        });
        app
    }

    fn click_in(window: &mut Window, exercise: &str, id: &'static str, cx: &mut App) {
        window.within(row_id(exercise)).click(id, cx);
    }

    fn open_dialog(app: &TestApp, exercise: &str, cx: &mut TestAppContext) {
        app.update(cx, |window, cx| click_in(window, exercise, "open", cx));
        app.update(cx, |window, cx| assert!(window.has_active_dialog(cx)));
    }

    /// The value of every row's cell in column `ix`, from top to bottom.
    fn column(window: &mut Window, ix: usize) -> Vec<String> {
        window
            .within("body")
            .find_all_by_role(Role::Row)
            .iter()
            .map(|row| {
                let mut row = window.within(row.path().last().unwrap().clone());
                let cell = row.within(("cell", ix));
                let left = |e: &ElementSnapshot| f32::from(e.bounds().origin.x);
                let first = cell
                    .elements()
                    .into_iter()
                    .min_by(|a, b| left(a).total_cmp(&left(b)))
                    .unwrap();
                first.value().or(first.label()).unwrap().to_string()
            })
            .collect()
    }

    fn click_header(window: &mut Window, ix: usize, cx: &mut App) {
        window.within(("column", ix)).click("sort", cx);
    }

    fn order(window: &Window, ix: usize) -> Option<String> {
        let header = window.find(("column", ix));
        header.description().map(str::to_string)
    }

    fn pick(app: &TestApp, filter: &'static str, option: &str, cx: &mut TestAppContext) {
        app.update(cx, |window, cx| window.click(filter, cx));
        app.update(cx, |window, cx| {
            let option = window
                .find_all_by_role(Role::ListItem)
                .into_iter()
                .find(|e| e.label() == Some(option))
                .unwrap_or_else(|| panic!("no option {option}: {:#?}", window.elements()));
            let (scope, id) = option.path().split_at(option.path().len() - 1);
            window
                .within(scope.last().unwrap().clone())
                .click(id[0].clone(), cx);
        });
        app.update(cx, |_, _| {});
    }

    #[gpui_kit::test]
    fn shows_the_exercises_their_status_and_the_summary(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, _| {
            let title = window.find("title");
            assert_eq!(title.role(), Some(Role::Heading));
            assert_eq!(title.label(), Some("Ejercicios"));
            for (id, title, state, score) in [
                ("two-sum", "Suma de dos", "Resuelto", "100"),
                ("reverse", "Invertir cadena", "Intentado", "33"),
                ("paths", "Caminos en grafo", "Sin intentar", "—"),
            ] {
                let row = window.within(row_id(id));
                assert_eq!(row.find("open").role(), Some(Role::Button));
                assert_eq!(row.find("open").label(), Some(title));
                assert_eq!(row.find("status").role(), Some(Role::Image));
                assert_eq!(row.find("status").label(), Some(state));
                assert!(row.elements().iter().any(|e| e.value() == Some(score)));
            }
        });
    }

    #[gpui_kit::test]
    fn filters_by_text_topic_and_difficulty(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, cx| {
            assert_eq!(window.find("search").label(), Some("Buscar ejercicio"));
            window.click("search", cx);
            window.input("cadena", cx);
        });
        app.update(cx, |window, cx| {
            assert!(shows(window, "Mostrando 1 de 4 ejercicios"));
            assert_eq!(column(window, 1), ["Invertir cadena"]);
            for _ in 0.."cadena".len() {
                window.press("backspace", cx);
            }
        });
        pick(&app, "topic", "Grafos", cx);
        app.update(cx, |window, _| {
            assert!(shows(window, "Mostrando 1 de 4 ejercicios"));
            assert_eq!(column(window, 1), ["Caminos en grafo"]);
        });
        pick(&app, "difficulty", "Fácil", cx);
        app.update(cx, |window, _| {
            assert!(shows(window, "No hay ejercicios con estos filtros."));
        });
        pick(&app, "topic", "Todos", cx);
        app.update(cx, |window, _| {
            assert_eq!(column(window, 1), ["Suma de dos"]);
        });
    }

    #[gpui_kit::test]
    fn sorts_by_column_and_keeps_exercises_with_errors_last(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, cx| {
            assert_eq!(order(window, 1).as_deref(), Some("Sin ordenar"));
            click_header(window, 1, cx);
            assert_eq!(order(window, 1).as_deref(), Some("Orden ascendente"));
            assert_eq!(
                column(window, 1),
                [
                    "Caminos en grafo",
                    "Invertir cadena",
                    "Suma de dos",
                    "broken"
                ]
            );
            click_header(window, 1, cx);
            assert_eq!(order(window, 1).as_deref(), Some("Orden descendente"));
            assert_eq!(
                column(window, 1),
                [
                    "Suma de dos",
                    "Invertir cadena",
                    "Caminos en grafo",
                    "broken"
                ]
            );
        });
    }

    #[gpui_kit::test]
    fn shows_the_maximum_time_and_sorts_by_it(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, cx| {
            click_header(window, 4, cx);
            assert_eq!(order(window, 4).as_deref(), Some("Orden ascendente"));
            assert_eq!(column(window, 4), ["10 min", "30 min", "45 min", "—"]);
            click_header(window, 4, cx);
            assert_eq!(order(window, 4).as_deref(), Some("Orden descendente"));
            assert_eq!(column(window, 4), ["45 min", "30 min", "10 min", "—"]);
        });
    }

    #[gpui_kit::test]
    fn opening_an_exercise_shows_the_start_dialog_in_untimed_mode(cx: &mut TestAppContext) {
        let app = open_list(cx);
        open_dialog(&app, "reverse", cx);
        app.update(cx, |window, cx| {
            assert_eq!(window.find("start-dialog").label(), Some("Invertir cadena"));
            let free = window.find("mode-free");
            assert!(free.label().unwrap().starts_with("Sin límite de tiempo"));
            assert_eq!(free.checked(), Some(true));
            assert_eq!(free.focused(), Some(true));
            assert!(window.try_find("minutes").is_none());
            // Enter on a radio does nothing, as today.
            window.press("enter", cx);
            assert!(window.has_active_dialog(cx));
            assert_eq!(window.find("start-confirm").label(), Some("Comenzar"));
            window.click("start-confirm", cx);
        });
        app.update(cx, |window, cx| {
            assert!(!window.has_active_dialog(cx));
            assert!(window.try_find("sidebar").is_none());
            assert!(window.try_find("nav-list").is_none());
        });
        app.wait_for(cx, |window, _| window.try_find("run").is_some());
        app.update(cx, |window, cx| {
            assert_eq!(window.find("title").label(), Some("Invertir cadena"));
            window.press(SETTINGS, cx);
            assert!(!window.has_active_dialog(cx), "not from an exercise");
            window.click("back", cx);
        });
        app.wait_for(cx, |window, _| shows(window, "1 de 3 resueltos"));
    }

    #[gpui_kit::test]
    fn timed_mode_offers_minutes_up_to_the_maximum(cx: &mut TestAppContext) {
        let app = open_list(cx);
        open_dialog(&app, "reverse", cx);
        app.update(cx, |window, cx| {
            window.press("down", cx);
            assert_eq!(window.find("mode-timed").checked(), Some(true));
            let minutes = window.within("minutes").find_all_by_role(Role::Button);
            let labels: Vec<_> = minutes.iter().map(|e| e.label().unwrap()).collect();
            assert_eq!(labels, ["10 min", "15 min", "20 min", "30 min (máx.)"]);
            assert_eq!(window.find(("minutes", 30u32)).checked(), Some(true));
            window.click(("minutes", 20u32), cx);
            assert_eq!(window.find(("minutes", 20u32)).checked(), Some(true));
            assert_eq!(window.find(("minutes", 30u32)).checked(), Some(false));
            assert_eq!(
                window.find("start-confirm").label(),
                Some("Comenzar · 20 min")
            );
            window.click("start-confirm", cx);
        });
        app.wait_for(cx, |window, _| {
            let timer = window.try_find("timer");
            timer.is_some_and(|timer| timer.label() == Some("Tiempo restante: 20:00"))
        });
    }

    #[gpui_kit::test]
    fn shift_tab_stays_in_the_dialog_after_clicking_its_background(cx: &mut TestAppContext) {
        let app = open_list(cx);
        open_dialog(&app, "reverse", cx);
        app.update(cx, |window, cx| {
            window.click("start-question", cx);
            // A click on text leaves the focus where it was, unlike in a browser.
            assert_eq!(window.find("mode-free").focused(), Some(true));
            window.press("shift-tab", cx);
            assert_eq!(window.find("start-close").focused(), Some(true));
            window.press("shift-tab", cx);
            assert_eq!(window.find("start-confirm").focused(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn cancel_or_escape_closes_the_dialog_and_returns_the_focus(cx: &mut TestAppContext) {
        let app = open_list(cx);
        for escape in [false, true] {
            open_dialog(&app, "reverse", cx);
            app.update(cx, |window, cx| {
                if escape {
                    window.press("escape", cx);
                } else {
                    window.click("start-cancel", cx);
                }
            });
            app.update(cx, |window, cx| {
                assert!(!window.has_active_dialog(cx));
                let title = window.within(row_id("reverse")).find("open");
                assert_eq!(title.focused(), Some(true));
                assert_eq!(window.find("title").label(), Some("Ejercicios"));
            });
        }
    }

    #[gpui_kit::test]
    fn an_exercise_with_errors_does_not_open_and_shows_its_details(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, cx| {
            assert!(shows(window, "Con errores"));
            assert!(window.within(row_id("broken")).try_find("open").is_none());
            let errors = |window: &mut Window| window.within(row_id("broken")).try_find("errors");
            assert!(errors(window).is_none());
            let details = window.within(row_id("broken")).find("details");
            assert_eq!(details.label(), Some("Ver detalles"));
            assert_eq!(details.expanded(), Some(false));
            click_in(window, "broken", "details", cx);
            assert!(errors(window).is_some());
            assert!(window
                .elements()
                .iter()
                .any(|e| e.value().is_some_and(|v| v.starts_with("exercise.yaml: "))));
            let details = window.within(row_id("broken")).find("details");
            assert_eq!(details.label(), Some("Ocultar detalles"));
            assert_eq!(details.expanded(), Some(true));
            click_in(window, "broken", "details", cx);
            assert!(errors(window).is_none());
        });
    }

    fn wait_for_banner(app: &TestApp, cx: &mut TestAppContext) {
        app.wait_for(cx, |window, _| window.try_find("banner").is_some());
    }

    #[gpui_kit::test]
    fn warns_when_the_environment_is_missing_and_the_warning_can_be_closed(
        cx: &mut TestAppContext,
    ) {
        let app = open_list(cx);
        wait_for_banner(&app, cx);
        app.update(cx, |window, cx| {
            let text = window.find("banner").label().unwrap().to_string();
            assert!(text.contains("Falta un JDK: no podrás ejecutar soluciones en Java."));
            assert_eq!(window.find("dismiss").label(), Some("Cerrar aviso"));
            window.click("dismiss", cx);
        });
        app.update(cx, |window, cx| {
            assert!(window.try_find("banner").is_none());
            // Still closed in the next list.
            window.click("nav-progress", cx);
            window.click("nav-list", cx);
        });
        app.update(cx, |window, _| {
            assert!(window.try_find("banner").is_none());
        });
    }

    #[gpui_kit::test]
    fn the_environment_warning_opens_the_environment_settings(cx: &mut TestAppContext) {
        let app = open_list(cx);
        wait_for_banner(&app, cx);
        app.update(cx, |window, cx| window.click("configure", cx));
        app.update(cx, |window, _| {
            assert_eq!(window.find("settings-environment").selected(), Some(true));
        });
    }

    #[cfg(unix)]
    #[gpui_kit::test]
    fn closing_the_settings_checks_the_environment_again(cx: &mut TestAppContext) {
        use std::os::unix::fs::PermissionsExt as _;
        let app = open_list(cx);
        wait_for_banner(&app, cx);
        fs::create_dir_all(app.home().join("jdk/bin")).unwrap();
        for (file, version) in [
            ("jdk/bin/java", ""),
            ("jdk/bin/javac", "javac 21.0.2"),
            ("node", "v24.1.0"),
        ] {
            let file = app.home().join(file);
            fs::write(&file, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        app.update(cx, |window, cx| window.click("configure", cx));
        app.update(cx, |window, cx| window.press("escape", cx));
        app.wait_for(cx, |window, _| window.try_find("banner").is_none());
    }

    #[gpui_kit::test]
    fn shows_the_error_when_the_exercises_cannot_be_loaded(cx: &mut TestAppContext) {
        let app = open_app_with(cx, |home| {
            fs::create_dir_all(home.join("Documents")).unwrap();
            fs::write(home.join(EXERCISES), "a file, not a folder").unwrap();
        });
        app.wait_for(cx, |window, _| window.try_find("list-error").is_some());
        let folder = app.home().join(EXERCISES);
        app.update(cx, |window, _| {
            let error = window.find("list-error");
            assert_eq!(error.role(), Some(Role::Alert));
            assert_eq!(
                error.label().unwrap(),
                format!(
                    "No se pudieron cargar los ejercicios: la carpeta de ejercicios «{}» no es un directorio",
                    folder.display()
                )
            );
        });
    }

    #[gpui_kit::test]
    fn says_so_when_the_folder_has_no_exercises(cx: &mut TestAppContext) {
        let app = open_app_with(cx, |home| {
            fs::create_dir_all(home.join(EXERCISES)).unwrap();
        });
        let text = format!(
            "No hay ejercicios en {}.",
            app.home().join(EXERCISES).display()
        );
        app.wait_for(cx, |window, _| shows(window, &text));
    }

    #[cfg(unix)]
    #[gpui_kit::test]
    fn the_progress_error_keeps_the_list(cx: &mut TestAppContext) {
        use std::os::unix::fs::PermissionsExt as _;
        let app = open_app_with(cx, |home| {
            scenario(home);
            let history = home.join("data/progress.json");
            fs::set_permissions(history, fs::Permissions::from_mode(0o000)).unwrap();
        });
        app.wait_for(cx, |window, _| window.try_find("progress-error").is_some());
        app.wait_for(cx, |window, _| shows(window, "Suma de dos"));
    }

    #[gpui_kit::test]
    fn generating_opens_its_view_without_the_sidebar(cx: &mut TestAppContext) {
        let app = open_list(cx);
        app.update(cx, |window, cx| {
            window.click("generate", cx);
        });
        app.update(cx, |window, cx| {
            assert!(shows(window, "Nuevo ejercicio con IA"));
            assert!(window.try_find("nav-list").is_none());
            window.press(SETTINGS, cx);
            assert!(window.has_active_dialog(cx));
        });
    }

    #[gpui_kit::test]
    fn changing_the_folder_reloads_the_list(cx: &mut TestAppContext) {
        let app = open_list(cx);
        let other = app.home().join("other");
        fs::create_dir(&other).unwrap();
        app.update(cx, |window, cx| window.click("nav-settings", cx));
        app.update(cx, |window, cx| window.click("settings-folder", cx));
        cx.simulate_path_prompt_response(move |_| Some(vec![other]));
        app.wait_for(cx, |window, _| window.try_find("no-exercises").is_some());
    }
}
