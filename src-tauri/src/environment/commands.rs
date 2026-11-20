//! Tauri commands for the environment.

use std::path::PathBuf;

use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State};

use super::detect::{detect, EnvironmentStatus};
use super::scripts::{display_command, script_command, Script, Target};
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult};
use crate::execution::tools::{forget_all, ToolOverrides};
use crate::state::AppState;

/// Looks the tools up again (a tool installed meanwhile is found) and
/// reports their status.
#[tauri::command]
pub async fn environment_status(state: State<'_, AppState>) -> AppResult<EnvironmentStatus> {
    let overrides = ToolOverrides::from(&state.config());
    run_blocking(move || {
        forget_all();
        Ok(detect(&overrides))
    })
    .await
}

/// The bundled `scripts/` folder.
pub fn scripts_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .resolve("scripts", BaseDirectory::Resource)
        .map_err(|e| AppError::Config(format!("no se encontraron los scripts de instalación: {e}")))
}

/// The exact command line the install confirmation shows; the same one
/// `pty_spawn_script` runs.
#[tauri::command]
pub fn environment_install_command(app: AppHandle, tool: Target) -> AppResult<String> {
    Ok(display_command(&script_command(
        &scripts_dir(&app)?,
        Script::Install,
        tool,
    )))
}
