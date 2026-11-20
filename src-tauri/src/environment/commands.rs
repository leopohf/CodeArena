//! Tauri commands for the environment.

use tauri::State;

use super::detect::{detect, EnvironmentStatus};
use crate::blocking::run_blocking;
use crate::error::AppResult;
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
