//! The integrated terminal: a shell in an exercise's folder, or one of the
//! environment scripts.

mod grid;
mod keys;
mod shell;
#[cfg(all(test, unix))]
mod tests;

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Point as GridPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{viewport_to_point, TermMode};
use codearena_core::environment::scripts::{self, Script};
use gpui_kit::component::label::Label;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tokio::sync::mpsc::unbounded_channel;

use self::grid::{numbered, rgb_of, Frame, Metrics};
use self::shell::{GridSize, Shell, Signal};
use crate::backend::Backend;
use crate::components::button::button;
use crate::logic::terminal_theme::palette;
use crate::theme::tokens;

/// Keys are bound differently while the terminal has the focus (shortcuts.rs).
pub const KEY_CONTEXT: &str = "Terminal";

/// How long the size must stay the same before the shell hears about it.
const RESIZE_DELAY: Duration = Duration::from_millis(50);

#[derive(Clone)]
pub enum Target {
    Exercise(String),
    Script {
        script: Script,
        tool: scripts::Target,
    },
}

type OnExit = Rc<dyn Fn(Option<u32>, &mut Window, &mut App)>;

pub struct TerminalView {
    target: Target,
    on_exit: OnExit,
    shell: Arc<Shell>,
    /// Name and folder of the running shell.
    title: Option<(SharedString, SharedString)>,
    error: Option<SharedString>,
    exited: bool,
    focus: FocusHandle,
    size: GridSize,
    /// The size of the last frame, which `size` follows after a pause.
    wanted: Option<GridSize>,
    /// Where the grid was last drawn, to turn mouse positions into cells.
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    /// Text an input method or a dead key is still composing.
    composing: String,
    /// Wheel movement smaller than a line, kept for the next event.
    wheel: f32,
    /// The button a program that reads the mouse was told about.
    reported: Option<u8>,
    _signals: Task<()>,
    resizing: Task<()>,
    starting: Task<()>,
}

impl Drop for TerminalView {
    fn drop(&mut self) {
        self.shell.close();
    }
}

impl TerminalView {
    /// The shell starts with the first frame, when its size is known.
    /// `on_exit` is called each time it ends, or if it cannot start.
    pub fn new(
        target: Target,
        on_exit: impl Fn(Option<u32>, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let size = GridSize { cols: 80, rows: 24 };
        let (sender, mut signals) = unbounded_channel();
        Self {
            target,
            on_exit: Rc::new(on_exit),
            shell: Arc::new(Shell::new(Backend::core(cx).clone(), size, sender)),
            title: None,
            error: None,
            exited: false,
            focus: cx.focus_handle(),
            size,
            wanted: None,
            origin: Point::default(),
            cell: gpui_kit::size(px(8.), px(16.)),
            composing: String::new(),
            wheel: 0.,
            reported: None,
            _signals: cx.spawn_in(window, async move |view, cx| {
                while let Some(signal) = signals.recv().await {
                    let attended =
                        view.update_in(cx, |view, window, cx| view.attend(signal, window, cx));
                    if attended.is_err() {
                        break;
                    }
                }
            }),
            resizing: Task::ready(()),
            starting: Task::ready(()),
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.exited = false;
        self.error = None;
        cx.notify();
        let (shell, target, size) = (self.shell.clone(), self.target.clone(), self.size);
        let started = Backend::call(cx, move |_| async move { shell.start(&target, size) });
        self.starting = cx.spawn_in(window, async move |view, cx| {
            let started = started.await;
            _ = view.update_in(cx, |view, window, cx| {
                match started {
                    Ok(info) => {
                        view.title = Some((info.shell.into(), info.cwd.into()));
                        // The panel may have changed size while it was starting.
                        if view.size != size {
                            view.shell.resize(view.size);
                        }
                        view.focus.focus(window, cx);
                    }
                    Err(e) => {
                        view.error = Some(format!("No se pudo abrir la terminal: {e}").into());
                        // Nothing is running: whoever waits for the end must
                        // not wait forever.
                        (view.on_exit.clone())(None, window, cx);
                    }
                }
                cx.notify();
            });
        });
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shell.screen.lock().feed(b"\r\n");
        self.start(window, cx);
    }

    fn attend(&mut self, signal: Signal, window: &mut Window, cx: &mut Context<Self>) {
        match signal {
            Signal::Changed => {
                self.shell.attend();
                if let Some(until) = self.shell.screen.lock().paused_until() {
                    self.resume_at(until, cx);
                }
                cx.notify();
            }
            Signal::Reply(text) => self.shell.write(&text),
            Signal::Colour(index, answer) => {
                let colour = numbered(index, &palette(&tokens(cx)));
                self.shell.write(&answer(rgb_of(colour)));
            }
            Signal::Exited(code) => {
                self.exited = true;
                let ending = match (&self.target, code) {
                    (Target::Script { .. }, Some(code)) => {
                        format!("[El proceso terminó con código {code}]")
                    }
                    _ => "[El proceso terminó]".into(),
                };
                let text = format!("\r\n\x1b[2m{ending}\x1b[0m\r\n");
                self.shell.screen.lock().feed(text.as_bytes());
                (self.on_exit.clone())(code, window, cx);
                cx.notify();
            }
        }
    }

    /// A program can pause the drawing while it prepares a frame; if it never
    /// resumes it, the terminal does.
    fn resume_at(&self, until: Instant, cx: &mut Context<Self>) {
        let wait = until.saturating_duration_since(Instant::now());
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(wait).await;
            _ = view.update(cx, |view, cx| {
                let mut screen = view.shell.screen.lock();
                if screen.paused_until().is_some_and(|t| t <= Instant::now()) {
                    screen.resume();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Called with the size of each frame.
    fn fit(&mut self, wanted: GridSize, window: &mut Window, cx: &mut Context<Self>) {
        if self.wanted.is_none() {
            self.wanted = Some(wanted);
            self.size = wanted;
            self.shell.resize(wanted);
            cx.defer_in(window, |view, window, cx| view.start(window, cx));
        } else if self.wanted != Some(wanted) {
            self.wanted = Some(wanted);
            self.resizing = cx.spawn(async move |view, cx| {
                cx.background_executor().timer(RESIZE_DELAY).await;
                _ = view.update(cx, |view, cx| {
                    view.size = wanted;
                    view.shell.resize(wanted);
                    cx.notify();
                });
            });
        }
    }

    fn mode(&self) -> TermMode {
        *self.shell.screen.lock().term.mode()
    }

    /// What the student types goes to the shell, back at the last line.
    fn send(&mut self, text: &str, cx: &mut Context<Self>) {
        {
            let term = &mut self.shell.screen.lock().term;
            term.selection = None;
            term.scroll_display(Scroll::Bottom);
        }
        self.shell.write(text);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let m = key.modifiers;
        let clipboard = if cfg!(target_os = "macos") {
            m.platform && !m.control && !m.alt
        } else {
            m.control && m.shift && !m.alt
        };
        match key.key.as_str() {
            "c" if clipboard => self.copy(cx),
            "v" if clipboard => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
                    self.send(&keys::paste(&text, bracketed), cx);
                }
            }
            _ if m.platform => return,
            _ => {
                let app_cursor = self.mode().contains(TermMode::APP_CURSOR);
                let Some(bytes) = keys::key_bytes(key, app_cursor) else {
                    return;
                };
                self.send(&String::from_utf8_lossy(&bytes), cx);
            }
        }
        cx.stop_propagation();
    }

    fn copy(&self, cx: &mut App) {
        let text = self.shell.screen.lock().term.selection_to_string();
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Row and column on screen under `position`, and which half of the cell.
    fn cell_at(&self, position: Point<Pixels>) -> (usize, usize, Side) {
        let x = ((position.x - self.origin.x) / self.cell.width).max(0.);
        let y = ((position.y - self.origin.y) / self.cell.height).max(0.);
        let column = (x as usize).min(self.size.cols - 1);
        let side = if x - column as f32 >= 0.5 {
            Side::Right
        } else {
            Side::Left
        };
        ((y as usize).min(self.size.rows - 1), column, side)
    }

    /// Whether the program wants the mouse. Shift keeps it for selecting.
    fn reads_mouse(&self, modifiers: &Modifiers) -> bool {
        let mode = self.mode();
        mode.intersects(TermMode::MOUSE_MODE)
            && mode.contains(TermMode::SGR_MOUSE)
            && !modifiers.shift
    }

    fn report(&self, button: u8, position: Point<Pixels>, pressed: bool) {
        let (row, column, _) = self.cell_at(position);
        let end = if pressed { 'M' } else { 'm' };
        let (column, row) = (column + 1, row + 1);
        self.shell
            .write(&format!("\x1b[<{button};{column};{row}{end}"));
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        let button = match event.button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return,
        };
        if self.reads_mouse(&event.modifiers) {
            self.reported = Some(button);
            self.report(button, event.position, true);
            return;
        }
        if button != 0 {
            return;
        }
        let kind = match event.click_count {
            1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            _ => SelectionType::Lines,
        };
        let (row, column, side) = self.cell_at(event.position);
        let term = &mut self.shell.screen.lock().term;
        let offset = term.grid().display_offset();
        let point = viewport_to_point(offset, GridPoint::new(row, Column(column)));
        term.selection = Some(Selection::new(kind, point, side));
        cx.notify();
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let mode = self.mode();
        if let Some(button) = self.reported {
            if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
                self.report(button + 32, event.position, true);
            }
        } else if event.pressed_button == Some(MouseButton::Left) {
            let (row, column, side) = self.cell_at(event.position);
            let term = &mut self.shell.screen.lock().term;
            let offset = term.grid().display_offset();
            let point = viewport_to_point(offset, GridPoint::new(row, Column(column)));
            if let Some(selection) = term.selection.as_mut() {
                selection.update(point, side);
                cx.notify();
            }
        } else if mode.contains(TermMode::MOUSE_MOTION) && self.reads_mouse(&event.modifiers) {
            self.report(35, event.position, true);
        }
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        if let Some(button) = self.reported.take() {
            self.report(button, event.position, false);
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.wheel += event.delta.pixel_delta(self.cell.height).y / self.cell.height;
        let lines = self.wheel.trunc();
        self.wheel -= lines;
        let (up, lines) = (lines > 0., lines as i32);
        if lines == 0 {
            return;
        }
        let mode = self.mode();
        if self.reads_mouse(&event.modifiers) {
            for _ in 0..lines.abs() {
                self.report(if up { 64 } else { 65 }, event.position, true);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // Programs like `less` have no history here: the wheel moves with
            // the arrows.
            let arrow = if up { "\x1bOA" } else { "\x1bOB" };
            self.shell
                .write(&arrow.repeat(lines.unsigned_abs() as usize));
        } else {
            let term = &mut self.shell.screen.lock().term;
            term.scroll_display(Scroll::Delta(lines));
            cx.notify();
        }
    }

    /// The text on screen, for screen readers and tests.
    fn text(&self) -> String {
        let screen = self.shell.screen.lock();
        let mut text = String::new();
        let mut line = None;
        for cell in screen.term.renderable_content().display_iter {
            if line.is_some_and(|line| line != cell.point.line) {
                text.truncate(text.trim_end_matches(' ').len());
                text.push('\n');
            }
            line = Some(cell.point.line);
            text.push(cell.c);
        }
        text.truncate(text.trim_end().len());
        text
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let can_restart = self.exited || self.error.is_some();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(32.))
            .px(px(16.))
            .border_b_1()
            .border_color(t.divider)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(12.))
            .text_color(t.text_muted)
            .when_some(self.title.clone(), |header, (shell, folder)| {
                header
                    .child(
                        Label::new(shell)
                            .id("shell")
                            .flex_none()
                            .text_color(t.text_soft),
                    )
                    .child(
                        Label::new(folder)
                            .id("folder")
                            .min_w_0()
                            .truncate()
                            .text_color(t.text_muted),
                    )
            })
            .when_some(self.error.clone(), |header, error| {
                header.child(
                    Label::new(error)
                        .id("terminal-error")
                        .min_w_0()
                        .truncate()
                        .text_color(t.err_text),
                )
            })
            // A script runs again only through its confirmation, never from here.
            .when(
                can_restart && matches!(self.target, Target::Exercise(_)),
                |header| {
                    let label = "Reiniciar terminal";
                    header.child(
                        button("terminal-restart", label, cx)
                            .ml_auto()
                            .h(px(24.))
                            .px(px(10.))
                            .border_1()
                            .border_color(t.border_strong)
                            .rounded(px(6.))
                            .bg(t.surface_raised)
                            .text_color(t.text)
                            .font_family(cx.theme().font_family.clone())
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|view, _, window, cx| view.restart(window, cx)))
                            .child(label),
                    )
                },
            )
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = palette(&tokens(cx));
        let theme = cx.theme();
        // One px under the editor: the terminal shows more columns.
        let metrics = Metrics::new(
            theme.mono_font_family.clone(),
            theme.mono_font_size - px(1.),
            window,
        );
        let background = palette.background;
        let view = cx.entity();
        let (input, focus) = (view.clone(), self.focus.clone());
        let screen = canvas(
            move |bounds, window, cx| {
                let wanted = GridSize {
                    cols: ((bounds.size.width / metrics.cell.width) as usize).clamp(2, 1000),
                    rows: ((bounds.size.height / metrics.cell.height) as usize).clamp(1, 500),
                };
                view.update(cx, |view, cx| {
                    view.origin = bounds.origin;
                    view.cell = metrics.cell;
                    view.fit(wanted, window, cx);
                    let focused = view.focus.is_focused(window) && window.is_window_active();
                    let screen = view.shell.screen.lock();
                    let frame = Frame::new(&screen.term, metrics, &palette, focused);
                    (frame, view.composing.clone())
                })
            },
            move |bounds, (frame, composing), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, input), cx);
                frame.paint(bounds.origin, &composing, window, cx);
            },
        );
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(background)
            .child(self.render_header(cx))
            .child(
                div()
                    .id("terminal")
                    .test_support()
                    .key_context(KEY_CONTEXT)
                    .track_focus(&self.focus)
                    .role(Role::Terminal)
                    .aria_label("Terminal")
                    .aria_value(self.text())
                    .on_key_down(cx.listener(Self::key_down))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
                    .on_mouse_move(cx.listener(Self::mouse_move))
                    .capture_any_mouse_up(cx.listener(Self::mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_scroll(cx.listener(Self::scroll))
                    .cursor_text()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .pt(px(6.))
                    .pl(px(12.))
                    .child(screen.size_full()),
            )
    }
}

/// Committed text goes to the shell; text being composed is only drawn.
impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.composing.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.composing.is_empty()).then(|| 0..self.composing.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let text = std::mem::take(&mut self.composing);
        self.send(&text, cx);
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composing.clear();
        self.send(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composing = text.to_string();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cursor = self.shell.screen.lock().term.grid().cursor.point;
        let (column, line) = (cursor.column.0 as f32, cursor.line.0 as f32);
        let corner = point(self.cell.width * column, self.cell.height * line);
        Some(Bounds::new(self.origin + corner, self.cell))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
