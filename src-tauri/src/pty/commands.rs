//! Tauri commands for the integrated terminal. They are async so they run
//! off the main thread; each PTY call is short.

use std::path::Path;

use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};

use super::manager::PtyManager;
use super::shell::{default_shell, terminal_shell, ShellCommand};
use crate::environment::commands::scripts_dir;
use crate::environment::scripts::{in_login_shell, script_command, Script, Target};
use crate::error::{AppError, AppResult};
use crate::exercises::detail::exercise_dir;
use crate::state::AppState;

/// Largest single write from the frontend (a paste, typically).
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

/// Opens a shell in exercise `id`'s folder. Output arrives as raw bytes
/// (an `ArrayBuffer` in JavaScript); `on_exit` receives the exit code.
#[tauri::command]
// A command's parameters are its IPC payload plus injected state.
#[allow(clippy::too_many_arguments)]
pub async fn pty_spawn(
    app: AppHandle,
    state: State<'_, AppState>,
    ptys: State<'_, PtyManager>,
    id: String,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<u32>>,
) -> AppResult<PtySessionInfo> {
    let cwd = exercise_dir(&state.config().exercises_folder, &id)?;
    start(
        &app,
        &ptys,
        &terminal_shell(state.config().appearance.shell.as_deref()),
        &cwd,
        cols,
        rows,
        on_output,
        on_exit,
    )
}

/// Runs a bundled environment script (never an arbitrary command) in the
/// home folder. It is the command `environment_install_command` showed.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pty_spawn_script(
    app: AppHandle,
    ptys: State<'_, PtyManager>,
    script: Script,
    tool: Target,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<u32>>,
) -> AppResult<PtySessionInfo> {
    let command = script_command(&scripts_dir(&app)?, script, tool);
    let shell = in_login_shell(&default_shell(), &command);
    let home = app
        .path()
        .home_dir()
        .map_err(|e| AppError::Config(format!("no se encontró la carpeta personal: {e}")))?;
    start(&app, &ptys, &shell, &home, cols, rows, on_output, on_exit)
}

#[allow(clippy::too_many_arguments)]
fn start(
    app: &AppHandle,
    ptys: &PtyManager,
    shell: &ShellCommand,
    cwd: &Path,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<u32>>,
) -> AppResult<PtySessionInfo> {
    let session = ptys.spawn(
        shell,
        cwd,
        cols,
        rows,
        // A closed page makes sends fail; the session is killed separately.
        move |bytes| {
            let _ = on_output.send(InvokeResponseBody::Raw(bytes));
        },
        move |code| {
            let _ = on_exit.send(code);
        },
    )?;
    let home = app.path().home_dir().ok();
    Ok(PtySessionInfo {
        session,
        shell: shell
            .program
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        cwd: display_path(cwd, home.as_deref()),
    })
}

#[tauri::command]
pub async fn pty_write(ptys: State<'_, PtyManager>, session: u32, data: String) -> AppResult<()> {
    if data.len() > MAX_WRITE {
        return Err(AppError::Validation(
            "el texto pegado es demasiado largo".to_string(),
        ));
    }
    ptys.write(session, data.as_bytes())
}

#[tauri::command]
pub async fn pty_resize(
    ptys: State<'_, PtyManager>,
    session: u32,
    cols: u16,
    rows: u16,
) -> AppResult<()> {
    ptys.resize(session, cols, rows)
}

/// The terminal has drawn `bytes` of output; reading resumes when enough
/// output is acknowledged (flow control for runaway programs).
#[tauri::command]
pub async fn pty_ack(ptys: State<'_, PtyManager>, session: u32, bytes: usize) -> AppResult<()> {
    ptys.ack(session, bytes);
    Ok(())
}

#[tauri::command]
pub async fn pty_kill(ptys: State<'_, PtyManager>, session: u32) -> AppResult<()> {
    ptys.kill(session);
    Ok(())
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
