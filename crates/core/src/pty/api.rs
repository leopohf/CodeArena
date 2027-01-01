//! The integrated terminal. Each call is short.

use std::path::Path;

use serde::Serialize;

use super::shell::{default_shell, terminal_shell, ShellCommand};
use crate::environment::scripts::{in_login_shell, script_command, Script, Target};
use crate::error::{AppError, AppResult};
use crate::exercises::detail::exercise_dir;
use crate::Core;

/// Largest single write from the interface (a paste, typically).
const MAX_WRITE: usize = 64 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySessionInfo {
    pub session: u32,
    /// Shell program name, e.g. "zsh".
    pub shell: String,
    /// Working directory as shown to the student ("~/…" under home).
    pub cwd: String,
}

pub fn display_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

impl Core {
    /// Opens a shell in exercise `id`'s folder. Output arrives in batches that
    /// must be acknowledged with [`Core::ack_pty`]; `on_exit` gets the exit code.
    pub fn spawn_shell(
        &self,
        id: &str,
        cols: u16,
        rows: u16,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> AppResult<PtySessionInfo> {
        let config = self.config();
        let cwd = exercise_dir(&config.exercises_folder, id)?;
        let shell = terminal_shell(config.appearance.shell.as_deref());
        self.start(&shell, &cwd, cols, rows, on_output, on_exit)
    }

    /// Runs a bundled environment script (never an arbitrary command) in the
    /// home folder. It is the command [`Core::install_command`] shows.
    pub fn spawn_script(
        &self,
        script: Script,
        tool: Target,
        cols: u16,
        rows: u16,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> AppResult<PtySessionInfo> {
        let command = script_command(&self.paths.scripts, script, tool);
        let shell = in_login_shell(&default_shell(), &command);
        self.start(&shell, &self.paths.home, cols, rows, on_output, on_exit)
    }

    fn start(
        &self,
        shell: &ShellCommand,
        cwd: &Path,
        cols: u16,
        rows: u16,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> AppResult<PtySessionInfo> {
        let session = self
            .ptys
            .spawn(shell, cwd, cols, rows, on_output, on_exit)?;
        Ok(PtySessionInfo {
            session,
            shell: shell
                .program
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            cwd: display_path(cwd, Some(&self.paths.home)),
        })
    }

    pub fn write_pty(&self, session: u32, data: &str) -> AppResult<()> {
        if data.len() > MAX_WRITE {
            return Err(AppError::Validation(
                "el texto pegado es demasiado largo".to_string(),
            ));
        }
        self.ptys.write(session, data.as_bytes())
    }

    pub fn resize_pty(&self, session: u32, cols: u16, rows: u16) -> AppResult<()> {
        self.ptys.resize(session, cols, rows)
    }

    /// The terminal has drawn `bytes` of output; reading resumes when enough
    /// output is acknowledged (flow control for runaway programs).
    pub fn ack_pty(&self, session: u32, bytes: usize) {
        self.ptys.ack(session, bytes);
    }

    pub fn kill_pty(&self, session: u32) {
        self.ptys.kill(session);
    }

    /// Ends every shell, for an interface that lost track of its own.
    pub fn kill_ptys(&self) {
        self.ptys.kill_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_path_abbreviates_home() {
        let home = Path::new("/Users/a");
        assert_eq!(
            display_path(Path::new("/Users/a/Documents/CodeArena/x"), Some(home)),
            "~/Documents/CodeArena/x"
        );
        assert_eq!(display_path(Path::new("/Users/a"), Some(home)), "~");
        assert_eq!(
            display_path(Path::new("/Users/ab/x"), Some(home)),
            "/Users/ab/x"
        );
        assert_eq!(display_path(Path::new("/tmp/x"), None), "/tmp/x");
    }
}
