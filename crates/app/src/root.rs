//! What the window shows: the sidebar and one screen.

use std::path::PathBuf;
use std::rc::Rc;

use codearena_core::config::Config;
use codearena_core::execution::report::RunMode;
use gpui_kit::component::label::Label;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::backend::Backend;
use crate::components::button::button;
use crate::components::provider_notice::{OnClosed, OpenAiSettings};
use crate::components::sidebar::{Section, Sidebar};
use crate::logic::environment::banner_message;
use crate::screens::exercise::ExerciseScreen;
use crate::screens::exercise_list::{ExerciseList, ListEvent};
use crate::screens::generate_exercise::GenerateExercise;
use crate::screens::progress::ProgressScreen;
use crate::screens::settings;
use crate::shortcuts::{OpenSettings, Quit, Run, Submit};
use crate::theme::{self, tokens};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum View {
    List,
    Progress,
    Exercise { id: String, minutes: Option<u32> },
    Generate,
}

pub struct Root {
    view: View,
    list: Entity<ExerciseList>,
    /// The exercises folder that `list` shows.
    folder: PathBuf,
    /// Missing-environment notice, if any.
    banner: Option<String>,
    banner_dismissed: bool,
    /// Only while it is on screen: opening it again reads the history again.
    progress: Option<Entity<ProgressScreen>>,
    /// The open exercise; closing it ends its shell and its run.
    exercise: Option<Entity<ExerciseScreen>>,
    /// The draft being generated; leaving drops it.
    generate: Option<Entity<GenerateExercise>>,
    focus: FocusHandle,
    environment_check: Task<()>,
    _list_events: Subscription,
    _system_theme: Subscription,
}

impl Root {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Shortcuts only reach the window while something in it has the focus.
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // ⌘Q and the menu reach the app, not this view, if a dialog is open.
        let (handle, root) = (window.window_handle(), cx.weak_entity());
        App::on_action(cx, {
            let root = root.clone();
            move |_: &Quit, cx| {
                let root = root.clone();
                cx.defer(move |cx| {
                    _ = handle.update(cx, |_, window, cx| {
                        root.update(cx, |root, cx| root.quit(window, cx))
                    });
                });
            }
        });
        window.on_window_should_close(cx, move |window, cx| {
            // Without an exercise it can close at once, and that quits.
            root.update(cx, |root, cx| {
                let close = root.exercise.is_none();
                if !close {
                    root.quit(window, cx);
                }
                close
            })
            .unwrap_or(true)
        });
        // The system can end the app without asking: a last chance to save.
        cx.on_app_quit(|root, cx| {
            let exercise = root.exercise.as_ref();
            if let Some((id, language, code)) = exercise.and_then(|e| e.read(cx).unsaved(cx)) {
                let saved = Backend::block(cx, |core| async move {
                    core.write_solution(id, language, code).await
                });
                if let Err(e) = saved {
                    eprintln!("Could not save the solution: {e}");
                }
            }
            async {}
        })
        .detach();
        // After the first paint: detection can take seconds (login shell).
        cx.defer_in(window, |root, _, cx| root.check_environment(cx));
        let (list, list_events) = Self::new_list(window, cx);
        Self {
            view: View::List,
            list,
            folder: Backend::core(cx).config().exercises_folder,
            banner: None,
            banner_dismissed: false,
            progress: None,
            exercise: None,
            generate: None,
            focus,
            environment_check: Task::ready(()),
            _list_events: list_events,
            _system_theme: cx.observe_window_appearance(window, |_, window, cx| {
                theme::system_changed(window.appearance(), cx);
            }),
        }
    }

    pub fn open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        // A new list each time it is shown: it reads the scores again.
        if view == View::List && self.view != View::List {
            self.show_new_list(window, cx);
        }
        // The control that had the focus may be gone with its screen.
        if section(&self.view).is_none() || section(&view).is_none() {
            self.focus.focus(window, cx);
        }
        self.progress = (view == View::Progress).then(|| {
            self.progress
                .take()
                .unwrap_or_else(|| Self::new_progress(window, cx))
        });
        self.exercise = match &view {
            View::Exercise { id, minutes } => {
                Some(Self::new_exercise(id.clone(), *minutes, window, cx))
            }
            _ => None,
        };
        self.generate = (view == View::Generate).then(|| Self::new_generator(window, cx));
        self.view = view;
        cx.notify();
    }

    fn new_exercise(
        id: String,
        minutes: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ExerciseScreen> {
        let root = cx.weak_entity();
        let back = move |window: &mut Window, cx: &mut App| {
            _ = root.update(cx, |root, cx| root.open(View::List, window, cx));
        };
        let settings = Self::ai_settings(cx);
        cx.new(|cx| ExerciseScreen::new(id, minutes, back, settings, window, cx))
    }

    fn new_generator(window: &mut Window, cx: &mut Context<Self>) -> Entity<GenerateExercise> {
        let root = cx.weak_entity();
        let leave = move |created: Option<String>, window: &mut Window, cx: &mut App| {
            let view = match created {
                Some(id) => View::Exercise { id, minutes: None },
                None => View::List,
            };
            _ = root.update(cx, |root, cx| root.open(view, window, cx));
        };
        let settings = Self::ai_settings(cx);
        cx.new(|cx| GenerateExercise::new(leave, settings, window, cx))
    }

    /// Opens Ajustes › IA from a screen or a dialog that needs a provider.
    fn ai_settings(cx: &mut Context<Self>) -> OpenAiSettings {
        let root = cx.weak_entity();
        Rc::new(move |closed, window, cx| {
            _ = root.update(cx, |root, cx| {
                root.show_settings(settings::Section::Ai, closed, window, cx);
            });
        })
    }

    fn run(&mut self, mode: RunMode, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(exercise) = self.exercise.clone() {
            exercise.update(cx, |exercise, cx| exercise.run(mode, window, cx));
        }
    }

    /// Quits once the code is saved. If it cannot be, the student decides.
    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(exercise) = self.exercise.clone() else {
            cx.quit();
            return;
        };
        let saved = exercise.update(cx, |exercise, cx| exercise.settle(cx));
        cx.spawn_in(window, async move |_, cx| {
            let saved = saved.await;
            _ = cx.update(|window, cx| {
                if saved {
                    cx.quit();
                } else if !window.has_active_dialog(cx) {
                    ask_to_quit(window, cx);
                }
            });
        })
        .detach();
    }

    fn new_progress(window: &mut Window, cx: &mut Context<Self>) -> Entity<ProgressScreen> {
        let root = cx.weak_entity();
        let open = move |id, window: &mut Window, cx: &mut App| {
            let view = View::Exercise { id, minutes: None };
            _ = root.update(cx, |root, cx| root.open(view, window, cx));
        };
        cx.new(|cx| ProgressScreen::new(open, window, cx))
    }

    fn show_new_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.list, self._list_events) = Self::new_list(window, cx);
        self.show_banner(cx);
        cx.notify();
    }

    fn new_list(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<ExerciseList>, Subscription) {
        let list = cx.new(|cx| ExerciseList::new(window, cx));
        let events = cx.subscribe_in(&list, window, |root, _, event, window, cx| match event {
            ListEvent::Open { id, minutes } => {
                let (id, minutes) = (id.clone(), *minutes);
                root.open(View::Exercise { id, minutes }, window, cx);
            }
            ListEvent::Generate => root.open(View::Generate, window, cx),
            ListEvent::ConfigureEnvironment => {
                root.open_settings(settings::Section::Environment, window, cx);
            }
            ListEvent::DismissBanner => {
                root.banner_dismissed = true;
                root.show_banner(cx);
            }
        });
        (list, events)
    }

    fn check_environment(&mut self, cx: &mut Context<Self>) {
        let status = Backend::call(cx, |core| async move { core.environment_status().await });
        self.environment_check = cx.spawn(async move |root, cx| {
            // If the check itself fails, running a solution will say why.
            let Ok(status) = status.await else { return };
            _ = root.update(cx, |root, cx| {
                root.banner = banner_message(&status);
                root.show_banner(cx);
            });
        });
    }

    fn show_banner(&self, cx: &mut Context<Self>) {
        let banner = self.banner.clone().filter(|_| !self.banner_dismissed);
        self.list.update(cx, |list, cx| list.set_banner(banner, cx));
    }

    pub fn open_settings(
        &mut self,
        section: settings::Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        self.show_settings(section, Box::new(|_| {}), window, cx);
    }

    fn show_settings(
        &mut self,
        section: settings::Section,
        on_closed: OnClosed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = cx.weak_entity();
        let closed = root.clone();
        settings::open(
            section,
            move |config, window, cx| {
                _ = root.update(cx, |root, cx| root.config_changed(config, window, cx));
            },
            move |_, cx| {
                _ = closed.update(cx, |root, cx| root.check_environment(cx));
                on_closed(cx);
            },
            window,
            cx,
        );
    }

    fn config_changed(&mut self, config: Config, window: &mut Window, cx: &mut Context<Self>) {
        if config.exercises_folder != self.folder {
            self.folder = config.exercises_folder;
            self.show_new_list(window, cx);
        }
    }
}

/// The entry of the sidebar for `view`; the other views do not show it.
fn section(view: &View) -> Option<Section> {
    match view {
        View::List => Some(Section::List),
        View::Progress => Some(Section::Progress),
        View::Exercise { .. } | View::Generate => None,
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let screen = match &self.view {
            View::List => self.list.clone().into_any_element(),
            View::Progress => div()
                .size_full()
                .children(self.progress.clone())
                .into_any_element(),
            View::Exercise { .. } => div()
                .size_full()
                .children(self.exercise.clone())
                .into_any_element(),
            View::Generate => div()
                .size_full()
                .children(self.generate.clone())
                .into_any_element(),
        };
        let root = cx.entity();
        let settings = root.clone();
        div()
            .id("codearena")
            .track_focus(&self.focus)
            .on_action(cx.listener(|root, _: &OpenSettings, window, cx| {
                // As today: settings open from the exercise only by its buttons.
                if !matches!(root.view, View::Exercise { .. }) {
                    root.open_settings(settings::Section::General, window, cx);
                }
            }))
            .on_action(cx.listener(|root, _: &Run, window, cx| {
                root.run(RunMode::Run, window, cx);
            }))
            .on_action(cx.listener(|root, _: &Submit, window, cx| {
                root.run(RunMode::Submit, window, cx);
            }))
            .flex()
            .size_full()
            .bg(t.bg)
            .text_color(t.text)
            .children(section(&self.view).map(|section| {
                Sidebar::new(
                    section,
                    move |section, window, cx| {
                        let view = match section {
                            Section::List => View::List,
                            Section::Progress => View::Progress,
                        };
                        root.update(cx, |root, cx| root.open(view, window, cx));
                    },
                    move |(), window, cx| {
                        settings.update(cx, |root, cx| {
                            root.open_settings(settings::Section::General, window, cx)
                        });
                    },
                )
            }))
            .child(
                div()
                    .id("main")
                    .role(Role::Main)
                    .flex_1()
                    .min_w_0()
                    .child(screen),
            )
    }
}

fn ask_to_quit(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, cx| {
        let t = tokens(cx);
        let action = |id: &'static str, label: &'static str, cx: &App| {
            button(id, label, cx)
                .min_h(px(40.))
                .px(px(14.))
                .border_1()
                .border_color(t.border_strong)
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        };
        dialog
            .title("No se pudo guardar tu código")
            .child(Label::new(
                "Si sales ahora, pierdes los cambios que no se han guardado.",
            ))
            .child(
                div()
                    .mt(px(16.))
                    .flex()
                    .justify_end()
                    .gap(px(10.))
                    .child(
                        action("quit-anyway", "Salir sin guardar", cx)
                            .text_color(t.err_text)
                            .on_click(|_, _, cx| cx.quit()),
                    )
                    .child(
                        action("quit-cancel", "Seguir en la app", cx)
                            .bg(t.primary)
                            .text_color(t.on_primary)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
    });
}

#[cfg(test)]
mod tests {
    use crate::shortcuts::SETTINGS;
    use crate::testing::open_app;
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{TestAppContext, VisualTestContext};

    #[gpui_kit::test]
    fn the_sidebar_marks_the_open_section(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, cx| {
            assert_eq!(window.find("nav-list").selected(), Some(true));
            assert_eq!(window.find("nav-progress").selected(), Some(false));
            window.click("nav-progress", cx);
            assert_eq!(window.find("nav-list").selected(), Some(false));
            assert_eq!(window.find("nav-progress").selected(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn the_sidebar_works_with_the_keyboard(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, cx| {
            window.press("tab", cx);
            window.press("tab", cx);
            assert_eq!(window.find("nav-progress").focused(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find("nav-progress").selected(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn settings_open_from_the_sidebar_and_close_with_escape(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, cx| {
            window.click("nav-settings", cx);
            assert!(window.has_active_dialog(cx));
        });
        app.update(cx, |window, cx| {
            window.press("escape", cx);
        });
        app.update(cx, |window, cx| {
            assert!(!window.has_active_dialog(cx));
            assert_eq!(window.find("nav-settings").focused(), Some(true));
        });
    }

    #[gpui_kit::test]
    fn the_settings_shortcut_opens_them_once(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, cx| {
            window.press(SETTINGS, cx);
            assert!(window.has_active_dialog(cx));
        });
        app.update(cx, |window, cx| {
            window.press(SETTINGS, cx);
        });
        app.update(cx, |window, cx| {
            window.press("escape", cx);
        });
        app.update(cx, |window, cx| {
            assert!(!window.has_active_dialog(cx), "only one dialog was open");
        });
    }

    #[gpui_kit::test]
    fn the_dialog_keeps_the_focus(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, cx| window.click("nav-settings", cx));
        app.update(cx, |window, cx| {
            for _ in 0..6 {
                window.press("tab", cx);
                for id in ["nav-list", "nav-progress", "nav-settings"] {
                    assert_ne!(window.find(id).focused(), Some(true), "{id}");
                }
            }
        });
    }

    #[gpui_kit::test]
    fn every_control_has_a_name(cx: &mut TestAppContext) {
        let app = open_app(cx);
        app.update(cx, |window, _| {
            for (id, label) in [
                ("nav-list", "Ejercicios"),
                ("nav-progress", "Mi progreso"),
                ("nav-settings", "Ajustes"),
            ] {
                assert_eq!(window.find(id).label(), Some(label));
            }
        });
    }

    /// Two elements with the same identity make GPUI panic (debug builds) or
    /// drop one of them from what a screen reader reads.
    #[gpui_kit::test]
    fn every_screen_works_with_a_screen_reader(cx: &mut TestAppContext) {
        let app = open_app(cx);
        let handle = app.update(cx, |window, _| window.window_handle());
        VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
        app.wait_for(cx, |window, _| window.try_find("configure").is_some());
        for id in [
            "nav-settings",
            "settings-appearance",
            "settings-ai",
            "settings-environment",
        ] {
            app.update(cx, |window, cx| window.click(id, cx));
        }
        app.wait_for(cx, |window, _| {
            window.try_find("environment-install").is_some()
        });
        app.update(cx, |window, cx| window.click("environment-install", cx));
        app.update(cx, |window, cx| window.press("escape", cx));
        app.update(cx, |window, cx| window.press("escape", cx));
        app.update(cx, |window, cx| window.click("nav-progress", cx));
        app.wait_for(cx, |window, _| window.try_find("export").is_some());
        app.update(cx, |window, cx| window.click("nav-list", cx));
        app.wait_for(cx, |window, _| !window.find_all("open").is_empty());
        app.update(cx, |window, cx| {
            let row = window.find_all("open")[0].bounds().center();
            window.drag(row, row, cx);
        });
        app.update(cx, |window, cx| window.click("start-confirm", cx));
        app.wait_for(cx, |window, _| window.try_find("run").is_some());
        // The JDK of the tests does not exist: the run fails, and is listed or not.
        app.update(cx, |window, cx| window.click("run", cx));
        app.wait_for(cx, |window, _| window.try_find("run-error").is_some());
        for id in ["tab-history", "tab-terminal"] {
            app.update(cx, |window, cx| window.click(id, cx));
        }
        app.wait_for(cx, |window, _| window.try_find("terminal").is_some());
    }

    #[cfg(unix)]
    #[gpui_kit::test]
    fn quitting_shuts_the_core_down(cx: &mut TestAppContext) {
        let app = open_app(cx);
        let (tx, rx) = std::sync::mpsc::channel();
        let core = app.update(cx, |_, cx| crate::backend::Backend::core(cx).clone());
        core.spawn_shell("two-sum", 80, 24, |_| {}, move |_| tx.send(()).unwrap())
            .unwrap();
        cx.quit();
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .expect("the shell ended");
    }
}
