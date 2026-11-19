//! Tauri exercise commands.

use tauri::State;

use super::detail::{load, ExerciseDetail};
use super::loading::{list, ExerciseSummary};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn exercises_list(state: State<'_, AppState>) -> AppResult<Vec<ExerciseSummary>> {
    list(&state.config().exercises_folder)
}

#[tauri::command]
pub fn exercise_get(state: State<'_, AppState>, id: String) -> AppResult<ExerciseDetail> {
    let exercise = load(&state.config().exercises_folder, &id)?;
    Ok(ExerciseDetail::new(&id, &exercise))
}
