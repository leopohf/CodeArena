//! Tauri configuration commands.

use tauri::State;

use super::{save, Config};
use crate::error::AppResult;
use crate::exercises::templates::Language;
use crate::state::AppState;

#[tauri::command]
pub fn config_get(state: State<'_, AppState>) -> AppResult<Config> {
    Ok(state.config())
}

#[tauri::command]
pub fn config_set_language(state: State<'_, AppState>, language: Language) -> AppResult<()> {
    let config = state.update_config(|c| c.language = language);
    save(&state.config_dir, &config)
}
