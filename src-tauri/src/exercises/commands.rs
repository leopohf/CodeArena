//! Tauri exercise commands.

use tauri::State;

use super::detail::{load, ExerciseDetail};
use super::loading::{list, ExerciseSummary};
use super::solutions::{read_solution, write_solution};
use super::templates::Language;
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

#[tauri::command]
pub fn solution_read(
    state: State<'_, AppState>,
    id: String,
    language: Language,
) -> AppResult<String> {
    read_solution(&state.config().exercises_folder, &id, language)
}

#[tauri::command]
pub fn solution_write(
    state: State<'_, AppState>,
    id: String,
    language: Language,
    code: String,
) -> AppResult<()> {
    write_solution(&state.config().exercises_folder, &id, language, &code)
}
