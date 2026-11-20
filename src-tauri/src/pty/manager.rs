//! Shell sessions on pseudo-terminals, addressed by id.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

use super::batch::{forward, MAX_BATCH, MAX_DELAY};
use super::shell::{environment, ShellCommand};
use crate::error::{AppError, AppResult};

/// How long the exit watcher waits for the last output before reporting.
const OUTPUT_DRAIN: Duration = Duration::from_millis(500);

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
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

impl PtyManager {
    /// Starts `shell` in `cwd`. Output goes to `on_output` in batches; when
    /// the shell ends (or is killed) the session is removed and `on_exit`
    /// receives its exit code.
    pub fn spawn(
        &self,
        shell: &ShellCommand,
        cwd: &Path,
        cols: u16,
        rows: u16,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> AppResult<u32> {
        validate_size(cols, rows)?;
        let pair = native_pty_system()
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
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
        let writer = pair.master.take_writer().map_err(pty_error)?;
        let killer = child.clone_killer();

        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.sessions).insert(
            id,
            Session {
                master: pair.master,
                writer,
                killer,
            },
        );

        let (chunks_tx, chunks_rx) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            let mut buf = vec![0u8; MAX_BATCH];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || chunks_tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let (drained_tx, drained_rx) = mpsc::channel::<()>();
        thread::spawn(move || {
            forward(chunks_rx, MAX_BATCH, MAX_DELAY, on_output);
            let _ = drained_tx.send(());
        });
        let sessions = self.sessions.clone();
        thread::spawn(move || {
            let code = child.wait().ok().map(|status| status.exit_code());
            // Dropping the session closes the master, which ends the reader.
            lock(&sessions).remove(&id);
            let _ = drained_rx.recv_timeout(OUTPUT_DRAIN);
            on_exit(code);
        });
        Ok(id)
    }

    pub fn write(&self, id: u32, data: &[u8]) -> AppResult<()> {
        let mut sessions = lock(&self.sessions);
        let session = sessions.get_mut(&id).ok_or_else(gone)?;
        session.writer.write_all(data)?;
        session.writer.flush()?;
        Ok(())
    }

    pub fn resize(&self, id: u32, cols: u16, rows: u16) -> AppResult<()> {
        validate_size(cols, rows)?;
        let sessions = lock(&self.sessions);
        let session = sessions.get(&id).ok_or_else(gone)?;
        session
            .master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(pty_error)
    }

    /// Ends session `id`; unknown ids are ignored. The exit watcher removes
    /// the session and reports the exit.
    pub fn kill(&self, id: u32) {
        if let Some(session) = lock(&self.sessions).get_mut(&id) {
            let _ = session.killer.kill();
        }
    }

    pub fn kill_all(&self) {
        for session in lock(&self.sessions).values_mut() {
            let _ = session.killer.kill();
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        lock(&self.sessions).len()
    }
}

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
        println!("{bytes} bytes in {messages} messages, {:?}", start.elapsed());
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
