//! What the window shows: the sidebar and one screen.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::sidebar::{Section, Sidebar};
use crate::components::unavailable::unavailable;
use crate::screens::settings;
use crate::shortcuts::OpenSettings;
use crate::theme::{self, tokens};

// The exercise and generation views arrive with their screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    List,
    Progress,
}

pub struct Root {
    view: View,
    focus: FocusHandle,
    _system_theme: Subscription,
}

impl Root {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Shortcuts only reach the window while something in it has the focus.
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            view: View::List,
            focus,
            _system_theme: cx.observe_window_appearance(window, |_, window, cx| {
                theme::system_changed(window.appearance(), cx);
            }),
        }
    }

    pub fn open(&mut self, view: View, _: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        cx.notify();
    }

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        settings::open(
            settings::Section::General,
            |_, _, _| {},
            |_, _| {},
            window,
            cx,
        );
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let (section, title) = match self.view {
            View::List => (Section::List, "Ejercicios"),
            View::Progress => (Section::Progress, "Mi progreso"),
        };
        let root = cx.entity();
        let settings = root.clone();
        div()
            .id("codearena")
            .track_focus(&self.focus)
            .on_action(cx.listener(|root, _: &OpenSettings, window, cx| {
                root.open_settings(window, cx);
            }))
            .flex()
            .size_full()
            .bg(t.bg)
            .text_color(t.text)
            .child(Sidebar::new(
                section,
                move |section, window, cx| {
                    let view = match section {
                        Section::List => View::List,
                        Section::Progress => View::Progress,
                    };
                    root.update(cx, |root, cx| root.open(view, window, cx));
                },
                move |(), window, cx| {
                    settings.update(cx, |root, cx| root.open_settings(window, cx));
                },
            ))
            .child(
                div()
                    .id("main")
                    .role(Role::Main)
                    .flex_1()
                    .min_w_0()
                    .p(px(48.))
                    .child(unavailable(title, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use crate::shortcuts::SETTINGS;
    use crate::testing::open_app;
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::TestAppContext;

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
            for label in ["Ejercicios", "Mi progreso", "Ajustes"] {
                window.find_by_label(label);
            }
        });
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
