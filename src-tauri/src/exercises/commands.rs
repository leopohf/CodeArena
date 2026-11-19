//! Tauri exercise commands. They touch the disk, so they run off the main thread.

use tauri::State;

use super::detail::{load, ExerciseDetail};
use super::loading::{list, ExerciseSummary};
use super::solutions::{read_solution, write_solution};
use super::templates::Language;
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub async fn exercises_list(state: State<'_, AppState>) -> AppResult<Vec<ExerciseSummary>> {
    let folder = state.config().exercises_folder;
    run_blocking(move || list(&folder)).await
}

#[tauri::command]
pub async fn exercise_get(state: State<'_, AppState>, id: String) -> AppResult<ExerciseDetail> {
    let folder = state.config().exercises_folder;
    run_blocking(move || {
        let exercise = load(&folder, &id)?;
        Ok(ExerciseDetail::new(&id, &exercise))
    })
    .await
}

#[tauri::command]
pub async fn solution_read(
    state: State<'_, AppState>,
    id: String,
    language: Language,
) -> AppResult<String> {
    let folder = state.config().exercises_folder;
    run_blocking(move || read_solution(&folder, &id, language)).await
}

#[tauri::command]
pub async fn solution_write(
    state: State<'_, AppState>,
    id: String,
    language: Language,
    code: String,
) -> AppResult<()> {
    let folder = state.config().exercises_folder;
    run_blocking(move || write_solution(&folder, &id, language, &code)).await
}
