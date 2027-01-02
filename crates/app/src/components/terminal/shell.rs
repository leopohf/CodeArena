//! The running shell and its screen. Output is interpreted on the thread that
//! brings it, so a program that floods the terminal never blocks the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, Rgb};
use codearena_core::error::AppResult;
use codearena_core::pty::api::PtySessionInfo;
use codearena_core::Core;
use tokio::sync::mpsc::UnboundedSender;

use super::keys::chunks;
use super::Target;

/// As many lines as the web version kept.
const HISTORY: usize = 5000;

/// What the output thread tells the view.
pub enum Signal {
    /// There is something new to draw.
    Changed,
    /// A program asked the terminal something: this goes back to it.
    Reply(String),
    /// A program asked for a colour; the function writes the answer.
    Colour(usize, Arc<dyn Fn(Rgb) -> String + Sync + Send>),
    Exited(Option<u32>),
}

#[derive(Clone)]
pub struct Listener(UnboundedSender<Signal>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        _ = match event {
            Event::PtyWrite(text) => self.0.send(Signal::Reply(text)),
            Event::ColorRequest(index, answer) => self.0.send(Signal::Colour(index, answer)),
            _ => return,
        };
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct Screen {
    pub term: Term<Listener>,
    parser: Processor,
}

impl Screen {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    /// When to stop waiting for a program that paused the drawing.
    pub fn paused_until(&self) -> Option<Instant> {
        self.parser.sync_timeout().sync_timeout()
    }

    pub fn resume(&mut self) {
        self.parser.stop_sync(&mut self.term);
    }
}

pub struct Shell {
    core: Arc<Core>,
    pub screen: FairMutex<Screen>,
    signals: UnboundedSender<Signal>,
    /// A `Changed` was sent and not attended yet.
    changed: AtomicBool,
    session: Mutex<Session>,
}

#[derive(Default)]
struct Session {
    id: Option<u32>,
    /// Output interpreted before the id was known.
    unacknowledged: usize,
    closed: bool,
}

impl Shell {
    pub fn new(core: Arc<Core>, size: GridSize, signals: UnboundedSender<Signal>) -> Self {
        let config = Config {
            scrolling_history: HISTORY,
            // Programs do not touch the student's clipboard.
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        Shell {
            core,
            screen: FairMutex::new(Screen {
                term: Term::new(config, &size, Listener(signals.clone())),
                parser: Processor::new(),
            }),
            signals,
            changed: AtomicBool::new(false),
            session: Mutex::default(),
        }
    }

    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Starts the program of `target`. It may block for a moment.
    pub fn start(self: &Arc<Self>, target: &Target, size: GridSize) -> AppResult<PtySessionInfo> {
        {
            let mut session = self.session();
            session.id = None;
            session.unacknowledged = 0;
        }
        let (cols, rows) = (size.cols as u16, size.rows as u16);
        let shell = self.clone();
        let on_output = move |bytes: Vec<u8>| shell.output(&bytes);
        let signals = self.signals.clone();
        let on_exit = move |code| _ = signals.send(Signal::Exited(code));
        let info = match target {
            Target::Exercise(id) => self.core.spawn_shell(id, cols, rows, on_output, on_exit),
            Target::Script { script, tool } => self
                .core
                .spawn_script(*script, *tool, cols, rows, on_output, on_exit),
        }?;
        let mut session = self.session();
        if session.closed {
            // The view went away while it was starting.
            self.core.kill_pty(info.session);
        } else {
            session.id = Some(info.session);
            self.core.ack_pty(info.session, session.unacknowledged);
        }
        Ok(info)
    }

    /// Runs on the output thread. `Core` stops reading while too much output
    /// is not acknowledged.
    fn output(&self, bytes: &[u8]) {
        self.screen.lock().feed(bytes);
        let mut session = self.session();
        match session.id {
            Some(id) => self.core.ack_pty(id, bytes.len()),
            None => session.unacknowledged += bytes.len(),
        }
        drop(session);
        if !self.changed.swap(true, Ordering::AcqRel) {
            _ = self.signals.send(Signal::Changed);
        }
    }

    /// The view is about to draw: later output sends another `Changed`.
    pub fn attend(&self) {
        self.changed.store(false, Ordering::Release);
    }

    pub fn write(&self, text: &str) {
        let Some(id) = self.session().id else { return };
        // The shell may have just ended: its exit is reported on its own.
        for chunk in chunks(text) {
            _ = self.core.write_pty(id, chunk);
        }
    }

    pub fn resize(&self, size: GridSize) {
        self.screen.lock().term.resize(size);
        if let Some(id) = self.session().id {
            _ = self.core.resize_pty(id, size.cols as u16, size.rows as u16);
        }
    }

    /// Ends the shell, also if it is still starting.
    pub fn close(&self) {
        let mut session = self.session();
        session.closed = true;
        if let Some(id) = session.id.take() {
            self.core.kill_pty(id);
        }
    }
}
