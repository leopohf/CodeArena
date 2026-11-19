//! Tauri configuration commands.

use tauri::State;

use super::{save, Config};
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::exercises::templates::Language;
use crate::state::AppState;

#[tauri::command]
pub fn config_get(state: State<'_, AppState>) -> AppResult<Config> {
    Ok(state.config())
}

#[tauri::command]
pub async fn config_set_language(state: State<'_, AppState>, language: Language) -> AppResult<()> {
    let config = state.update_config(|c| c.language = language);
    let dir = state.config_dir.clone();
    run_blocking(move || save(&dir, &config)).await
}
