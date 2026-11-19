//! Tauri configuration commands.

use tauri::State;

use super::Config;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn config_get(state: State<'_, AppState>) -> AppResult<Config> {
    Ok(state.config())
}
