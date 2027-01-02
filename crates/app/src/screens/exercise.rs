//! One exercise: its statement, the editor, and the results, history and
//! terminal under it.

#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codearena_core::error::AppResult;
use codearena_core::execution::report::{RunMode, RunReport};
use codearena_core::exercises::detail::ExerciseDetail;
use codearena_core::exercises::templates::Language;
use codearena_core::progress::attempts::{Attempt, Timed};
use gpui_kit::base::text::{TextView, TextViewStyle};
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::announced::announced;
use crate::components::attempt_history::{other_language, AttemptHistory, HistoryEvent};
use crate::components::button::button;
use crate::components::cases_dialog::CasesDialog;
use crate::components::code_editor::{CodeEditor, Edited};
use crate::components::difficulty_badge::difficulty_badge;
use crate::components::provider_notice::OpenAiSettings;
use crate::components::splitter::{Edge, Splitter};
use crate::components::terminal::{Target, TerminalView};
use crate::components::test_results::{test_results, LastRun};
use crate::logic::autosave::{Autosave, SaveStatus};
use crate::logic::history::{attempt_action, attempt_state, format_attempt_date};
use crate::logic::panel_size::{Split, PANEL, STATEMENT};
use crate::logic::progress_stats::{self, language_label};
use crate::logic::timed::{format_clock, remaining_seconds, URGENT_SECONDS};
use crate::shortcuts::{RUN_LABEL, SUBMIT_LABEL};
use crate::theme::tokens;

const GENERATE_CASES: &str = "Generar casos con IA";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Cases,
    History,
    Terminal,
}

const TABS: [Tab; 3] = [Tab::Cases, Tab::History, Tab::Terminal];

#[derive(Clone)]
struct LanguageChoice(Language);

impl SearchableListItem for LanguageChoice {
    type Value = Language;

    fn title(&self) -> SharedString {
        language_label(self.0).into()
    }

    fn value(&self) -> &Language {
        &self.0
    }
}

type OnBack = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ExerciseScreen {
    id: String,
    /// Time limit chosen in the start dialog.
    minutes: Option<u32>,
    on_back: OnBack,
    open_settings: OpenAiSettings,
    load_error: Option<SharedString>,
    open: Option<Open>,
}

/// What exists once the exercise is loaded. The editor appears only with its
/// solution in it, so nothing typed can be overwritten by the load.
struct Open {
    detail: ExerciseDetail,
    language: Language,
    languages: Entity<SelectState<Vec<LanguageChoice>>>,
    editor: Entity<CodeEditor>,
    /// One per language: pending code always goes to the file it was typed for.
    autosave: Entity<Autosave>,
    /// Problems that must not hide the editor (switching language, leaving).
    notice: Option<SharedString>,
    /// Switching language or leaving.
    busy: bool,
    running: bool,
    /// The run in progress, cancelled if the student leaves.
    run_id: Option<u32>,
    last_run: LastRun,
    tab: Tab,
    tab_focus: [FocusHandle; 3],
    history: Entity<AttemptHistory>,
    /// A past run shown read-only over the editor, which stays underneath.
    viewing: Option<Attempt>,
    back_to_code: FocusHandle,
    /// Created when its tab is first opened; then the shell survives tab changes.
    terminal: Option<Entity<TerminalView>>,
    panel_height: f32,
    statement_width: f32,
    /// Space shared with the editor, measured from the layout.
    body: Size<Pixels>,
    countdown: Option<Countdown>,
    _saves: Subscription,
    _events: [Subscription; 3],
}

/// Timed mode: the clock starts when the exercise is shown.
struct Countdown {
    minutes: u32,
    started_at: u64,
    now: u64,
    submitted: bool,
    _tick: Task<()>,
}

impl Countdown {
    fn remaining(&self) -> u64 {
        remaining_seconds(self.started_at, self.minutes, self.now)
    }

    fn limit(&self) -> u64 {
        u64::from(self.minutes) * 60
    }
}

/// Milliseconds on a clock that also advances while the computer sleeps.
#[cfg(not(test))]
fn now_ms(_: &App) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap_or_default().as_millis() as u64
}

/// The clock that tests move.
#[cfg(test)]
fn now_ms(cx: &App) -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static FIRST: OnceLock<Instant> = OnceLock::new();
    let now = cx.background_executor().now();
    let first = *FIRST.get_or_init(|| now);
    // Each test has its own clock, which can be behind the first one.
    let (ahead, behind) = (now - first, first - now);
    1_000_000_000 + ahead.as_millis() as u64 - behind.as_millis() as u64
}

fn next_run_id() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

fn file_name(language: Language) -> &'static str {
    match language {
        Language::Java => "Solution.java",
        Language::Typescript => "solution.ts",
    }
}

impl ExerciseScreen {
    pub fn new(
        id: String,
        minutes: Option<u32>,
        on_back: impl Fn(&mut Window, &mut App) + 'static,
        open_settings: OpenAiSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let wanted = id.clone();
        let loading = Backend::call(cx, |core| async move {
            let detail = core.exercise(wanted.clone()).await?;
            let language = core.config().language;
            let code = core.read_solution(wanted, language).await?;
            Ok((detail, language, code))
        });
        cx.spawn_in(window, async move |this, cx| {
            let loaded = loading.await;
            this.update_in(cx, |this, window, cx| {
                match loaded {
                    Ok((detail, language, code)) => {
                        this.open = Some(Open::new(this, detail, language, &code, window, cx));
                        this.load_attempts(cx);
                    }
                    Err(e) => this.load_error = Some(e.to_string().into()),
                }
                cx.notify();
            })
        })
        .detach();
        cx.on_release(|this, cx| this.abandon(cx)).detach();
        Self {
            id,
            minutes,
            on_back: Rc::new(on_back),
            open_settings,
            load_error: None,
            open: None,
        }
    }

    /// The screen went away: nothing of it may go on, except saving the code.
    fn abandon(&mut self, cx: &mut App) {
        let Some(open) = &self.open else { return };
        if let (true, Some(run)) = (open.running, open.run_id) {
            Backend::core(cx).cancel_run(run);
        }
        if let Some((id, language, code)) = self.unsaved(cx) {
            Backend::call(cx, move |core| async move {
                core.write_solution(id, language, code).await
            })
            .detach();
        }
    }

    /// The code that has not reached its file, and which file.
    pub fn unsaved(&self, cx: &App) -> Option<(String, Language, String)> {
        let open = self.open.as_ref()?;
        let code = open.autosave.read(cx).unsaved()?.to_string();
        Some((self.id.clone(), open.language, code))
    }

    /// Saves pending code. False when it could not be: the error stays on
    /// screen and the student must not lose the editor.
    pub fn settle(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        let Some(open) = &self.open else {
            return Task::ready(true);
        };
        open.autosave.update(cx, |autosave, cx| autosave.flush(cx))
    }

    fn refuse_to_leave(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open {
            open.notice = Some(
                "Tus cambios todavía no se han guardado. Revisa el error e inténtalo de nuevo."
                    .into(),
            );
            cx.notify();
        }
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open {
            open.notice = None;
        }
        let saved = self.settle(cx);
        cx.spawn_in(window, async move |this, cx| {
            let saved = saved.await;
            this.update_in(cx, |this, window, cx| {
                if saved {
                    let on_back = this.on_back.clone();
                    window.defer(cx, move |window, cx| on_back(window, cx));
                } else {
                    this.refuse_to_leave(cx);
                }
            })
        })
        .detach();
    }

    fn load_attempts(&mut self, cx: &mut Context<Self>) {
        let id = self.id.clone();
        let loading = Backend::call(cx, |core| async move { core.attempts(id).await });
        cx.spawn(async move |this, cx| {
            let attempts = loading.await.map_err(|e| e.to_string().into());
            this.update(cx, |this, cx| {
                if let Some(open) = &this.open {
                    open.history
                        .update(cx, |history, cx| history.show(attempts, cx));
                }
            })
        })
        .detach();
    }

    fn generate_cases(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let added = move |cx: &mut App| _ = this.update(cx, |this, cx| this.cases_added(cx));
        let settings = self.open_settings.clone();
        CasesDialog::open(self.id.clone(), settings, added, window, cx);
    }

    fn cases_added(&mut self, cx: &mut Context<Self>) {
        // The last results do not include the new cases.
        if let Some(open) = &mut self.open {
            open.last_run = LastRun::None;
        }
        cx.notify();
        let id = self.id.clone();
        let loading = Backend::call(cx, |core| async move { core.exercise(id).await });
        cx.spawn(async move |this, cx| {
            // Only the number of cases depends on it.
            let Ok(detail) = loading.await else {
                return Ok(());
            };
            this.update(cx, |this, cx| {
                if let Some(open) = &mut this.open {
                    open.detail = detail;
                    cx.notify();
                }
            })
        })
        .detach();
    }

    fn change_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        if language == open.language || open.busy || open.running {
            return;
        }
        open.busy = true;
        open.notice = None;
        cx.notify();
        let saved = self.settle(cx);
        let id = self.id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let saved = saved.await;
            let loaded: Option<AppResult<String>> = if saved {
                let reading = this.update(cx, |_, cx| {
                    Backend::call(
                        cx,
                        |core| async move { core.read_solution(id, language).await },
                    )
                })?;
                Some(reading.await)
            } else {
                None
            };
            this.update_in(cx, |this, window, cx| {
                match loaded {
                    None => this.refuse_to_leave(cx),
                    Some(Ok(code)) => this.show_language(language, &code, window, cx),
                    Some(Err(e)) => {
                        if let Some(open) = &mut this.open {
                            let name = language_label(language);
                            let text = format!("No se pudo abrir la solución en {name}: {e}");
                            open.notice = Some(text.into());
                        }
                    }
                }
                if let Some(open) = &mut this.open {
                    open.busy = false;
                    // The list shows the language actually open, also after a failure.
                    let language = open.language;
                    open.languages.update(cx, |list, cx| {
                        list.set_selected_value(&language, window, cx);
                    });
                }
                this.submit_if_time_is_up(window, cx);
                cx.notify();
            })
        })
        .detach();
    }

    fn show_language(
        &mut self,
        language: Language,
        code: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (autosave, saves) = autosave(&self.id, language, cx);
        let Some(open) = &mut self.open else { return };
        open.language = language;
        open.autosave = autosave;
        open._saves = saves;
        // The last results belong to the other language's solution.
        open.last_run = LastRun::None;
        open.editor
            .update(cx, |editor, cx| editor.load(code, language, window, cx));
        open.history
            .update(cx, |history, cx| history.set_language(language, cx));
        // Not essential: a failure only loses the default of the next exercise.
        Backend::call(
            cx,
            move |core| async move { core.set_language(language).await },
        )
        .detach();
    }

    pub fn run(&mut self, mode: RunMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.time_up() {
            return;
        }
        self.start_run(mode, window, cx);
    }

    fn start_run(&mut self, mode: RunMode, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        if open.running || open.busy {
            return;
        }
        open.running = true;
        open.notice = None;
        cx.notify();
        let saved = self.settle(cx);
        cx.spawn_in(window, async move |this, cx| {
            // The run uses the file on disk; if saving fails, its error stays
            // visible over the editor and nothing is run.
            if saved.await {
                let running = this.update(cx, |this, cx| this.run_saved(mode, cx))?;
                let Some(running) = running else {
                    return Ok(());
                };
                let result = running.await;
                this.update(cx, |this, _| {
                    if let Some(open) = &mut this.open {
                        open.last_run = match result {
                            Ok(report) => LastRun::Done(Box::new(report)),
                            Err(e) => LastRun::Failed(e.to_string().into()),
                        };
                    }
                })?;
            }
            this.update_in(cx, |this, window, cx| {
                if let Some(open) = &mut this.open {
                    open.running = false;
                    open.run_id = None;
                }
                this.load_attempts(cx);
                this.submit_if_time_is_up(window, cx);
                cx.notify();
            })
        })
        .detach();
    }

    fn run_saved(
        &mut self,
        mode: RunMode,
        cx: &mut Context<Self>,
    ) -> Option<Task<AppResult<RunReport>>> {
        let id = self.id.clone();
        let run = next_run_id();
        let now = now_ms(cx);
        let open = self.open.as_mut()?;
        open.tab = Tab::Cases;
        open.run_id = Some(run);
        let language = open.language;
        let timed = open.countdown.as_ref().map(|clock| {
            let limit_sec = clock.limit();
            let left = remaining_seconds(clock.started_at, clock.minutes, now);
            Timed {
                used_sec: limit_sec - left,
                limit_sec,
            }
        });
        Some(Backend::call(cx, move |core| async move {
            core.run(run, id, language, mode, timed).await
        }))
    }

    fn time_up(&self) -> bool {
        let clock = self.open.as_ref().and_then(|open| open.countdown.as_ref());
        clock.is_some_and(|clock| clock.remaining() == 0)
    }

    /// At 00:00 the current code is submitted once, after any run in progress.
    fn submit_if_time_is_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.time_up() {
            return;
        }
        let Some(open) = &mut self.open else { return };
        if open.running || open.busy {
            return;
        }
        if let Some(clock) = open.countdown.as_mut().filter(|clock| !clock.submitted) {
            clock.submitted = true;
            self.start_run(RunMode::Submit, window, cx);
        }
    }

    fn select(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id.clone();
        let Some(open) = &mut self.open else { return };
        open.tab = tab;
        if tab == Tab::Terminal {
            match &open.terminal {
                // It takes the focus by itself when its shell starts.
                None => {
                    open.terminal = Some(cx.new(|cx| {
                        TerminalView::new(Target::Exercise(id), |_, _, _| {}, window, cx)
                    }));
                }
                Some(terminal) => terminal.update(cx, |terminal, cx| terminal.focus(window, cx)),
            }
        }
        cx.notify();
    }

    /// Left and Right move between the tabs, wrapping.
    fn on_tab_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let step = match event.keystroke.key.as_str() {
            "left" => TABS.len() - 1,
            "right" => 1,
            _ => return,
        };
        let Some(open) = &self.open else { return };
        let next = (open.tab as usize + step) % TABS.len();
        let focus = open.tab_focus[next].clone();
        self.select(TABS[next], window, cx);
        focus.focus(window, cx);
        cx.stop_propagation();
    }

    fn view(&mut self, attempt: Attempt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        open.viewing = Some(attempt);
        open.back_to_code.focus(window, cx);
        cx.notify();
    }

    fn close_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        open.viewing = None;
        open.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        cx.notify();
    }

    fn restore(&mut self, attempt: &Attempt, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            open.editor
                .update(cx, |editor, cx| editor.replace(&attempt.code, window, cx));
        }
        self.close_view(window, cx);
    }

    fn resize(&mut self, split: &'static Split, size: f32, done: bool, cx: &mut Context<Self>) {
        let file = Backend::ui_file(cx).to_path_buf();
        let Some(open) = &mut self.open else { return };
        let (current, space) = if std::ptr::eq(split, &PANEL) {
            (&mut open.panel_height, open.body.height)
        } else {
            (&mut open.statement_width, open.body.width)
        };
        *current = split.clamp(size, space.into());
        if done {
            split.save(&file, *current);
        }
        cx.notify();
    }
}

fn autosave(
    id: &str,
    language: Language,
    cx: &mut Context<ExerciseScreen>,
) -> (Entity<Autosave>, Subscription) {
    let id = id.to_string();
    let autosave = cx.new(|_| {
        Autosave::new(move |code, cx| {
            let id = id.clone();
            let saving = Backend::call(cx, move |core| async move {
                core.write_solution(id, language, code).await
            });
            cx.spawn(async move |_, _| saving.await.map_err(|e| e.to_string().into()))
        })
    });
    let changes = cx.observe(&autosave, |_, _, cx| cx.notify());
    (autosave, changes)
}

impl Open {
    fn new(
        screen: &ExerciseScreen,
        detail: ExerciseDetail,
        language: Language,
        code: &str,
        window: &mut Window,
        cx: &mut Context<ExerciseScreen>,
    ) -> Self {
        let languages = cx.new(|cx| {
            let choices = [Language::Java, Language::Typescript].map(LanguageChoice);
            let row = usize::from(language == Language::Typescript);
            SelectState::new(choices.to_vec(), Some(IndexPath::new(row)), window, cx)
        });
        let editor = cx.new(|cx| CodeEditor::new(code, language, window, cx));
        let history = cx.new(|_| AttemptHistory::new(language));
        let (autosave, _saves) = autosave(&screen.id, language, cx);
        let _events = [
            cx.subscribe_in(&languages, window, |this, _, event, window, cx| {
                if let SelectEvent::Confirm(Some(language)) = event {
                    this.change_language(*language, window, cx);
                }
            }),
            cx.subscribe(&editor, |this, _, Edited(code), cx| {
                if let Some(open) = &this.open {
                    let code = code.clone();
                    open.autosave
                        .update(cx, |autosave, cx| autosave.schedule(code, cx));
                }
            }),
            cx.subscribe_in(&history, window, |this, _, event, window, cx| match event {
                HistoryEvent::View(attempt) => this.view(attempt.clone(), window, cx),
                HistoryEvent::Restore(attempt) => this.restore(attempt, window, cx),
            }),
        ];
        let started_at = now_ms(cx);
        let countdown = screen.minutes.map(|minutes| Countdown {
            minutes,
            started_at,
            now: started_at,
            submitted: false,
            _tick: cx.spawn_in(window, async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let time_up = this.update_in(cx, |this, window, cx| {
                    let now = now_ms(cx);
                    let clock = this.open.as_mut().and_then(|open| open.countdown.as_mut());
                    if let Some(clock) = clock {
                        clock.now = now;
                    }
                    this.submit_if_time_is_up(window, cx);
                    cx.notify();
                    this.time_up()
                });
                if !matches!(time_up, Ok(false)) {
                    break;
                }
            }),
        });
        let file = Backend::ui_file(cx);
        Self {
            detail,
            language,
            languages,
            editor,
            autosave,
            notice: None,
            busy: false,
            running: false,
            run_id: None,
            last_run: LastRun::None,
            tab: Tab::Cases,
            panel_height: PANEL.load(file),
            statement_width: STATEMENT.load(file),
            tab_focus: std::array::from_fn(|_| cx.focus_handle()),
            history,
            viewing: None,
            back_to_code: cx.focus_handle().tab_stop(true),
            terminal: None,
            body: Size::default(),
            countdown,
            _saves,
            _events,
        }
    }

    /// The size a panel is shown with: the space may be smaller than it was.
    fn fitted(&self, split: &Split, size: f32, space: Pixels) -> f32 {
        if space > px(0.) {
            split.clamp(size, space.into())
        } else {
            size
        }
    }
}

// Drawing.
impl ExerciseScreen {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .id("banner")
            .role(Role::Banner)
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(16.))
            .min_h(px(60.))
            .px(px(20.))
            .py(px(8.))
            .border_b_1()
            .border_color(t.border)
            .bg(t.bg_sidebar)
            .child(
                div()
                    .id("logo")
                    .test_support()
                    .role(Role::Image)
                    .aria_label("CodeArena")
                    .child(img("logo.svg").size(px(32.))),
            )
            .child(
                button("back", "Ejercicios", cx)
                    .gap(px(6.))
                    .min_h(px(44.))
                    .px(px(10.))
                    .text_color(t.text_muted)
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx)))
                    .child(
                        svg()
                            .path("icons/codearena/back.svg")
                            .size(px(18.))
                            .text_color(t.text_muted),
                    )
                    .child("Ejercicios"),
            )
            .when_some(self.open.as_ref(), |header, open| {
                let blocked = open.running || open.busy;
                let time_up = self.time_up();
                let title = open.detail.title.clone();
                header
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .items_center()
                            .gap(px(12.))
                            .min_w(px(260.))
                            .child(
                                div()
                                    .id("title")
                                    .test_support()
                                    .role(Role::Heading)
                                    .aria_level(1)
                                    .aria_label(title.clone())
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            )
                            .child(difficulty_badge(open.detail.difficulty, cx))
                            .child(
                                Label::new(open.detail.topic.clone())
                                    .id("topic")
                                    .text_size(px(13.))
                                    .text_color(t.text_muted),
                            ),
                    )
                    .children(open.countdown.as_ref().map(|clock| timer(clock, cx)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .text_color(t.text_muted)
                            .child("Lenguaje")
                            .child(
                                div().w(px(130.)).child(
                                    Select::new(&open.languages)
                                        .id("language")
                                        .accessibility_label("Lenguaje")
                                        .disabled(blocked)
                                        .h(px(40.))
                                        .bg(t.surface)
                                        .text_size(px(14.)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                run_button("run", "Ejecutar", "play", false, cx)
                                    .disabled(blocked || time_up)
                                    .tooltip(tip(format!(
                                        "Ejecutar los casos visibles ({RUN_LABEL})"
                                    )))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run(RunMode::Run, window, cx);
                                    })),
                            )
                            .child(
                                run_button("submit", "Enviar", "submit", true, cx)
                                    .disabled(blocked || time_up)
                                    .tooltip(tip(format!(
                                        "Enviar con todos los casos ({SUBMIT_LABEL})"
                                    )))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run(RunMode::Submit, window, cx);
                                    })),
                            ),
                    )
            })
    }

    fn body(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let this = cx.entity().downgrade();
        let height = open.fitted(&PANEL, open.panel_height, open.body.height);
        let width = open.fitted(&STATEMENT, open.statement_width, open.body.width);
        let (on_width, on_height) = (this.clone(), this.clone());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .on_prepaint(move |bounds, _, cx| {
                _ = this.update(cx, |this, cx| {
                    if let Some(open) = this.open.as_mut().filter(|o| o.body != bounds.size) {
                        open.body = bounds.size;
                        cx.notify();
                    }
                });
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(statement(&open.detail, width, cx))
                    .child(Splitter::new(
                        "statement-width",
                        "Ancho del enunciado",
                        Edge::Right,
                        (width, STATEMENT.min, STATEMENT.max(open.body.width.into())),
                        move |size, done, _, cx| {
                            _ = on_width
                                .update(cx, |this, cx| this.resize(&STATEMENT, size, done, cx));
                        },
                    ))
                    .child(self.code(open, cx)),
            )
            .child(Splitter::new(
                "panel-height",
                "Altura del panel de resultados y terminal",
                Edge::Top,
                (height, PANEL.min, PANEL.max(open.body.height.into())),
                move |size, done, _, cx| {
                    _ = on_height.update(cx, |this, cx| this.resize(&PANEL, size, done, cx));
                },
            ))
            .child(
                div()
                    .id("panel")
                    .role(Role::Region)
                    .aria_label("Panel de resultados")
                    .flex()
                    .flex_none()
                    .flex_col()
                    .h(px(height))
                    .bg(t.bg_sidebar)
                    .child(self.tabs(open, cx))
                    .child(
                        div()
                            .id("pane")
                            .role(Role::TabPanel)
                            .aria_label(tab_label(open.tab))
                            .flex_1()
                            .min_h_0()
                            .map(|pane| match open.tab {
                                Tab::Cases => {
                                    let run = if open.running {
                                        &LastRun::Running
                                    } else {
                                        &open.last_run
                                    };
                                    pane.flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_none()
                                                .justify_end()
                                                .px(px(24.))
                                                .pt(px(8.))
                                                .child(
                                                    button("generate-cases", GENERATE_CASES, cx)
                                                        .min_h(px(32.))
                                                        .px(px(10.))
                                                        .border_1()
                                                        .border_color(t.border_strong)
                                                        .bg(t.surface)
                                                        .text_size(px(12.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .on_click(cx.listener(
                                                            |this, _, window, cx| {
                                                                this.generate_cases(window, cx);
                                                            },
                                                        ))
                                                        .child(GENERATE_CASES),
                                                ),
                                        )
                                        .child(div().flex_1().min_h_0().child(test_results(
                                            run,
                                            open.detail.num_cases,
                                            cx,
                                        )))
                                }
                                Tab::History => pane.child(open.history.clone()),
                                Tab::Terminal => pane.children(open.terminal.clone()),
                            }),
                    ),
            )
    }

    fn code(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .id("code")
            .test_support()
            .role(Role::Region)
            .aria_label("Editor de código")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .map(|code| match &open.viewing {
                Some(attempt) => code.children(self.past_code(open, attempt, cx)),
                None => code
                    .child(save_bar(open, cx))
                    .child(div().flex_1().min_h_0().child(open.editor.clone())),
            })
    }

    /// The code of a past run, read-only. The live editor is only hidden.
    fn past_code(&self, open: &Open, attempt: &Attempt, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let t = tokens(cx);
        let mono = cx.theme().mono_font_family.clone();
        let other = attempt.language != open.language;
        let restored = attempt.clone();
        let action = |id: &'static str, label: &'static str, cx: &App| {
            button(id, label, cx)
                .min_h(px(44.))
                .px(px(12.))
                .border_1()
                .border_color(t.on_brand.opacity(0.5))
                .rounded(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .styles(|styles| styles.disabled(|style| style.opacity(0.5).cursor_default()))
                .child(label)
        };
        let info = |id: &'static str, text: String| Label::new(text).id(id).text_color(t.on_brand);
        let date = format_attempt_date(&attempt.date, progress_stats::now());
        let (number, done) = (attempt.number, attempt_action(attempt));
        let result = attempt_state(attempt).label();
        let banner = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .min_h(px(40.))
            .pl(px(16.))
            .pr(px(8.))
            .py(px(4.))
            .border_b_1()
            .border_color(t.brand_border)
            .bg(t.brand)
            .text_color(t.on_brand)
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        info("view-file", file_name(attempt.language).into())
                            .font_family(mono.clone()),
                    )
                    .child(info(
                        "view-run",
                        format!("· Ejecución #{number} · {done} · {date}"),
                    ))
                    .child(
                        info(
                            "view-result",
                            format!("{}/{} casos · {result}", attempt.passed, attempt.total),
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(info("view-note", "Solo lectura".into()).opacity(0.75)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        action("view-restore", "Restaurar en el editor", cx)
                            .text_color(t.on_brand)
                            .disabled(other)
                            .when(other, |button| button.tooltip(tip(other_language(attempt))))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.restore(&restored, window, cx);
                            })),
                    )
                    .child(
                        action("view-close", "Volver a mi código", cx)
                            .track_focus(&open.back_to_code)
                            .border_color(t.primary)
                            .bg(t.primary)
                            .text_color(t.on_primary)
                            .font_weight(FontWeight::BOLD)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_view(window, cx);
                            })),
                    ),
            );
        let code = attempt.code.strip_suffix('\n').unwrap_or(&attempt.code);
        let lines = code.split('\n').enumerate().map(|(i, line)| {
            div()
                .flex()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_end()
                        .w(px(52.))
                        .pr(px(12.))
                        .text_color(t.text_faint)
                        .child((i + 1).to_string()),
                )
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_color(t.text)
                        .child(line.to_string()),
                )
        });
        let text = div()
            .id("past-code")
            .test_support()
            .role(Role::Region)
            .aria_label(format!("Código de la ejecución #{number}"))
            .aria_value(code.to_string())
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("past-code-scroll")
                    .size_full()
                    .overflow_scrollbar()
                    .child(
                        div()
                            .py(px(16.))
                            .font_family(mono)
                            .text_size(cx.theme().mono_font_size)
                            .line_height(px(24.))
                            .children(lines),
                    ),
            );
        [banner.into_any_element(), text.into_any_element()]
    }

    fn tabs(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let runs = open.history.read(cx).count();
        div()
            .id("tabs")
            .role(Role::TabList)
            .aria_label("Paneles")
            .flex()
            .flex_none()
            .gap(px(4.))
            .px(px(12.))
            .border_b_1()
            .border_color(t.border)
            .on_key_down(cx.listener(Self::on_tab_key))
            .children(TABS.into_iter().enumerate().map(|(i, tab)| {
                let selected = open.tab == tab;
                let colour = if selected { t.text } else { t.text_muted };
                let (id, icon) = match tab {
                    Tab::Cases => ("tab-cases", "icons/codearena/cases.svg"),
                    Tab::History => ("tab-history", "icons/codearena/history.svg"),
                    Tab::Terminal => ("tab-terminal", "icons/codearena/terminal.svg"),
                };
                // Only the selected tab is reached with Tab.
                let focus = open.tab_focus[i].clone().tab_stop(selected);
                button(id, tab_label(tab), cx)
                    .role(Role::Tab)
                    .aria_selected(selected)
                    .track_focus(&focus)
                    .min_h(px(44.))
                    .px(px(12.))
                    .rounded(px(0.))
                    .border_b_2()
                    .border_color(if selected {
                        t.primary
                    } else {
                        transparent_black()
                    })
                    .text_color(colour)
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(tab, window, cx);
                    }))
                    .child(svg().path(icon).size(px(16.)).text_color(colour))
                    .child(tab_label(tab))
                    .when(tab == Tab::History && runs > 0, |button| {
                        button.child(
                            div()
                                .id("run-count")
                                .test_support()
                                .role(Role::Label)
                                .aria_label(format!("{runs} ejecuciones"))
                                .flex()
                                .justify_center()
                                .min_w(px(20.))
                                .px(px(6.))
                                .rounded_full()
                                .bg(t.surface_raised)
                                .text_color(t.text_soft)
                                .text_size(px(11.))
                                .line_height(px(20.))
                                .child(runs.to_string()),
                        )
                    })
            }))
    }
}

impl Render for ExerciseScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let card = |background, text_colour, text: SharedString, role| {
            div()
                .id("exercise-message")
                .test_support()
                .role(role)
                .aria_label(text.clone())
                .m(px(24.))
                .p(px(20.))
                .border_1()
                .border_color(t.border)
                .rounded(px(12.))
                .bg(background)
                .text_color(text_colour)
                .child(text)
        };
        let banner = |id: &'static str, text: SharedString| {
            div()
                .flex_none()
                .px(px(20.))
                .py(px(10.))
                .border_b_1()
                .border_color(t.border)
                .bg(t.err_bg)
                .text_color(t.err_text)
                .child(announced(id, text, |region| {
                    region.assertive().text_color(t.err_text)
                }))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .map(|screen| match (&self.load_error, &self.open) {
                (Some(error), _) => {
                    let text = format!("No se pudo abrir el ejercicio: {error}");
                    screen.child(card(t.err_bg, t.err_text, text.into(), Role::Alert))
                }
                (None, None) => {
                    let text = "Cargando ejercicio…".into();
                    screen.child(card(t.surface, t.text_muted, text, Role::Status))
                }
                (None, Some(open)) => screen
                    .children(open.notice.clone().map(|text| banner("notice", text)))
                    .when(self.time_up(), |screen| {
                        let text = "Se acabó el tiempo: se envió tu última versión.";
                        screen.child(banner("time-up", text.into()))
                    })
                    .child(self.body(open, cx)),
            })
    }
}

fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Cases => "Casos de prueba",
        Tab::History => "Historial",
        Tab::Terminal => "Terminal",
    }
}

fn tip(text: String) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

fn run_button(
    id: &'static str,
    label: &'static str,
    icon: &str,
    primary: bool,
    cx: &App,
) -> gpui_kit::base::Button {
    let t = tokens(cx);
    let (background, border, text) = if primary {
        (t.primary, t.primary, t.on_primary)
    } else {
        (t.surface_raised, t.border_strong, t.text)
    };
    button(id, label, cx)
        .min_h(px(44.))
        .px(px(16.))
        .border_1()
        .border_color(border)
        .bg(background)
        .text_color(text)
        .font_weight(if primary {
            FontWeight::BOLD
        } else {
            FontWeight::SEMIBOLD
        })
        .styles(|styles| styles.disabled(|style| style.opacity(0.55).cursor_default()))
        .child(
            svg()
                .path(format!("icons/codearena/{icon}.svg"))
                .size(px(14.))
                .text_color(text),
        )
        .child(label)
}

fn timer(clock: &Countdown, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let (left, limit) = (clock.remaining(), clock.limit());
    let urgent = left <= URGENT_SECONDS;
    let (border, background, text, bar) = if urgent {
        (t.err, t.err_bg, t.err_text, t.err)
    } else {
        (
            t.primary.opacity(0.45),
            t.primary.opacity(0.1),
            t.warn_text,
            t.primary,
        )
    };
    let label = if left == 0 {
        "Tiempo agotado".to_string()
    } else {
        format!("Tiempo restante: {}", format_clock(left))
    };
    div()
        .id("timer")
        .test_support()
        .role(Role::Timer)
        .aria_label(label)
        .when(urgent, |timer| timer.aria_description("Queda poco tiempo"))
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(44.))
        .px(px(14.))
        .border_1()
        .border_color(border)
        .rounded(px(10.))
        .bg(background)
        .text_color(text)
        .child(
            svg()
                .path("icons/codearena/clock.svg")
                .size(px(18.))
                .text_color(text),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(18.))
                                .line_height(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format_clock(left)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .opacity(0.8)
                                .child(format!("de {}", format_clock(limit))),
                        ),
                )
                .child(
                    div()
                        .w(px(120.))
                        .h(px(4.))
                        .rounded_full()
                        .bg(text.opacity(0.2))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(bar)
                                .w(relative(left as f32 / limit.max(1) as f32)),
                        ),
                ),
        )
}

fn save_bar(open: &Open, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let status = open.autosave.read(cx).status();
    let pending = matches!(status, SaveStatus::Pending | SaveStatus::Saving);
    let (text, colour): (SharedString, _) = match status {
        SaveStatus::Error(error) => (format!("No se pudo guardar: {error}").into(), t.err_text),
        _ if pending => ("Cambios sin guardar".into(), t.text_muted),
        _ => ("Guardado".into(), t.text_muted),
    };
    let failed = matches!(status, SaveStatus::Error(_));
    let state = announced("save-state", text, |region| {
        let region = region.text_color(colour);
        if failed {
            region.assertive()
        } else {
            region
        }
    });
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(40.))
        .px(px(16.))
        .border_b_1()
        .border_color(t.border)
        .text_size(px(13.))
        .child(
            Label::new(file_name(open.language))
                .id("file")
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(t.text),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(pending, |state| {
                    state.child(div().size(px(7.)).rounded_full().bg(t.warn))
                })
                .child(state),
        )
}

fn statement(detail: &ExerciseDetail, width: f32, cx: &App) -> impl IntoElement {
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
    let title = detail.title.clone();
    div()
        .id("statement")
        .test_support()
        .role(Role::Region)
        .aria_label("Enunciado")
        .flex_none()
        .w(px(width))
        .h_full()
        .bg(t.bg_sidebar)
        .child(
            div()
                .id("statement-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(
                    div()
                        .px(px(32.))
                        .py(px(28.))
                        .line_height(relative(1.6))
                        .text_color(t.text_soft)
                        .child(
                            div()
                                .id("statement-title")
                                .role(Role::Heading)
                                .aria_level(2)
                                .aria_label(title.clone())
                                .mb(px(10.))
                                .text_size(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.highlight)
                                .child(title),
                        )
                        .child(
                            // Statements come from files anyone can share:
                            // links lead nowhere and no image is requested.
                            TextView::markdown("statement-text", detail.statement.clone())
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
                                }),
                        ),
                ),
        )
}
