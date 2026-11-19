//! Tauri exercise commands.

use tauri::State;

use super::loading::{list, ExerciseSummary};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn exercises_list(state: State<'_, AppState>) -> AppResult<Vec<ExerciseSummary>> {
    list(&state.config().exercises_folder)
}
