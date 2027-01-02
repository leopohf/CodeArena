//! What a student does on the screen, on a real `Core` and with the Node of
//! this machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use codearena_core::config::{load_or_create, save};
use codearena_core::exercises::templates::Language;
use gpui_kit::component::WindowExt as _;
use gpui_kit::test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{point, px, Role, TestAppContext, VisualTestContext, Window};

use crate::shortcuts::{Quit, RUN, SUBMIT};
use crate::testing::{node, open_app_with, Answer, FakeAi, TestApp};

const UNDO: &str = if cfg!(target_os = "macos") {
    "cmd-z"
} else {
    "ctrl-z"
};

const EXERCISE: &str = r#"
version: 1
title: Suma de dos
topic: Arreglos
difficulty: easy
max_minutes: 10
statement: |
  Devuelve los **índices** que suman `target`.
function:
  name: twoSum
  parameters:
    - { name: nums, type: "int[]" }
    - { name: target, type: int }
  returns: "int[]"
cases:
  - { input: [[2, 7, 11, 15], 9], expected: [0, 1], visible: true }
  - { input: [[3, 2, 4], 6], expected: [1, 2], visible: true }
  - { input: [[3, 3], 6], expected: [0, 1] }
  - { input: [[1, 2], 3], expected: [0, 1] }
"#;

const ATTEMPTS: &str = r#"{"version": 1, "exercises": {"two-sum": [
  {"number": 1, "date": "2026-11-16T12:00:00Z", "mode": "run", "language": "java",
   "outcome": "compile_error", "cases": [{"number": 1, "status": "not_run"}],
   "passed": 0, "total": 2, "score": 0, "durationMs": 900, "note": "falta un return",
   "code": "class Solution {", "timeUsedSec": null, "timeLimitSec": null},
  {"number": 2, "date": "2026-11-17T12:00:00Z", "mode": "run", "language": "java",
   "outcome": "completed",
   "cases": [{"number": 1, "status": "passed"}, {"number": 2, "status": "failed"}],
   "passed": 1, "total": 2, "score": 50, "durationMs": 34,
   "note": "El caso 2 devuelve [0,0].", "code": "class Solution {}",
   "timeUsedSec": null, "timeLimitSec": null},
  {"number": 3, "date": "2026-11-18T12:00:00Z", "mode": "submit", "language": "java",
   "outcome": "completed", "cases": [{"number": 1, "status": "passed"}],
   "passed": 4, "total": 4, "score": 100, "durationMs": 1300, "note": null,
   "code": "class Solution { int x; }", "timeUsedSec": 125, "timeLimitSec": 600}
]}}"#;

/// Right in the first visible case and in the hidden ones.
const PARTIAL: &str = "export function twoSum(nums: number[], target: number): number[] {
  console.log('depurando...');
  return [0, 1];
}
";

fn folder(home: &Path) -> PathBuf {
    home.join("Documents/CodeArena/two-sum")
}

fn scenario(home: &Path) {
    fs::create_dir_all(folder(home)).unwrap();
    fs::write(folder(home).join("exercise.yaml"), EXERCISE).unwrap();
}

fn with_attempts(home: &Path) {
    scenario(home);
    fs::create_dir_all(home.join("data")).unwrap();
    fs::write(home.join("data/attempts.json"), ATTEMPTS).unwrap();
}

fn open_with(cx: &mut TestAppContext, prepare: impl FnOnce(&Path)) -> TestApp {
    let app = open_app_with(cx, prepare);
    start(&app, None, cx);
    app.wait_for(cx, |window, _| window.try_find("run").is_some());
    app
}

fn open(cx: &mut TestAppContext) -> TestApp {
    open_with(cx, scenario)
}

/// Opens the exercise from the list, with a time limit or without.
fn start(app: &TestApp, minutes: Option<&'static str>, cx: &mut TestAppContext) {
    app.wait_for(cx, |window, _| !window.find_all("open").is_empty());
    app.update(cx, |window, cx| {
        let row = window.find_all("open")[0].bounds().center();
        window.drag(row, row, cx);
    });
    if let Some(mode) = minutes {
        app.update(cx, |window, cx| window.click(mode, cx));
    }
    app.update(cx, |window, cx| window.click("start-confirm", cx));
}

/// Writes `code` as the TypeScript solution and sets Node. False without Node.
fn typescript(home: &Path, code: &str) -> bool {
    let Some(node) = node() else {
        eprintln!("skipped: no Node that runs TypeScript");
        return false;
    };
    let config_folder = home.join("config");
    let mut config = load_or_create(&config_folder, home.into()).unwrap();
    config.language = Language::Typescript;
    config.node_path = Some(node);
    save(&config_folder, &config).unwrap();
    fs::write(folder(home).join("solution.ts"), code).unwrap();
    true
}

/// The app on `code`, ready to run; `None` without Node.
fn open_code(cx: &mut TestAppContext, code: &str) -> Option<TestApp> {
    node()?;
    Some(open_with(cx, |home| {
        scenario(home);
        assert!(typescript(home, code));
    }))
}

fn shows(window: &Window, text: &str) -> bool {
    window
        .elements()
        .iter()
        .any(|e| e.visible() && (e.value() == Some(text) || e.label() == Some(text)))
}

fn wait_to_see(app: &TestApp, cx: &mut TestAppContext, text: &str) {
    app.wait_for(cx, |window, _| shows(window, text));
}

fn editor(window: &Window) -> Option<ElementSnapshot> {
    window
        .elements()
        .into_iter()
        .find(|e| e.label() == Some("Código de la solución"))
}

/// Types at the end of the code.
fn type_code(app: &TestApp, cx: &mut TestAppContext, text: &str) {
    app.update(cx, |window, cx| window.click("code", cx));
    app.update(cx, |window, cx| window.input(text, cx));
}

fn let_it_save(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

fn java(app: &TestApp) -> String {
    fs::read_to_string(folder(app.home()).join("Solution.java")).unwrap_or_default()
}

/// Makes saving the Java solution fail on every system.
fn break_saving(app: &TestApp) {
    let file = folder(app.home()).join("Solution.java");
    _ = fs::remove_file(&file);
    fs::create_dir_all(file.join("x")).unwrap();
}

fn pick_language(app: &TestApp, cx: &mut TestAppContext, name: &str) {
    app.update(cx, |window, cx| window.click("language", cx));
    app.update(cx, |window, cx| {
        let option = window
            .find_all_by_role(Role::ListItem)
            .into_iter()
            .find(|e| e.label() == Some(name));
        if let Some(option) = option {
            let (scope, id) = option.path().split_at(option.path().len() - 1);
            window
                .within(scope.last().unwrap().clone())
                .click(id[0].clone(), cx);
        }
    });
    app.update(cx, |_, _| {});
}

fn disabled(window: &Window, id: &'static str) -> bool {
    window.find(id).disabled() == Some(true)
}

fn wait_for_runs(app: &TestApp, cx: &mut TestAppContext, runs: usize) {
    let text = format!("{runs} ejecuciones");
    app.wait_for(cx, |window, _| {
        window
            .try_find("run-count")
            .is_some_and(|count| count.label() == Some(&text))
    });
}

fn attempts(app: &TestApp) -> Vec<serde_json::Value> {
    let Ok(text) = fs::read_to_string(app.home().join("data/attempts.json")) else {
        return Vec::new();
    };
    let store: serde_json::Value = serde_json::from_str(&text).unwrap();
    store["exercises"]["two-sum"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn attempt_label(window: &Window, number: usize) -> String {
    let row = window.find(("attempt", number));
    row.label().unwrap().to_string()
}

fn click_attempt(app: &TestApp, number: usize, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| window.click(("attempt", number), cx));
}

fn open_history(app: &TestApp, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| window.click("tab-history", cx));
}

#[gpui_kit::test]
fn shows_the_statement_and_the_saved_solution(cx: &mut TestAppContext) {
    let app = open(cx);
    app.update(cx, |window, _| {
        assert_eq!(window.find("title").label(), Some("Suma de dos"));
        assert!(shows(window, "Solution.java"));
        assert!(shows(window, "Guardado"));
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("int[] twoSum(int[] nums"));
        let logo = window.find("logo");
        assert_eq!(logo.role(), Some(Role::Image));
        assert_eq!(logo.label(), Some("CodeArena"));
        assert!(window.try_find("timer").is_none());
    });
}

#[gpui_kit::test]
fn a_statement_never_runs_html_or_requests_images(cx: &mut TestAppContext) {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let statement = format!(
        "  ![a]({url}/a.png) <img src=\"{url}/b.png\"> <script>fetch('{url}')</script>\n\n  [Lee esto]({url}/c)\n"
    );
    let text = EXERCISE.replace(
        "  Devuelve los **índices** que suman `target`.\n",
        &statement,
    );
    assert_ne!(text, EXERCISE);
    let app = open_with(cx, |home| {
        scenario(home);
        fs::write(folder(home).join("exercise.yaml"), text).unwrap();
    });
    // Every spot where the link can be.
    for y in (100..260).step_by(8) {
        app.update(cx, |window, cx| {
            window.click_at("statement", point(px(60.), px(y as f32)), cx);
        });
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(server.accept().is_err(), "something was requested");
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn saves_what_is_typed_in_the_editor(cx: &mut TestAppContext) {
    let app = open(cx);
    type_code(&app, cx, "// hola");
    app.update(cx, |window, _| {
        assert!(shows(window, "Cambios sin guardar"));
    });
    let_it_save(cx);
    wait_to_see(&app, cx, "Guardado");
    assert!(java(&app).contains("// hola"));
}

#[gpui_kit::test]
fn loading_a_solution_does_not_save_it(cx: &mut TestAppContext) {
    let app = open(cx);
    let_it_save(cx);
    app.update(cx, |window, _| assert!(shows(window, "Guardado")));
    let before = fs::metadata(folder(app.home()).join("Solution.java"))
        .and_then(|file| file.modified())
        .ok();
    pick_language(&app, cx, "TypeScript");
    wait_to_see(&app, cx, "solution.ts");
    pick_language(&app, cx, "Java");
    wait_to_see(&app, cx, "Solution.java");
    let_it_save(cx);
    let after = fs::metadata(folder(app.home()).join("Solution.java"))
        .and_then(|file| file.modified())
        .ok();
    assert_eq!(before, after);
}

#[gpui_kit::test]
fn shows_the_error_when_saving_fails(cx: &mut TestAppContext) {
    let app = open(cx);
    break_saving(&app);
    type_code(&app, cx, "x");
    let_it_save(cx);
    app.wait_for(cx, |window, _| {
        let state = window.find("save-state");
        let text = state.value().or(state.label()).unwrap_or_default();
        text.starts_with("No se pudo guardar: ")
    });
}

#[gpui_kit::test]
fn run_shows_the_visible_cases(cx: &mut TestAppContext) {
    let Some(app) = open_code(cx, PARTIAL) else {
        return;
    };
    app.update(cx, |window, cx| window.click("run", cx));
    wait_to_see(&app, cx, "CASOS VISIBLES");
    app.update(cx, |window, _| {
        let summary = window.find("summary");
        let summary = summary.value().or(summary.label()).unwrap().to_string();
        assert!(
            summary.starts_with("1 de 2 casos superados · "),
            "{summary}"
        );
        for text in ["[3, 2, 4], 6", "[1, 2]", "Superado", "Fallido"] {
            assert!(shows(window, text), "{text}: {:#?}", window.elements());
        }
        let output = window.find("output");
        assert!(output.value().unwrap().contains("depurando..."));
    });
    wait_for_runs(&app, cx, 1);
    let attempts = attempts(&app);
    assert_eq!(attempts[0]["mode"], "run");
    assert_eq!(attempts[0]["language"], "typescript");
    assert!(attempts[0]["timeUsedSec"].is_null());
}

#[gpui_kit::test]
fn submit_shows_the_score_and_hides_the_hidden_cases(cx: &mut TestAppContext) {
    let Some(app) = open_code(cx, PARTIAL) else {
        return;
    };
    app.update(cx, |window, cx| window.click("submit", cx));
    wait_to_see(&app, cx, "PUNTUACIÓN");
    app.update(cx, |window, _| {
        assert!(shows(window, "75"));
        assert_eq!(window.find_all("hidden").len(), 2);
    });
}

#[gpui_kit::test]
fn the_keyboard_shortcuts_run_and_submit(cx: &mut TestAppContext) {
    let Some(app) = open_code(cx, PARTIAL) else {
        return;
    };
    // From the editor, where Enter with a modifier means something else.
    app.update(cx, |window, cx| window.click("code", cx));
    app.update(cx, |window, cx| window.press(RUN, cx));
    wait_for_runs(&app, cx, 1);
    app.update(cx, |window, cx| window.press(SUBMIT, cx));
    wait_for_runs(&app, cx, 2);
    let modes: Vec<_> = attempts(&app).iter().map(|a| a["mode"].clone()).collect();
    assert_eq!(modes, ["run", "submit"]);
    assert_eq!(
        fs::read_to_string(folder(app.home()).join("solution.ts")).unwrap(),
        PARTIAL,
        "the shortcut typed nothing"
    );
}

/// Waits in the solution itself, and says when it started.
fn slow(started: &Path, ms: u32, ended: &Path) -> String {
    format!(
        "import {{ writeFileSync }} from 'node:fs';
export function twoSum(nums: number[], target: number): number[] {{
  writeFileSync({started:?}, '');
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, {ms});
  writeFileSync({ended:?}, '');
  return [0, 1];
}}
"
    )
}

#[gpui_kit::test]
fn nothing_else_can_start_while_running(cx: &mut TestAppContext) {
    let files = tempfile::tempdir().unwrap();
    let (started, ended) = (files.path().join("started"), files.path().join("ended"));
    let Some(app) = open_code(cx, &slow(&started, 300, &ended)) else {
        return;
    };
    app.update(cx, |window, cx| {
        window.press(RUN, cx);
        window.press(RUN, cx);
    });
    app.wait_for(cx, |_, _| started.exists());
    app.update(cx, |window, _| {
        assert!(shows(window, "Ejecutando…"));
        assert!(disabled(window, "run") && disabled(window, "submit"));
        assert!(disabled(window, "language"));
    });
    wait_to_see(&app, cx, "CASOS VISIBLES");
    app.update(cx, |window, _| {
        assert!(!disabled(window, "submit") && !disabled(window, "language"));
    });
    wait_for_runs(&app, cx, 1);
    assert_eq!(attempts(&app).len(), 1);
}

/// The JDK of the tests does not exist, so a run ends at once with an error.
fn started_a_run(window: &Window) -> bool {
    window.try_find("run-error").is_some()
}

#[gpui_kit::test]
fn the_shortcuts_do_nothing_while_a_dialog_is_open(cx: &mut TestAppContext) {
    let app = open(cx);
    click(&app, cx, "generate-cases");
    app.update(cx, |window, cx| {
        assert!(window.has_active_dialog(cx));
        window.press(RUN, cx);
        window.press(SUBMIT, cx);
    });
    std::thread::sleep(Duration::from_millis(300));
    app.update(cx, |window, _| {
        assert!(!disabled(window, "run"));
        assert!(!started_a_run(window));
    });
}

/// Only on macOS: elsewhere Ctrl+Enter belongs to the shell.
#[cfg(unix)]
#[gpui_kit::test]
fn the_shortcut_in_the_terminal_follows_the_system(cx: &mut TestAppContext) {
    let app = open_with(cx, with_sh);
    click(&app, cx, "tab-terminal");
    app.wait_for(cx, |window, _| {
        let terminal = window.try_find("terminal");
        terminal.is_some_and(|terminal| terminal.focused() == Some(true))
    });
    app.update(cx, |window, cx| window.press(RUN, cx));
    if cfg!(target_os = "macos") {
        app.wait_for(cx, |window, _| started_a_run(window));
    } else {
        std::thread::sleep(Duration::from_millis(300));
        app.update(cx, |window, _| {
            assert_eq!(window.find("tab-terminal").selected(), Some(true));
            assert!(!started_a_run(window));
        });
    }
}

#[gpui_kit::test]
fn leaving_cancels_the_run(cx: &mut TestAppContext) {
    let files = tempfile::tempdir().unwrap();
    let (started, ended) = (files.path().join("started"), files.path().join("ended"));
    let Some(app) = open_code(cx, &slow(&started, 1500, &ended)) else {
        return;
    };
    app.update(cx, |window, cx| window.click("run", cx));
    app.wait_for(cx, |_, _| started.exists());
    app.update(cx, |window, cx| window.click("back", cx));
    app.wait_for(cx, |window, _| window.try_find("back").is_none());
    std::thread::sleep(Duration::from_millis(2000));
    assert!(!ended.exists(), "the program went on");
}

#[gpui_kit::test]
fn shows_the_compile_error(cx: &mut TestAppContext) {
    let Some(app) = open_code(cx, "export function twoSum( {") else {
        return;
    };
    app.update(cx, |window, cx| window.click("run", cx));
    app.wait_for(cx, |window, _| window.try_find("compile-error").is_some());
    app.update(cx, |window, _| {
        let output = window.find("compile-output");
        let output = output.value().or(output.label()).unwrap();
        assert!(output.contains("Unexpected token"), "{output}");
    });
}

#[gpui_kit::test]
fn a_run_that_cannot_start_says_why(cx: &mut TestAppContext) {
    // The configured JDK does not exist.
    let app = open(cx);
    app.update(cx, |window, cx| window.click("run", cx));
    app.wait_for(cx, |window, _| window.try_find("run-error").is_some());
    app.update(cx, |window, _| {
        assert_eq!(window.find("run-error").role(), Some(Role::Alert));
        assert!(!disabled(window, "run"));
    });
}

#[gpui_kit::test]
fn switching_language_back_and_forth_keeps_both_solutions(cx: &mut TestAppContext) {
    let app = open(cx);
    type_code(&app, cx, "// java edit");
    pick_language(&app, cx, "TypeScript");
    wait_to_see(&app, cx, "solution.ts");
    app.update(cx, |window, _| {
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("export function twoSum"));
    });
    app.wait_for(cx, |_, cx| {
        crate::backend::Backend::core(cx).config().language == Language::Typescript
    });
    // Undo cannot bring the other language back.
    app.update(cx, |window, cx| window.click("code", cx));
    app.update(cx, |window, cx| window.press(UNDO, cx));
    app.update(cx, |window, _| {
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("export function twoSum"));
    });
    pick_language(&app, cx, "Java");
    wait_to_see(&app, cx, "Solution.java");
    app.update(cx, |window, _| {
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("// java edit"));
    });
    let other = fs::read_to_string(folder(app.home()).join("solution.ts"));
    assert!(!other.unwrap_or_default().contains("// java edit"));
}

#[gpui_kit::test]
fn a_failed_save_blocks_leaving_and_switching_language(cx: &mut TestAppContext) {
    const NOTICE: &str =
        "Tus cambios todavía no se han guardado. Revisa el error e inténtalo de nuevo.";
    let app = open(cx);
    break_saving(&app);
    type_code(&app, cx, "// mio");
    app.update(cx, |window, cx| window.click("back", cx));
    wait_to_see(&app, cx, NOTICE);
    pick_language(&app, cx, "TypeScript");
    wait_to_see(&app, cx, NOTICE);
    app.wait_for(cx, |window, _| !disabled(window, "language"));
    app.update(cx, |window, _| {
        assert_eq!(window.find("title").label(), Some("Suma de dos"));
        assert!(shows(window, "Solution.java"));
        assert!(editor(window).unwrap().value().unwrap().contains("// mio"));
        let language = window.find("language");
        assert_eq!(language.value().or(language.label()), Some("Java"));
    });
}

#[gpui_kit::test]
fn leaving_at_once_saves_pending_code(cx: &mut TestAppContext) {
    let app = open(cx);
    type_code(&app, cx, "// inmediato");
    app.update(cx, |window, cx| window.click("back", cx));
    app.wait_for(cx, |window, _| window.try_find("nav-list").is_some());
    assert!(java(&app).contains("// inmediato"));
}

#[gpui_kit::test]
fn quitting_right_after_typing_saves_the_code(cx: &mut TestAppContext) {
    let app = open(cx);
    type_code(&app, cx, "// al salir");
    cx.update(|cx| cx.dispatch_action(&Quit));
    app.wait_for(cx, |_, _| java(&app).contains("// al salir"));
}

#[gpui_kit::test]
fn the_system_ending_the_app_saves_the_code(cx: &mut TestAppContext) {
    let app = open(cx);
    type_code(&app, cx, "// apagado");
    cx.quit();
    assert!(java(&app).contains("// apagado"));
}

#[gpui_kit::test]
fn quitting_with_a_failed_save_asks_first(cx: &mut TestAppContext) {
    let app = open(cx);
    break_saving(&app);
    type_code(&app, cx, "x");
    cx.update(|cx| cx.dispatch_action(&Quit));
    app.wait_for(cx, |window, _| window.try_find("quit-anyway").is_some());
    app.update(cx, |window, cx| window.click("quit-cancel", cx));
    app.update(cx, |window, cx| {
        assert!(!window.has_active_dialog(cx));
        assert_eq!(window.find("title").label(), Some("Suma de dos"));
    });
}

/// Whatever shell this machine uses.
#[cfg(unix)]
fn with_sh(home: &Path) {
    scenario(home);
    let config_folder = home.join("config");
    let mut config = load_or_create(&config_folder, home.into()).unwrap();
    config.appearance.shell = Some("/bin/sh".into());
    save(&config_folder, &config).unwrap();
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_terminal_tab_opens_a_shell_and_arrows_move_between_tabs(cx: &mut TestAppContext) {
    let app = open_with(cx, with_sh);
    app.update(cx, |window, cx| window.click("tab-terminal", cx));
    app.wait_for(cx, |window, _| {
        window
            .try_find("terminal")
            .is_some_and(|terminal| terminal.focused() == Some(true))
    });
    app.update(cx, |window, cx| {
        window.input("pwd", cx);
        window.press("enter", cx);
    });
    let on_screen = |window: &Window, text: &str| {
        let terminal = window.find("terminal");
        terminal.value().unwrap_or_default().contains(text)
    };
    app.wait_for(cx, |window, _| on_screen(window, "CodeArena/two-sum"));

    // The shell survives a visit to another tab.
    app.update(cx, |window, cx| window.click("tab-cases", cx));
    app.update(cx, |window, cx| window.press("left", cx));
    app.update(cx, |window, cx| {
        let tab = window.find("tab-terminal");
        assert_eq!((tab.selected(), tab.focused()), (Some(true), Some(true)));
        assert!(on_screen(window, "CodeArena/two-sum"));
        window.press("left", cx);
    });
    app.update(cx, |window, cx| {
        let tab = window.find("tab-history");
        assert_eq!((tab.selected(), tab.focused()), (Some(true), Some(true)));
        window.press("left", cx);
    });
    app.update(cx, |window, _| {
        let tab = window.find("tab-cases");
        assert_eq!((tab.selected(), tab.focused()), (Some(true), Some(true)));
    });
}

fn size(window: &Window, id: &'static str) -> Option<f64> {
    window.find(id).numeric_value()
}

#[gpui_kit::test]
fn the_panels_are_resized_and_remembered(cx: &mut TestAppContext) {
    let app = open(cx);
    app.update(cx, |window, cx| {
        assert_eq!(size(window, "statement-width"), Some(480.));
        assert_eq!(size(window, "panel-height"), Some(264.));
        let line = window.find("statement-width").bounds().center();
        window.drag(line, line + point(px(36.), px(0.)), cx);
    });
    // Focused by the mouse; then the keyboard.
    app.update(cx, |window, cx| {
        assert_eq!(size(window, "statement-width"), Some(516.));
        window.press("right", cx);
    });
    app.update(cx, |window, cx| {
        assert_eq!(size(window, "statement-width"), Some(540.));
        let line = window.find("panel-height").bounds().center();
        window.drag(line, line, cx);
    });
    app.update(cx, |window, cx| {
        assert_eq!(window.find("panel-height").focused(), Some(true));
        window.press("up", cx);
    });
    app.update(cx, |window, cx| {
        assert_eq!(size(window, "panel-height"), Some(288.));
        window.click("back", cx);
    });
    app.wait_for(cx, |window, _| window.try_find("nav-list").is_some());
    start(&app, None, cx);
    app.wait_for(cx, |window, _| window.try_find("run").is_some());
    app.update(cx, |window, _| {
        assert_eq!(size(window, "statement-width"), Some(540.));
        assert_eq!(size(window, "panel-height"), Some(288.));
    });
}

#[gpui_kit::test]
fn the_history_lists_the_runs_and_shows_the_one_chosen(cx: &mut TestAppContext) {
    let app = open_with(cx, with_attempts);
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    app.update(cx, |window, _| {
        let newest = attempt_label(window, 3);
        for text in ["#3 18 nov", "Enviar 4/4 100 02:05 / 10m Superado"] {
            assert!(newest.contains(text), "{newest}");
        }
        assert!(attempt_label(window, 2).ends_with("Sin límite Parcial"));
        assert!(attempt_label(window, 1).ends_with("Error"));
        let title = window.find("attempt-title");
        assert_eq!(title.label(), Some("Ejecución #3 · Enviar"));
        assert!(shows(
            window,
            "Resuelto en 02:05 de 10:00 (con tiempo límite)"
        ));
    });
    click_attempt(&app, 2, cx);
    app.update(cx, |window, _| {
        let title = window.find("attempt-title");
        assert_eq!(title.label(), Some("Ejecución #2 · Ejecutar"));
        for text in [
            "Intento sin límite de tiempo",
            "El caso 2 devuelve [0,0].",
            "Caso 1: superado",
            "Caso 2: fallido",
        ] {
            let found = window
                .elements()
                .iter()
                .any(|e| e.value() == Some(text) || e.label() == Some(text));
            assert!(found, "{text}");
        }
        for id in ["attempt-view", "attempt-restore"] {
            assert!(window.find(id).visible(), "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_new_run_appears_at_the_top_of_the_history(cx: &mut TestAppContext) {
    if node().is_none() {
        return;
    }
    let app = open_with(cx, |home| {
        with_attempts(home);
        typescript(home, PARTIAL);
    });
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    click_attempt(&app, 1, cx);
    app.update(cx, |window, cx| window.click("run", cx));
    wait_for_runs(&app, cx, 4);
    open_history(&app, cx);
    app.update(cx, |window, _| {
        assert!(attempt_label(window, 4).starts_with("#4 Hoy"));
        let title = window.find("attempt-title");
        assert_eq!(title.label(), Some("Ejecución #4 · Ejecutar"));
    });
}

#[gpui_kit::test]
fn an_exercise_without_runs_shows_the_empty_state(cx: &mut TestAppContext) {
    let app = open(cx);
    open_history(&app, cx);
    wait_to_see(&app, cx, "Todavía no hay ejecuciones de este ejercicio.");
}

#[gpui_kit::test]
fn warns_when_the_history_fails_to_load_without_breaking_the_rest(cx: &mut TestAppContext) {
    let app = open_with(cx, |home| {
        scenario(home);
        // A broken file is set aside, which needs to rename it; a folder of
        // that name inside a missing one cannot be read at all.
        fs::create_dir_all(home.join("data")).unwrap();
        fs::write(home.join("data/attempts.json"), ATTEMPTS).unwrap();
    });
    wait_for_runs(&app, cx, 3);
    // The exercise disappears from under the app.
    fs::remove_dir_all(folder(app.home())).unwrap();
    app.update(cx, |window, cx| window.click("run", cx));
    open_history(&app, cx);
    app.wait_for(cx, |window, cx| {
        if window.try_find("tab-history").unwrap().selected() != Some(true) {
            window.click("tab-history", cx);
        }
        window.try_find("history-error").is_some()
    });
    app.update(cx, |window, cx| {
        let error = window.find("history-error");
        assert_eq!(error.role(), Some(Role::Alert));
        let text = error.label().unwrap();
        assert!(text.starts_with("No se pudo cargar el historial: "));
        window.click("tab-cases", cx);
    });
    app.update(cx, |window, _| assert!(!disabled(window, "run")));
}

#[gpui_kit::test]
fn viewing_the_code_of_a_run_leaves_the_editor_untouched(cx: &mut TestAppContext) {
    let app = open_with(cx, with_attempts);
    // Repeated identities only panic with a screen reader on.
    let handle = app.update(cx, |window, _| window.window_handle());
    VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    wait_for_runs(&app, cx, 3);
    type_code(&app, cx, "// mio");
    open_history(&app, cx);
    click_attempt(&app, 2, cx);
    app.update(cx, |window, cx| window.click("attempt-view", cx));
    app.update(cx, |window, cx| {
        let code = window.find("past-code");
        assert_eq!(code.label(), Some("Código de la ejecución #2"));
        assert_eq!(code.value(), Some("class Solution {}"));
        assert!(shows(window, "Solo lectura"));
        assert!(shows(window, "1/2 casos · Parcial"));
        assert_eq!(window.find("view-close").focused(), Some(true));
        assert!(editor(window).is_none());
        window.click("view-close", cx);
    });
    app.update(cx, |window, _| {
        assert!(window.try_find("past-code").is_none());
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("// mio"));
        assert_eq!(code.focused(), Some(true));
    });
}

#[gpui_kit::test]
fn restoring_replaces_the_code_in_a_single_undoable_step(cx: &mut TestAppContext) {
    let app = open_with(cx, with_attempts);
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    click_attempt(&app, 2, cx);
    app.update(cx, |window, cx| window.click("attempt-restore", cx));
    app.update(cx, |window, _| {
        let code = editor(window).unwrap();
        assert_eq!(code.value(), Some("class Solution {}"));
        assert_eq!(code.focused(), Some(true));
    });
    let_it_save(cx);
    app.wait_for(cx, |_, _| java(&app) == "class Solution {}");

    app.update(cx, |window, cx| window.press(UNDO, cx));
    app.update(cx, |window, _| {
        let code = editor(window).unwrap();
        assert!(code.value().unwrap().contains("int[] twoSum"));
    });
    let_it_save(cx);
    app.wait_for(cx, |_, _| java(&app).contains("twoSum"));
}

#[gpui_kit::test]
fn restoring_from_the_read_only_banner_leaves_the_view(cx: &mut TestAppContext) {
    let app = open_with(cx, with_attempts);
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    app.update(cx, |window, cx| window.click("attempt-view", cx));
    app.update(cx, |window, cx| window.click("view-restore", cx));
    app.update(cx, |window, _| {
        assert!(window.try_find("view-close").is_none());
        let code = editor(window).unwrap();
        assert_eq!(code.value(), Some("class Solution { int x; }"));
    });
}

#[gpui_kit::test]
fn does_not_restore_code_of_another_language(cx: &mut TestAppContext) {
    let app = open_with(cx, |home| {
        scenario(home);
        fs::create_dir_all(home.join("data")).unwrap();
        let attempts = ATTEMPTS.replace("\"java\"", "\"typescript\"");
        fs::write(home.join("data/attempts.json"), attempts).unwrap();
    });
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    app.update(cx, |window, cx| {
        assert!(disabled(window, "attempt-restore"));
        assert!(window.try_find("attempt-language").is_some());
        window.click("attempt-view", cx);
    });
    app.update(cx, |window, _| {
        assert!(shows(window, "solution.ts"));
        assert!(disabled(window, "view-restore"));
    });
}

#[gpui_kit::test]
fn shows_the_error_when_the_exercise_cannot_be_opened(cx: &mut TestAppContext) {
    let app = open_app_with(cx, scenario);
    app.wait_for(cx, |window, _| !window.find_all("open").is_empty());
    fs::write(folder(app.home()).join("exercise.yaml"), "title: [").unwrap();
    start(&app, None, cx);
    app.wait_for(cx, |window, _| {
        window
            .try_find("exercise-message")
            .is_some_and(|message| message.role() == Some(Role::Alert))
    });
    app.update(cx, |window, cx| {
        let message = window.find("exercise-message");
        let text = message.label().unwrap();
        assert!(text.starts_with("No se pudo abrir el ejercicio: "));
        window.click("back", cx);
    });
    app.wait_for(cx, |window, _| window.try_find("nav-list").is_some());
}

/// Ten minutes on the clock.
fn open_timed(cx: &mut TestAppContext, code: &str) -> Option<TestApp> {
    node()?;
    let app = open_app_with(cx, |home| {
        scenario(home);
        typescript(home, code);
    });
    start(&app, Some("mode-timed"), cx);
    app.wait_for(cx, |window, _| window.try_find("timer").is_some());
    Some(app)
}

fn timer(window: &Window) -> (String, bool) {
    let timer = window.find("timer");
    let urgent = timer.description() == Some("Queda poco tiempo");
    (timer.label().unwrap().to_string(), urgent)
}

fn pass(cx: &mut TestAppContext, seconds: u64) {
    cx.executor().advance_clock(Duration::from_secs(seconds));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_countdown_goes_down_and_turns_urgent_in_the_last_5_minutes(cx: &mut TestAppContext) {
    let Some(app) = open_timed(cx, PARTIAL) else {
        return;
    };
    let seen = |cx: &mut TestAppContext| app.update(cx, |window, _| timer(window));
    // What it shows can be one tick old.
    let shown = |text: &str, times: [&str; 2]| {
        let times = times.map(|time| format!("Tiempo restante: {time}"));
        assert!(times.iter().any(|time| time == text), "{text}");
    };
    assert_eq!(seen(cx), ("Tiempo restante: 10:00".into(), false));
    pass(cx, 270);
    let (text, urgent) = seen(cx);
    shown(&text, ["05:30", "05:31"]);
    assert!(!urgent);
    pass(cx, 31);
    let (text, urgent) = seen(cx);
    shown(&text, ["05:00", "04:59"]);
    assert!(urgent);
}

#[gpui_kit::test]
fn a_timed_run_records_the_time_used(cx: &mut TestAppContext) {
    let Some(app) = open_timed(cx, PARTIAL) else {
        return;
    };
    pass(cx, 90);
    app.update(cx, |window, cx| window.click("run", cx));
    wait_for_runs(&app, cx, 1);
    let attempt = &attempts(&app)[0];
    assert_eq!(attempt["timeLimitSec"], 600);
    let used = attempt["timeUsedSec"].as_u64().unwrap();
    assert!((90..=91).contains(&used), "{used}");
}

#[gpui_kit::test]
fn when_time_runs_out_it_submits_the_latest_version_once(cx: &mut TestAppContext) {
    let Some(app) = open_timed(cx, PARTIAL) else {
        return;
    };
    pass(cx, 599);
    type_code(&app, cx, "// ultima");
    pass(cx, 2);
    wait_for_runs(&app, cx, 1);
    pass(cx, 5);
    app.update(cx, |window, cx| {
        assert_eq!(timer(window).0, "Tiempo agotado");
        assert!(shows(
            window,
            "Se acabó el tiempo: se envió tu última versión."
        ));
        assert!(disabled(window, "run") && disabled(window, "submit"));
        window.press(RUN, cx);
    });
    app.update(cx, |window, _| assert!(!shows(window, "Ejecutando…")));
    let attempts = attempts(&app);
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["mode"], "submit");
    assert_eq!(attempts[0]["timeUsedSec"], 600);
    assert!(attempts[0]["code"].as_str().unwrap().contains("// ultima"));
}

#[gpui_kit::test]
fn if_a_run_is_in_progress_it_submits_when_that_run_ends(cx: &mut TestAppContext) {
    let files = tempfile::tempdir().unwrap();
    let (started, ended) = (files.path().join("started"), files.path().join("ended"));
    let Some(app) = open_timed(cx, &slow(&started, 400, &ended)) else {
        return;
    };
    pass(cx, 570);
    app.update(cx, |window, cx| window.click("run", cx));
    app.wait_for(cx, |_, _| started.exists());
    pass(cx, 31);
    app.update(cx, |window, _| {
        assert_eq!(timer(window).0, "Tiempo agotado");
        assert!(shows(window, "Ejecutando…"));
    });
    assert_eq!(attempts(&app).len(), 0);
    wait_for_runs(&app, cx, 2);
    let modes: Vec<_> = attempts(&app).iter().map(|a| a["mode"].clone()).collect();
    assert_eq!(modes, ["run", "submit"]);
}

#[gpui_kit::test]
fn the_buttons_of_the_history_fit_in_the_smallest_window(cx: &mut TestAppContext) {
    let app = open_with(cx, with_attempts);
    wait_for_runs(&app, cx, 3);
    open_history(&app, cx);
    click_attempt(&app, 2, cx);
    let handle = app.update(cx, |window, _| window.window_handle());
    cx.simulate_window_resize(handle, gpui_kit::size(px(900.), px(600.)));
    app.update(cx, |_, _| {});
    app.update(cx, |window, _| {
        for id in ["attempt-view", "attempt-restore"] {
            let bounds = window.find(id).bounds();
            assert!(
                bounds.right() <= px(900.) && bounds.bottom() <= px(600.),
                "{id}: {bounds:?} {:?}",
                window.viewport_size()
            );
        }
        let pill = window.within(("attempt", 2usize)).find("pill").bounds();
        // The detail takes the last 380 px.
        assert!(pill.right() <= px(520.), "{pill:?}");
    });
}

/// The app on the exercise, with an AI that gives `answers`.
fn open_with_ai(cx: &mut TestAppContext, answers: Vec<Answer>) -> Option<(TestApp, FakeAi)> {
    node()?;
    let ai = FakeAi::start(answers);
    let app = open_with(cx, |home| {
        scenario(home);
        typescript(home, PARTIAL);
        ai.configure(home);
    });
    Some((app, ai))
}

/// Two inputs that the reference solves.
fn cases_answer() -> Answer {
    Answer::Text(
        serde_json::json!({
            "inputs": ["[[1, 4], 5]", "[[5, 5], 10]"],
            "reference": "export function twoSum(nums: number[], target: number): number[] {\n  return [0, 1];\n}\n",
        })
        .to_string(),
    )
}

fn open_cases(app: &TestApp, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| window.click("generate-cases", cx));
    app.update(cx, |window, _| {
        assert_eq!(
            window.find("cases-dialog").label(),
            Some("Generar casos con IA")
        );
    });
}

fn click(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.update(cx, |window, cx| window.click(id, cx));
}

fn wait_for(app: &TestApp, cx: &mut TestAppContext, id: &'static str) {
    app.wait_for(cx, |window, _| window.try_find(id).is_some());
}

/// Escape closes the dialog, which had the focus.
fn escape_closes(app: &TestApp, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| {
        assert_eq!(window.find("cases-dialog").focused(), Some(true));
        window.press("escape", cx);
    });
    app.wait_for(cx, |window, cx| {
        !window.has_active_dialog(cx) && window.try_find("cases-dialog").is_none()
    });
}

#[gpui_kit::test]
fn generating_cases_rejects_counts_outside_1_to_20(cx: &mut TestAppContext) {
    let Some((app, ai)) = open_with_ai(cx, vec![]) else {
        return;
    };
    open_cases(&app, cx);
    for value in ["0", "21", ""] {
        app.update(cx, |window, cx| {
            window.click("cases-count", cx);
            let all = if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            };
            window.press(all, cx);
            window.press("backspace", cx);
            if !value.is_empty() {
                window.input(value, cx);
            }
        });
        app.update(cx, |window, cx| {
            assert!(disabled(window, "cases-generate"), "{value:?}");
            window.press("enter", cx);
        });
    }
    app.update(cx, |window, _| {
        assert!(
            window.try_find("cases-generate").is_some(),
            "still the form"
        );
    });
    assert_eq!(ai.requests(), 0);
}

#[gpui_kit::test]
fn adds_only_the_chosen_cases(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_with_ai(cx, vec![cases_answer()]) else {
        return;
    };
    click(&app, cx, "run");
    wait_to_see(&app, cx, "CASOS VISIBLES");
    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_for(&app, cx, "cases-add");
    app.update(cx, |window, cx| {
        assert_eq!(window.find("cases-add").label(), Some("Añadir 2 casos"));
        window.click(("pick", 0usize), cx);
    });
    app.update(cx, |window, cx| {
        assert_eq!(window.find("cases-add").label(), Some("Añadir 1 caso"));
        window.click("cases-add", cx);
    });
    app.wait_for(cx, |window, cx| !window.has_active_dialog(cx));
    // The last results did not include them.
    wait_to_see(
        &app,
        cx,
        "Pulsa Ejecutar para probar tu solución con los casos visibles.",
    );
    let text = fs::read_to_string(folder(app.home()).join("exercise.yaml")).unwrap();
    let exercise = codearena_core::exercises::model::parse(&text).unwrap();
    assert_eq!(exercise.cases.len(), 5);
    let added = exercise.cases.last().unwrap();
    assert_eq!(
        serde_json::json!(added.input),
        serde_json::json!([[5, 5], 10])
    );
    assert_eq!(added.expected, serde_json::json!([0, 1]));
}

#[gpui_kit::test]
fn escape_closes_the_cases_dialog_in_every_phase(cx: &mut TestAppContext) {
    let answers = vec![Answer::Hold("{"), Answer::Fail, cases_answer()];
    let Some((app, ai)) = open_with_ai(cx, answers) else {
        return;
    };
    open_cases(&app, cx);
    escape_closes(&app, cx);

    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_to_see(&app, cx, "{");
    escape_closes(&app, cx);
    ai.wait_for_hang_up();

    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_for(&app, cx, "generation-error");
    escape_closes(&app, cx);

    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_for(&app, cx, "cases-add");
    escape_closes(&app, cx);
    let text = fs::read_to_string(folder(app.home()).join("exercise.yaml")).unwrap();
    assert_eq!(text, EXERCISE, "nothing was added");
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_cases_dialog(cx: &mut TestAppContext) {
    let Some((app, _ai)) = open_with_ai(cx, vec![cases_answer()]) else {
        return;
    };
    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_for(&app, cx, "cases-add");
    fs::remove_file(folder(app.home()).join("exercise.yaml")).unwrap();
    click(&app, cx, "cases-add");
    wait_for(&app, cx, "generation-error");
    app.update(cx, |window, _| assert!(!disabled(window, "cases-add")));
}

#[gpui_kit::test]
fn cancelling_the_cases_returns_to_the_form(cx: &mut TestAppContext) {
    let Some((app, ai)) = open_with_ai(cx, vec![Answer::Hold("{")]) else {
        return;
    };
    open_cases(&app, cx);
    click(&app, cx, "cases-generate");
    wait_to_see(&app, cx, "{");
    click(&app, cx, "generation-cancel");
    wait_for(&app, cx, "cases-count");
    ai.wait_for_hang_up();
}

#[gpui_kit::test]
fn the_cases_dialog_leads_to_the_settings_and_back(cx: &mut TestAppContext) {
    let app = open(cx);
    open_cases(&app, cx);
    wait_for(&app, cx, "provider-settings");
    click(&app, cx, "provider-settings");
    wait_for(&app, cx, "ai-key");
    app.update(cx, |_, cx| {
        let core = crate::backend::Backend::core(cx).clone();
        let provider = codearena_core::ai::settings::Provider::Anthropic;
        crate::backend::Backend::block(cx, |_| async move {
            core.set_ai_key(provider, "sk-test".into()).await.unwrap();
        });
    });
    app.update(cx, |window, cx| window.press("escape", cx));
    app.wait_for(cx, |window, _| {
        window.try_find("ai-key").is_none()
            && window.try_find("cases-dialog").is_some()
            && window.try_find("provider-settings").is_none()
    });
}
