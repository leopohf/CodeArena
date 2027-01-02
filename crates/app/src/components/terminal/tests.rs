//! With a real `/bin/sh` on a real `Core`.

use std::process::{Command, Stdio};
use std::sync::Arc;

use codearena_core::config::{load_or_create, save};
use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    point, px, size, App, AppContext as _, ClipboardItem, EntityInputHandler as _, TestAppContext,
    VisualTestContext, Window,
};
use tokio::sync::mpsc::unbounded_channel;

use super::grid::{Frame, Metrics};
use super::shell::{GridSize, Shell, Signal};
use super::{Target, TerminalView};
use crate::backend::Backend;
use crate::logic::terminal_theme::palette;
use crate::testing::{open_app_with, TestApp};
use crate::theme::tokens;

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-shift-c"
};
const PASTE: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-shift-v"
};

/// The app with `/bin/sh` as shell, whatever this machine uses.
fn app(cx: &mut TestAppContext) -> TestApp {
    open_app_with(cx, |home| {
        let folder = home.join("config");
        let mut config = load_or_create(&folder, home.into()).unwrap();
        config.appearance.shell = Some("/bin/sh".into());
        save(&folder, &config).unwrap();
    })
}

/// Opens an exercise and waits for its shell.
fn open(cx: &mut TestAppContext) -> TestApp {
    let app = app(cx);
    open_terminal(&app, cx);
    app.wait_for(cx, |window, _| {
        // With its prompt: what is typed before it would mix with the output.
        window.try_find("shell").is_some() && focused(window) && !screen(window).trim().is_empty()
    });
    app
}

fn open_exercise(app: &TestApp, cx: &mut TestAppContext) {
    app.wait_for(cx, |window, _| !window.find_all("open").is_empty());
    app.update(cx, |window, cx| {
        let first = window.find_all("open")[0].bounds().center();
        window.drag(first, first, cx);
    });
    app.update(cx, |window, cx| window.click("start-confirm", cx));
    app.wait_for(cx, |window, _| window.try_find("tab-terminal").is_some());
}

fn open_terminal(app: &TestApp, cx: &mut TestAppContext) {
    open_exercise(app, cx);
    app.update(cx, |window, cx| window.click("tab-terminal", cx));
}

fn focused(window: &Window) -> bool {
    window.find("terminal").focused() == Some(true)
}

fn screen(window: &Window) -> String {
    window.find("terminal").value().unwrap_or_default().into()
}

fn wait_for_text(app: &TestApp, cx: &mut TestAppContext, text: &str) {
    app.wait_for(cx, |window, _| screen(window).contains(text));
}

fn run(app: &TestApp, cx: &mut TestAppContext, command: &str) {
    app.update(cx, |window, cx| {
        window.input(command, cx);
        window.press("enter", cx);
    });
}

#[gpui_kit::test]
fn draws_and_acknowledges_the_output(cx: &mut TestAppContext) {
    let app = open(cx);
    // Five times what `Core` lets through without an acknowledgement.
    run(
        &app,
        cx,
        "head -c 5000000 /dev/zero | tr '\\0' x; echo; echo fin-$((1+1))",
    );
    wait_for_text(&app, cx, "fin-2");
}

#[gpui_kit::test]
fn sends_what_is_typed(cx: &mut TestAppContext) {
    let app = open(cx);
    run(&app, cx, "echo [$((20+3))] ñandú");
    wait_for_text(&app, cx, "[23] ñandú");
}

#[gpui_kit::test]
fn starts_in_the_folder_of_the_exercise(cx: &mut TestAppContext) {
    let app = open(cx);
    app.update(cx, |window, _| {
        assert!(window.find("folder").bounds().size.width > px(0.));
    });
    run(&app, cx, "ls");
    wait_for_text(&app, cx, "exercise.yaml");
}

#[gpui_kit::test]
fn restarts_after_the_shell_ends(cx: &mut TestAppContext) {
    let app = open(cx);
    app.update(cx, |window, _| {
        assert!(window.try_find("terminal-restart").is_none());
    });
    run(&app, cx, "exit");
    wait_for_text(&app, cx, "[El proceso terminó]");
    app.update(cx, |window, cx| window.click("terminal-restart", cx));
    app.wait_for(cx, |window, _| {
        window.try_find("terminal-restart").is_none() && focused(window)
    });
    run(&app, cx, "echo otra-$((1+1))");
    wait_for_text(&app, cx, "otra-2");
}

#[gpui_kit::test]
fn kills_the_shell_on_leaving(cx: &mut TestAppContext) {
    let app = open(cx);
    run(&app, cx, "echo pid-$$-");
    let mut pid = None;
    app.wait_for(cx, |window, _| {
        pid = screen(window)
            .lines()
            .find_map(|line| line.strip_prefix("pid-")?.strip_suffix('-')?.parse().ok());
        pid.is_some()
    });
    let pid: u32 = pid.unwrap();
    let alive = || {
        let mut kill = Command::new("kill");
        kill.args(["-0", &pid.to_string()]).stderr(Stdio::null());
        kill.status().unwrap().success()
    };
    assert!(alive());
    app.update(cx, |window, cx| window.click("back", cx));
    app.wait_for(cx, |_, _| !alive());
}

/// The view goes away before `Core` gives the shell its number.
#[gpui_kit::test]
fn kills_a_shell_that_was_still_starting(cx: &mut TestAppContext) {
    let app = app(cx);
    let (sender, mut signals) = unbounded_channel();
    let size = GridSize { cols: 80, rows: 24 };
    let core = app.update(cx, |_, cx| Backend::core(cx).clone());
    let shell = Arc::new(Shell::new(core, size, sender));
    shell.close();
    shell
        .start(&Target::Exercise("two-sum".into()), size)
        .unwrap();
    app.wait_for(cx, |_, _| {
        matches!(signals.try_recv(), Ok(Signal::Exited(_)))
    });
}

#[gpui_kit::test]
fn tells_the_shell_its_new_size(cx: &mut TestAppContext) {
    let app = open(cx);
    let handle = app.update(cx, |window, _| window.window_handle());
    let mut sizes = Vec::new();
    for width in [1280., 900.] {
        VisualTestContext::from_window(handle, cx).simulate_resize(size(px(width), px(800.)));
        app.update(cx, |_, _| {});
        cx.executor().advance_clock(super::RESIZE_DELAY);
        run(&app, cx, "clear; echo \"<$(stty size)>\"");
        app.wait_for(cx, |window, _| {
            let text = screen(window);
            let size = text
                .lines()
                .find_map(|l| l.strip_prefix('<')?.strip_suffix('>'));
            let Some(size) = size.filter(|size| sizes.last() != Some(&size.to_string())) else {
                return false;
            };
            sizes.push(size.to_string());
            true
        });
    }
    let columns = |size: &str| size.split(' ').nth(1).unwrap().parse::<u32>().unwrap();
    assert!(columns(&sizes[0]) > columns(&sizes[1]), "{sizes:?}");
}

#[gpui_kit::test]
fn composed_text_reaches_the_shell_once(cx: &mut TestAppContext) {
    let app = app(cx);
    let (handle, view) = app.update(cx, |window, cx| {
        let target = Target::Exercise("two-sum".into());
        let view =
            gpui_kit::AppContext::new(cx, |cx| TerminalView::new(target, |_, _, _| {}, window, cx));
        (window.window_handle(), view)
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let size = GridSize { cols: 80, rows: 24 };
            view.fit(size, window, cx);
        });
    })
    .unwrap();
    // What is typed before the prompt would end up on the line of the output.
    app.wait_for(cx, |_, cx| !view.read(cx).text().trim().is_empty());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.replace_text_in_range(None, "echo [", window, cx);
            view.replace_and_mark_text_in_range(None, "´", None, window, cx);
            assert_eq!(view.marked_text_range(window, cx), Some(0..1));
            view.replace_text_in_range(None, "á", window, cx);
            assert_eq!(view.marked_text_range(window, cx), None);
            view.replace_text_in_range(None, "]", window, cx);
            view.send("\r", cx);
        });
    })
    .unwrap();
    app.wait_for(cx, |_, cx| {
        let text = view.read(cx).text();
        assert!(!text.contains('´'), "{text}");
        text.lines().any(|line| line == "[á]")
    });
}

#[gpui_kit::test]
fn selecting_copies_the_text(cx: &mut TestAppContext) {
    let app = open(cx);
    run(&app, cx, "clear; echo uno dos tres");
    app.wait_for(cx, |window, _| screen(window).starts_with("uno dos tres\n"));
    app.update(cx, |window, cx| {
        let size = Theme::global(cx).mono_font_size - px(1.);
        let family = Theme::global(cx).mono_font_family.clone();
        let cell = Metrics::new(family, size, window).cell;
        // The padding of the grid, then the cells of "dos" in the first line.
        let corner = window.find("terminal").bounds().origin + point(px(12.), px(6.));
        let at = |column: f32| corner + point(cell.width * column, cell.height / 2.);
        window.drag(at(4.1), at(6.9), cx);
        window.press(COPY, cx);
    });
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("dos"));
}

#[gpui_kit::test]
fn a_long_paste_arrives_whole(cx: &mut TestAppContext) {
    let app = open(cx);
    // Without line editing, which limits the length of a line.
    run(
        &app,
        cx,
        "stty -icanon -echo; echo listo; head -c 150000 | wc -c; stty sane",
    );
    app.wait_for(cx, |window, _| {
        screen(window).lines().any(|line| line == "listo")
    });
    cx.write_to_clipboard(ClipboardItem::new_string("x".repeat(150_000)));
    app.update(cx, |window, cx| window.press(PASTE, cx));
    wait_for_text(&app, cx, " 150000");
}

#[gpui_kit::test]
fn tab_and_escape_belong_to_the_program(cx: &mut TestAppContext) {
    let app = open(cx);
    run(&app, cx, "stty -icanon -echo; echo listo; cat -vt");
    app.wait_for(cx, |window, _| {
        screen(window).lines().any(|line| line == "listo")
    });
    app.update(cx, |window, cx| {
        for key in ["tab", "escape", "shift-tab"] {
            window.press(key, cx);
        }
        assert!(focused(window));
    });
    wait_for_text(&app, cx, "^I^[^[[Z");
}

#[gpui_kit::test]
fn a_program_can_read_the_mouse(cx: &mut TestAppContext) {
    let app = open(cx);
    run(
        &app,
        cx,
        "stty -icanon -echo; printf '\\033[?1000h\\033[?1006h'; echo listo; cat -v",
    );
    app.wait_for(cx, |window, _| {
        screen(window).lines().any(|line| line == "listo")
    });
    app.update(cx, |window, cx| {
        let corner = window.find("terminal").bounds().origin + point(px(14.), px(8.));
        window.drag(corner, corner, cx);
    });
    wait_for_text(&app, cx, "^[[<0;1;1M^[[<0;1;1m");
}

#[gpui_kit::test]
fn says_why_it_could_not_start(cx: &mut TestAppContext) {
    let app = app(cx);
    open_exercise(&app, cx);
    std::fs::remove_dir_all(app.home().join("Documents/CodeArena")).unwrap();
    app.update(cx, |window, cx| window.click("tab-terminal", cx));
    app.wait_for(cx, |window, _| {
        window.try_find("terminal-error").is_some() && window.try_find("terminal-restart").is_some()
    });
}

#[gpui_kit::test]
fn wide_characters_take_two_cells(cx: &mut TestAppContext) {
    let app = app(cx);
    app.update(cx, |window: &mut Window, cx: &mut App| {
        let (sender, _signals) = unbounded_channel();
        let size = GridSize { cols: 20, rows: 2 };
        let shell = Shell::new(Backend::core(cx).clone(), size, sender);
        shell.screen.lock().feed("a日b e\u{301}z".as_bytes());
        let metrics = Metrics::new("Menlo".into(), px(13.), window);
        let screen = shell.screen.lock();
        let frame = Frame::new(&screen.term, metrics, &palette(&tokens(cx)), true);
        assert_eq!(
            frame.pieces(),
            [(0, "a"), (1, "日"), (3, "b"), (5, "e\u{301}"), (6, "z")]
        );
    });
}
