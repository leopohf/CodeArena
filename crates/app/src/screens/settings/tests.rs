//! The `settings` scenarios of `e2e/settings-progress.spec.ts`.

use std::cell::{Cell, RefCell};
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use codearena_core::ai::settings::{AiConfig, Provider};
use codearena_core::config::appearance::MonoFont;
use codearena_core::config::Config;
use gpui_kit::base::test_support::texts;
use gpui_kit::component::{Theme, WindowExt as _};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{point, px, App, MouseButton, Role, ScrollDelta, TestAppContext, Window};

use super::{open, Section};
use crate::backend::Backend;
use crate::shortcuts::SETTINGS;
use crate::testing::{open_app, TestApp};
use crate::theme::{tokens, CODE_FONT};

const FAKE_KEY: &str = "fake-key-for-tests";
const MAC: bool = cfg!(target_os = "macos");
const SELECT_ALL: &str = if MAC { "cmd-a" } else { "ctrl-a" };
const UNDO: &str = if MAC { "cmd-z" } else { "ctrl-z" };

/// `Core` answers from its own threads, outside the test scheduler.
fn wait_until(
    app: &TestApp,
    cx: &mut TestAppContext,
    what: &str,
    mut ready: impl FnMut(&mut Window, &mut App) -> bool,
) {
    for _ in 0..500 {
        if app.update(cx, &mut ready) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let shown = app.update(cx, |window, _| {
        let all = texts(window);
        all.iter().map(|t| t.text().to_string()).collect::<Vec<_>>()
    });
    panic!("never happened: {what}. On screen: {shown:?}");
}

fn shows(window: &Window, text: &str) -> bool {
    texts(window).iter().any(|t| t.text() == text)
}

fn wait_for_text(app: &TestApp, cx: &mut TestAppContext, text: &str) {
    wait_until(app, cx, text, |window, _| shows(window, text));
}

fn click(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.update(cx, |window, cx| window.click(id, cx));
    app.update(cx, |_, _| {});
}

fn press(app: &TestApp, cx: &mut TestAppContext, key: &str) {
    app.update(cx, |window, cx| window.press(key, cx));
    app.update(cx, |_, _| {});
}

fn fill(app: &TestApp, cx: &mut TestAppContext, id: &'static str, text: &str) {
    click(app, cx, id);
    app.update(cx, |window, cx| {
        window.press(SELECT_ALL, cx);
        window.input(text, cx);
    });
    app.update(cx, |_, _| {});
}

/// Opens a list and picks the option that starts with `text`.
fn choose(app: &TestApp, cx: &mut TestAppContext, id: &'static str, text: &str) {
    click(app, cx, id);
    app.update(cx, |window, cx| window.input(text, cx));
    press(app, cx, "enter");
}

fn value(window: &Window, id: &'static str) -> Option<String> {
    window.find(id).value().map(str::to_string)
}

fn config(app: &TestApp, cx: &mut TestAppContext) -> Config {
    app.update(cx, |_, cx| Backend::core(cx).config())
}

/// Opens the app with "Ana" as the saved name.
fn open_as_ana(cx: &mut TestAppContext) -> TestApp {
    let app = open_app(cx);
    let saved = app.update(cx, |_, cx| {
        Backend::call(cx, |core| async move { core.set_name("Ana".into()).await })
    });
    cx.foreground_executor().block_test(saved).unwrap();
    app
}

fn open_section(cx: &mut TestAppContext, tab: &'static str) -> TestApp {
    let app = open_as_ana(cx);
    click(&app, cx, "nav-settings");
    click(&app, cx, tab);
    app
}

/// What the callbacks of `open` received.
struct Calls {
    changes: Rc<RefCell<Vec<Config>>>,
    closed: Rc<Cell<usize>>,
}

fn open_with_callbacks(app: &TestApp, cx: &mut TestAppContext) -> Calls {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let closed = Rc::new(Cell::new(0));
    let calls = Calls {
        changes: changes.clone(),
        closed: closed.clone(),
    };
    app.update(cx, |window, cx| {
        open(
            Section::General,
            move |config, _, _| changes.borrow_mut().push(config),
            move |_, _| closed.set(closed.get() + 1),
            window,
            cx,
        );
    });
    app.update(cx, |_, _| {});
    calls
}

#[gpui_kit::test]
fn open_from_the_sidebar_and_close_with_escape(cx: &mut TestAppContext) {
    let app = open_app(cx);
    let folder = config(&app, cx).exercises_folder.display().to_string();
    click(&app, cx, "nav-settings");
    app.update(cx, |window, _| {
        let dialogs = window.find_all_by_role(Role::Dialog);
        assert_eq!(dialogs[0].label(), Some("Ajustes"));
        assert!(shows(window, &folder));
    });
    press(&app, cx, "escape");
    app.update(cx, |window, cx| {
        assert!(!window.has_active_dialog(cx));
        assert!(!shows(window, &folder));
    });
}

#[gpui_kit::test]
fn the_keyboard_shortcut_opens_them(cx: &mut TestAppContext) {
    let app = open_app(cx);
    press(&app, cx, SETTINGS);
    app.update(cx, |window, _| {
        assert!(shows(window, "Carpeta de ejercicios"))
    });
}

#[gpui_kit::test]
fn saves_the_name_and_the_progress_screen_shows_it(cx: &mut TestAppContext) {
    let app = open_as_ana(cx);
    let calls = open_with_callbacks(&app, cx);
    app.update(cx, |window, _| {
        assert_eq!(value(window, "settings-name").as_deref(), Some("Ana"));
        assert_eq!(window.find("settings-name").label(), Some("Tu nombre"));
    });
    fill(&app, cx, "settings-name", "Beatriz");
    press(&app, cx, "enter");
    wait_for_text(&app, cx, "Guardado");
    assert_eq!(config(&app, cx).name.as_deref(), Some("Beatriz"));
    let changes = calls.changes.borrow();
    assert_eq!(changes.last().unwrap().name.as_deref(), Some("Beatriz"));
    press(&app, cx, "escape");
    click(&app, cx, "nav-progress");
    app.wait_for(cx, |window, _| {
        let all = window.elements();
        all.iter()
            .any(|e| e.label() == Some("Beatriz") || e.value() == Some("Beatriz"))
    });
}

#[gpui_kit::test]
fn switches_section(cx: &mut TestAppContext) {
    let app = open_app(cx);
    click(&app, cx, "nav-settings");
    for (tab, title) in [
        ("settings-appearance", "Apariencia"),
        ("settings-environment", "Entorno"),
        ("settings-ai", "IA"),
        ("settings-general", "General"),
    ] {
        click(&app, cx, tab);
        app.update(cx, |window, _| {
            assert_eq!(window.find(tab).label(), Some(title));
            assert_eq!(window.find(tab).selected(), Some(true));
            assert!(shows(window, title), "{title}");
        });
    }
}

#[gpui_kit::test]
fn saves_the_name_on_blur_also_when_closing(cx: &mut TestAppContext) {
    let app = open_as_ana(cx);
    // A window in the background has no focus to lose.
    app.update(cx, |window, _| window.activate_window());
    for (name, close) in [("Carlos", "close"), ("Diana", "escape"), ("Eva", "tab")] {
        let calls = open_with_callbacks(&app, cx);
        fill(&app, cx, "settings-name", name);
        match close {
            "close" => click(&app, cx, "close"),
            key => press(&app, cx, key),
        }
        wait_until(&app, cx, name, |_, cx| {
            Backend::core(cx).config().name.as_deref() == Some(name)
        });
        wait_until(&app, cx, "the callback", |_, _| {
            !calls.changes.borrow().is_empty()
        });
        assert_eq!(calls.changes.borrow().len(), 1, "saved once");
        assert_eq!(calls.closed.get(), usize::from(close != "tab"));
    }
}

#[gpui_kit::test]
fn changing_the_folder_reports_the_new_configuration(cx: &mut TestAppContext) {
    let app = open_app(cx);
    let calls = open_with_callbacks(&app, cx);
    let before = config(&app, cx).exercises_folder;

    click(&app, cx, "settings-folder");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple);
        None
    });
    app.update(cx, |_, _| {});
    assert_eq!(config(&app, cx).exercises_folder, before, "cancelled");

    click(&app, cx, "settings-folder");
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/tmp/ejercicios")]));
    wait_for_text(&app, cx, "/tmp/ejercicios");
    let changes = calls.changes.borrow();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].exercises_folder,
        PathBuf::from("/tmp/ejercicios")
    );
}

#[gpui_kit::test]
fn theme_font_and_size_apply_at_once(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-appearance");
    let dark = app.update(cx, |_, cx| tokens(cx).bg);
    app.update(cx, |window, cx| {
        assert_eq!(window.find("theme-dark").checked(), Some(true));
        window.click("theme-light", cx);
        // Before the save is done.
        assert_ne!(tokens(cx).bg, dark);
    });
    wait_until(&app, cx, "the theme is checked", |window, _| {
        window.find("theme-light").checked() == Some(true)
    });

    choose(&app, cx, "settings-font-size", "18");
    app.update(cx, |_, cx| {
        assert_eq!(Theme::global(cx).mono_font_size, px(18.));
    });
    wait_until(&app, cx, "the size is saved", |_, cx| {
        Backend::core(cx).config().appearance.font_size == 18
    });

    choose(&app, cx, "settings-font", "Fuente");
    app.update(cx, |_, cx| {
        assert_ne!(Theme::global(cx).mono_font_family, CODE_FONT);
    });
    wait_until(&app, cx, "the font is saved", |_, cx| {
        Backend::core(cx).config().appearance.mono_font == MonoFont::System
    });
}

#[gpui_kit::test]
fn the_theme_works_with_the_keyboard(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-appearance");
    for _ in 0..20 {
        if app.update(cx, |window, _| window.find("theme-dark").focused()) == Some(true) {
            break;
        }
        press(&app, cx, "tab");
    }
    press(&app, cx, "right");
    wait_until(&app, cx, "the theme is checked", |window, _| {
        let light = window.find("theme-light");
        light.checked() == Some(true) && light.focused() == Some(true)
    });
}

#[gpui_kit::test]
fn a_failed_appearance_save_is_reverted(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-appearance");
    let dark = app.update(cx, |_, cx| tokens(cx).bg);
    let folder = app.home().join("config");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, "a file where the folder should be").unwrap();

    app.update(cx, |window, cx| {
        window.click("theme-light", cx);
        assert_ne!(tokens(cx).bg, dark);
    });
    wait_until(&app, cx, "the error", |window, _| {
        window.try_find("settings-error").is_some()
    });
    app.update(cx, |window, cx| {
        assert_eq!(tokens(cx).bg, dark);
        assert_eq!(window.find("theme-dark").checked(), Some(true));
    });

    choose(&app, cx, "settings-font-size", "18");
    wait_until(&app, cx, "the size goes back", |window, cx| {
        value(window, "settings-font-size").as_deref() == Some("14 px")
            && Theme::global(cx).mono_font_size == px(14.)
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn chooses_and_clears_the_shell(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-appearance");
    app.update(cx, |window, _| {
        assert!(shows(window, "El predeterminado de tu sistema"));
        assert!(window.try_find("settings-shell-clear").is_none());
    });

    click(&app, cx, "settings-shell");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories);
        Some(vec![PathBuf::from("/bin/sh")])
    });
    wait_for_text(&app, cx, "/bin/sh");

    // Not a program: the error is shown and the shell stays.
    click(&app, cx, "settings-shell");
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/etc/hosts")]));
    wait_for_text(
        &app,
        cx,
        "El archivo elegido no es un programa que se pueda ejecutar.",
    );
    app.update(cx, |window, _| assert!(shows(window, "/bin/sh")));

    click(&app, cx, "settings-shell-clear");
    wait_for_text(&app, cx, "El predeterminado de tu sistema");
    assert_eq!(config(&app, cx).appearance.shell, None);
}

#[gpui_kit::test]
fn the_ai_model_is_required_for_compatible_servers(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-ai");
    choose(&app, cx, "ai-provider", "Compatible");
    click(&app, cx, "ai-save");
    wait_for_text(&app, cx, "Indica el modelo.");

    fill(&app, cx, "ai-model", "llama3");
    fill(&app, cx, "ai-temperature", "abc");
    click(&app, cx, "ai-save");
    wait_for_text(&app, cx, "La temperatura debe ser un número.");
    assert_eq!(config(&app, cx).ai, AiConfig::default(), "nothing saved");

    fill(&app, cx, "ai-temperature", "0,7");
    click(&app, cx, "ai-save");
    wait_for_text(&app, cx, "Guardado");
    let saved = config(&app, cx).ai;
    assert_eq!(saved.provider, Provider::Openai);
    assert_eq!(saved.model, "llama3");
    assert_eq!(saved.temperature, Some(0.7));
}

/// Answers one request with an empty 200 and hands the request over.
fn serve_once() -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        while !request.ends_with(b"\r\n\r\n") {
            let n = socket.read(&mut buffer).unwrap();
            assert_ne!(n, 0, "the request ended early");
            request.extend_from_slice(&buffer[..n]);
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}")
            .unwrap();
        tx.send(String::from_utf8(request).unwrap()).unwrap();
    });
    (url, rx)
}

#[gpui_kit::test]
fn tests_the_connection_after_saving(cx: &mut TestAppContext) {
    let (url, requests) = serve_once();
    let app = open_section(cx, "settings-ai");
    fill(&app, cx, "ai-key", FAKE_KEY);
    click(&app, cx, "ai-key-save");
    wait_for_text(&app, cx, "Clave guardada");

    fill(&app, cx, "ai-url", &url);
    fill(&app, cx, "ai-model", "claude-haiku-4-5");
    click(&app, cx, "ai-test");
    wait_for_text(
        &app,
        cx,
        "✓ Conexión correcta. Modelo claude-haiku-4-5 disponible.",
    );
    // The edits that were not saved yet are what was tested.
    let request = requests.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(request.starts_with("GET /v1/models/claude-haiku-4-5 "));
    assert_eq!(config(&app, cx).ai.model, "claude-haiku-4-5");
    app.update(cx, |window, _| {
        assert_eq!(window.find("ai-test").label(), Some("Probar conexión"));
    });
}

#[gpui_kit::test]
fn the_key_leaves_the_field_once_saved(cx: &mut TestAppContext) {
    let app = open_section(cx, "settings-ai");
    wait_for_text(&app, cx, "Sin configurar");
    app.update(cx, |window, _| {
        assert_eq!(window.find("ai-key-save").disabled(), Some(true));
        assert_eq!(window.find("ai-key-delete").disabled(), Some(true));
    });
    fill(&app, cx, "ai-key", FAKE_KEY);
    click(&app, cx, "ai-key-save");
    wait_for_text(&app, cx, "Clave guardada");
    wait_for_text(&app, cx, "Configurada");
    app.update(cx, |window, _| {
        // Empty: there is nothing to save.
        assert_eq!(window.find("ai-key-save").disabled(), Some(true));
    });

    app.update(cx, |window, cx| {
        let down = ScrollDelta::Pixels(point(px(0.), px(-600.)));
        window.scroll("ai-save", down, cx);
    });
    click(&app, cx, "ai-key-delete");
    wait_for_text(&app, cx, "Sin configurar");
    app.update(cx, |window, _| assert!(shows(window, "Clave borrada")));
}

#[gpui_kit::test]
fn a_saved_key_never_returns_to_the_field(cx: &mut TestAppContext) {
    fn assert_hidden(app: &TestApp, cx: &mut TestAppContext) {
        app.update(cx, |window, _| {
            let everything = format!("{:?} {:?}", window.elements(), texts(window));
            assert!(!everything.contains(FAKE_KEY));
        });
    }
    let app = open_section(cx, "settings-ai");
    fill(&app, cx, "ai-key", FAKE_KEY);
    assert_hidden(&app, cx);
    app.update(cx, |window, cx| {
        window.click("ai-key-save", cx);
        // At once, not when the keychain answers.
        assert_eq!(window.find("ai-key-save").disabled(), Some(true));
    });
    wait_for_text(&app, cx, "Configurada");
    assert_hidden(&app, cx);

    // Undo does not bring it back.
    click(&app, cx, "ai-key");
    press(&app, cx, UNDO);
    app.update(cx, |window, _| {
        assert_eq!(window.find("ai-key-save").disabled(), Some(true));
    });
    assert_hidden(&app, cx);

    // Nor does another provider, another section or opening settings again.
    choose(&app, cx, "ai-provider", "Compatible");
    choose(&app, cx, "ai-provider", "Anthropic");
    assert_hidden(&app, cx);
    click(&app, cx, "settings-general");
    click(&app, cx, "settings-ai");
    wait_for_text(&app, cx, "Configurada");
    assert_hidden(&app, cx);
    press(&app, cx, "escape");
    click(&app, cx, "nav-settings");
    click(&app, cx, "settings-ai");
    wait_for_text(&app, cx, "Configurada");
    app.update(cx, |window, _| {
        assert_eq!(window.find("ai-key-save").disabled(), Some(true));
    });
    assert_hidden(&app, cx);
}

#[gpui_kit::test]
fn tab_stays_inside_the_dialog(cx: &mut TestAppContext) {
    let app = open_as_ana(cx);
    click(&app, cx, "nav-settings");
    let focused = |app: &TestApp, cx: &mut TestAppContext, id: &'static str| {
        app.update(cx, |window, _| window.find(id).focused()) == Some(true)
    };
    app.update(cx, |window, _| {
        assert_eq!(window.find("close").label(), Some("Cerrar ajustes"));
    });
    assert!(focused(&app, cx, "close"));
    press(&app, cx, "shift-tab");
    assert!(focused(&app, cx, "settings-name"));
    press(&app, cx, "tab");
    assert!(focused(&app, cx, "close"));
}

#[gpui_kit::test]
fn a_click_outside_closes_them(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt as _;
    let app = open_app(cx);
    let calls = open_with_callbacks(&app, cx);
    for (x, closed) in [(640., 0), (100., 1)] {
        app.update(cx, |window, cx| {
            let position = point(px(x), px(400.));
            window.pointer_down(position, MouseButton::Left, cx);
            window.pointer_up(position, MouseButton::Left, cx);
        });
        app.update(cx, |_, _| {});
        assert_eq!(calls.closed.get(), closed);
    }
}
