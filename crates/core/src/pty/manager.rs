//! Shell sessions on pseudo-terminals, addressed by id.
//!
//! Per session: a reader thread (PTY → bounded queue), a forwarder that
//! batches output and waits for the interface's acknowledgements once
//! `FLOW_HIGH_WATER` bytes are in flight (so a runaway program is slowed by
//! the kernel instead of filling memory), a writer thread (so a full input
//! queue never blocks a caller or the sessions lock) and an exit watcher.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

use super::batch::{forward, MAX_BATCH, MAX_DELAY};
use super::shell::{environment, ShellCommand};
use crate::error::{AppError, AppResult};

/// Unacknowledged output after which reading pauses.
pub const FLOW_HIGH_WATER: usize = 1024 * 1024;
/// How long the exit watcher waits for the last output before reporting.
const OUTPUT_DRAIN: Duration = Duration::from_millis(500);
/// Grace period between SIGHUP and SIGKILL when a session is killed.
const KILL_GRACE: Duration = Duration::from_millis(500);
/// Chunks the reader may queue ahead of the forwarder.
const READ_QUEUE: usize = 4;

type Killer = Arc<Mutex<Box<dyn ChildKiller + Send + Sync>>>;

/// Credits between the forwarder and the interface.
#[derive(Default)]
struct Flow {
    state: Mutex<FlowState>,
    room: Condvar,
}

#[derive(Default)]
struct FlowState {
    unacked: usize,
    closed: bool,
}

impl Flow {
    fn state(&self) -> MutexGuard<'_, FlowState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Blocks while too much output is unacknowledged, unless the session closed.
    fn wait_for_room(&self) {
        let mut state = self.state();
        while state.unacked >= FLOW_HIGH_WATER && !state.closed {
            state = self.room.wait(state).unwrap_or_else(|p| p.into_inner());
        }
    }

    fn sent(&self, bytes: usize) {
        self.state().unacked += bytes;
    }

    fn ack(&self, bytes: usize) {
        let mut state = self.state();
        state.unacked = state.unacked.saturating_sub(bytes);
        self.room.notify_all();
    }

    fn close(&self) {
        self.state().closed = true;
        self.room.notify_all();
    }
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    input: mpsc::Sender<Vec<u8>>,
    killer: Killer,
    flow: Arc<Flow>,
    shell_pid: Option<u32>,
}

type Sessions = Arc<Mutex<HashMap<u32, Session>>>;

#[derive(Default)]
pub struct PtyManager {
    sessions: Sessions,
    next_id: AtomicU32,
}

pub fn validate_size(cols: u16, rows: u16) -> AppResult<()> {
    if (1..=1000).contains(&cols) && (1..=500).contains(&rows) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "tamaño de terminal no válido".to_string(),
        ))
    }
}

fn pty_error(e: impl std::fmt::Display) -> AppError {
    AppError::Config(format!("no se pudo abrir la terminal: {e}"))
}

fn gone() -> AppError {
    AppError::Validation("la terminal ya no existe".to_string())
}

fn lock(sessions: &Sessions) -> MutexGuard<'_, HashMap<u32, Session>> {
    sessions
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

impl PtyManager {
    /// Starts `shell` in `cwd`. Output goes to `on_output` in batches (each
    /// must be acknowledged with [`PtyManager::ack`]); when the shell ends or
    /// is killed the session is removed and `on_exit` receives its exit code.
    pub fn spawn(
        &self,
        shell: &ShellCommand,
        cwd: &Path,
        cols: u16,
        rows: u16,
        mut on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> AppResult<u32> {
        validate_size(cols, rows)?;
        let pair = native_pty_system()
            .openpty(size(cols, rows))
            .map_err(pty_error)?;
        let mut command = CommandBuilder::new(&shell.program);
        command.args(&shell.args);
        command.cwd(cwd);
        for (key, value) in environment(std::env::var_os("LANG")) {
            command.env(key, value);
        }
        let mut child = pair.slave.spawn_command(command).map_err(pty_error)?;
        // Our copy of the slave must close, or reads never see the end.
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(pty_error)?;
        let mut writer = pair.master.take_writer().map_err(pty_error)?;
        let killer: Killer = Arc::new(Mutex::new(child.clone_killer()));
        let flow = Arc::new(Flow::default());
        let (input, input_rx) = mpsc::channel::<Vec<u8>>();

        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.sessions).insert(
            id,
            Session {
                master: pair.master,
                input,
                killer,
                flow: flow.clone(),
                shell_pid: child.process_id(),
            },
        );

        thread::spawn(move || {
            for data in input_rx {
                if writer
                    .write_all(&data)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (chunks_tx, chunks_rx) = mpsc::sync_channel::<Vec<u8>>(READ_QUEUE);
        thread::spawn(move || {
            let mut buf = vec![0u8; MAX_BATCH];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || chunks_tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let (drained_tx, drained_rx) = mpsc::channel::<()>();
        let forward_flow = flow.clone();
        thread::spawn(move || {
            forward(chunks_rx, MAX_BATCH, MAX_DELAY, |batch| {
                forward_flow.wait_for_room();
                forward_flow.sent(batch.len());
                on_output(batch);
            });
            let _ = drained_tx.send(());
        });
        let sessions = self.sessions.clone();
        thread::spawn(move || {
            let code = child.wait().ok().map(|status| status.exit_code());
            // Dropping the session closes our side of the PTY and the writer.
            let session = lock(&sessions).remove(&id);
            drop(session);
            flow.close();
            let _ = drained_rx.recv_timeout(OUTPUT_DRAIN);
            on_exit(code);
        });
        Ok(id)
    }

    /// Queues `data` for the shell; never blocks on the PTY.
    pub fn write(&self, id: u32, data: &[u8]) -> AppResult<()> {
        let input = lock(&self.sessions)
            .get(&id)
            .map(|s| s.input.clone())
            .ok_or_else(gone)?;
        input.send(data.to_vec()).map_err(|_| gone())
    }

    pub fn resize(&self, id: u32, cols: u16, rows: u16) -> AppResult<()> {
        validate_size(cols, rows)?;
        let sessions = lock(&self.sessions);
        let session = sessions.get(&id).ok_or_else(gone)?;
        session.master.resize(size(cols, rows)).map_err(pty_error)
    }

    /// The interface has drawn `bytes` of output from session `id`.
    pub fn ack(&self, id: u32, bytes: usize) {
        if let Some(flow) = lock(&self.sessions).get(&id).map(|s| s.flow.clone()) {
            flow.ack(bytes);
        }
    }

    /// Ends session `id`; unknown ids are ignored. The shell and the job in
    /// the foreground get SIGHUP, and SIGKILL if they are still there after
    /// `KILL_GRACE` (a program may ignore SIGHUP). The exit watcher removes
    /// the session and reports the exit.
    pub fn kill(&self, id: u32) {
        let target = lock(&self.sessions).get(&id).map(|s| {
            (
                s.killer.clone(),
                foreground_group(s.master.as_ref()),
                s.shell_pid,
            )
        });
        let Some((killer, group, shell_pid)) = target else {
            return;
        };
        signal_group(group, Signal::Hangup);
        let _ = killer.lock().unwrap_or_else(|p| p.into_inner()).kill();
        let sessions = self.sessions.clone();
        thread::spawn(move || {
            thread::sleep(KILL_GRACE);
            signal_group(group, Signal::Kill);
            if lock(&sessions).contains_key(&id) {
                kill_process(shell_pid);
            }
        });
    }

    pub fn kill_all(&self) {
        let ids: Vec<u32> = lock(&self.sessions).keys().copied().collect();
        for id in ids {
            self.kill(id);
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn len(&self) -> usize {
        lock(&self.sessions).len()
    }
}

#[derive(Clone, Copy)]
enum Signal {
    Hangup,
    Kill,
}

#[cfg(unix)]
fn foreground_group(master: &(dyn MasterPty + Send)) -> Option<i32> {
    master.process_group_leader()
}

#[cfg(not(unix))]
fn foreground_group(_master: &(dyn MasterPty + Send)) -> Option<i32> {
    None
}

#[cfg(unix)]
fn signal_group(group: Option<i32>, signal: Signal) {
    let Some(group) = group.filter(|g| *g > 1) else {
        return;
    };
    let signal = match signal {
        Signal::Hangup => libc::SIGHUP,
        Signal::Kill => libc::SIGKILL,
    };
    // SAFETY: plain syscall; `group` is the PTY's foreground process group.
    unsafe {
        libc::killpg(group, signal);
    }
}

#[cfg(not(unix))]
fn signal_group(_group: Option<i32>, _signal: Signal) {}

#[cfg(unix)]
fn kill_process(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|p| i32::try_from(p).ok()).filter(|p| *p > 1) {
        // SAFETY: plain syscall on the shell we started, still unreaped
        // because its session has not been removed yet.
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }
}

#[cfg(not(unix))]
fn kill_process(_pid: Option<u32>) {}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn sh() -> ShellCommand {
        ShellCommand {
            program: "/bin/sh".into(),
            args: vec![],
        }
    }

    struct Spawned {
        id: u32,
        output: Arc<Mutex<Vec<u8>>>,
        exit: mpsc::Receiver<Option<u32>>,
    }

    fn spawn(manager: &PtyManager, cwd: &Path) -> Spawned {
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = output.clone();
        let (tx, exit) = mpsc::channel();
        let id = manager
            .spawn(
                &sh(),
                cwd,
                80,
                24,
                move |bytes| sink.lock().unwrap().extend(bytes),
                move |code| {
                    let _ = tx.send(code);
                },
            )
            .unwrap();
        Spawned { id, output, exit }
    }

    fn wait_for(output: &Arc<Mutex<Vec<u8>>>, needle: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if String::from_utf8_lossy(&output.lock().unwrap()).contains(needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn spawned_shell_runs_commands_in_cwd() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager.write(s.id, b"pwd\n").unwrap();
        let expected = dir.path().canonicalize().unwrap();
        assert!(
            wait_for(&s.output, &expected.to_string_lossy()),
            "{}",
            String::from_utf8_lossy(&s.output.lock().unwrap())
        );
        manager.kill(s.id);
    }

    #[test]
    fn utf8_round_trips_through_the_pty() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager
            .write(s.id, "printf '%s\\n' 'ñá🙂'\n".as_bytes())
            .unwrap();
        assert!(
            wait_for(&s.output, "ñá🙂\r\n"),
            "{}",
            String::from_utf8_lossy(&s.output.lock().unwrap())
        );
        manager.kill(s.id);
    }

    #[test]
    fn kill_ends_the_session_and_reports_exit() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        assert_eq!(manager.len(), 1);
        manager.kill(s.id);
        assert!(s.exit.recv_timeout(Duration::from_secs(2)).is_ok());
        assert_eq!(manager.len(), 0);
        manager.kill(s.id); // idempotent
    }

    #[test]
    fn exit_code_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager.write(s.id, b"exit 3\n").unwrap();
        assert_eq!(
            s.exit.recv_timeout(Duration::from_secs(5)).unwrap(),
            Some(3)
        );
        assert_eq!(manager.len(), 0);
    }

    #[test]
    fn kill_returns_promptly_while_a_write_is_blocked() {
        // `sleep` never reads stdin, so the PTY's input queue fills up and a
        // direct write would block while holding the sessions lock.
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager.write(s.id, b"stty raw -echo; sleep 30\n").unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let start = Instant::now();
        for _ in 0..4 {
            manager.write(s.id, &[b'a'; 60 * 1024]).unwrap();
        }
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "write blocked: {:?}",
            start.elapsed()
        );
        manager.kill(s.id);
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "kill blocked: {:?}",
            start.elapsed()
        );
        assert!(s.exit.recv_timeout(Duration::from_secs(3)).is_ok());
    }

    #[test]
    fn kill_also_ends_foreground_jobs_that_ignore_hangup() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager
            .write(s.id, b"sh -c 'trap \"\" HUP; exec sleep 31.789'\n")
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let alive = || {
            std::process::Command::new("pgrep")
                .args(["-f", "sleep 31.789"])
                .output()
                .map(|o| !o.stdout.is_empty())
                .unwrap_or(false)
        };
        assert!(alive(), "test setup: sleep should be running");
        manager.kill(s.id);
        assert!(s.exit.recv_timeout(Duration::from_secs(3)).is_ok());
        let deadline = Instant::now() + Duration::from_secs(3);
        while alive() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!alive(), "the foreground job survived the kill");
    }

    #[test]
    fn output_pauses_until_acknowledged() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let s = spawn(&manager, dir.path());
        manager
            .write(s.id, b"head -c 20000000 /dev/zero | tr '\\0' x\n")
            .unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let received = s.output.lock().unwrap().len();
        assert!(
            received <= FLOW_HIGH_WATER + MAX_BATCH,
            "{received} bytes arrived without acknowledgement"
        );
        manager.ack(s.id, received);
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            s.output.lock().unwrap().len() > received,
            "output did not resume"
        );
        manager.kill(s.id);
    }

    #[test]
    fn resize_and_write_unknown_session_fail() {
        let manager = PtyManager::default();
        assert!(manager.write(99, b"x").is_err());
        assert!(manager.resize(99, 80, 24).is_err());
    }

    #[test]
    fn invalid_sizes_are_rejected() {
        assert!(validate_size(0, 24).is_err());
        assert!(validate_size(80, 0).is_err());
        assert!(validate_size(1001, 24).is_err());
        assert!(validate_size(80, 501).is_err());
        assert!(validate_size(1000, 500).is_ok());
    }

    /// Throughput check for very large outputs (50 MB through the PTY):
    /// `cargo test --release -- --ignored large_output_streams --nocapture`
    #[test]
    #[ignore]
    fn large_output_streams() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let total = Arc::new(Mutex::new((0usize, 0usize)));
        let sink = total.clone();
        let (tx, exit) = mpsc::channel();
        let id = manager
            .spawn(
                &sh(),
                dir.path(),
                120,
                40,
                move |bytes| {
                    let mut t = sink.lock().unwrap();
                    t.0 += bytes.len();
                    t.1 += 1;
                },
                move |code| {
                    let _ = tx.send(code);
                },
            )
            .unwrap();
        let start = Instant::now();
        manager
            .write(id, b"head -c 50000000 /dev/zero | tr '\\0' x; exit\n")
            .unwrap();
        exit.recv_timeout(Duration::from_secs(120)).unwrap();
        let (bytes, messages) = *total.lock().unwrap();
        println!(
            "{bytes} bytes in {messages} messages, {:?}",
            start.elapsed()
        );
        assert!(bytes >= 50_000_000);
    }

    #[test]
    fn kill_all_ends_every_session() {
        let dir = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let a = spawn(&manager, dir.path());
        let b = spawn(&manager, dir.path());
        manager.kill_all();
        assert!(a.exit.recv_timeout(Duration::from_secs(2)).is_ok());
        assert!(b.exit.recv_timeout(Duration::from_secs(2)).is_ok());
        assert_eq!(manager.len(), 0);
    }
}
