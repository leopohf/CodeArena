//! Tauri exercise commands. They touch the disk, so they run off the main thread.

use tauri::State;

use super::create::{add_cases, create_exercise};
use super::detail::{load, ExerciseDetail};
use super::loading::{list, ExerciseSummary};
use super::solutions::{read_solution, write_solution};
use super::templates::Language;
use crate::ai::generate::{CasesDraft, ExerciseDraft};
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

/// Creates the folder of a reviewed AI draft and returns its id. The draft
/// comes from the frontend, so it is validated again.
#[tauri::command]
pub async fn exercise_create(
    state: State<'_, AppState>,
    draft: ExerciseDraft,
) -> AppResult<String> {
    let folder = state.config().exercises_folder;
    run_blocking(move || create_exercise(&folder, &draft)).await
}

/// Appends reviewed AI cases to exercise `id` (validated again).
#[tauri::command]
pub async fn exercise_add_cases(
    state: State<'_, AppState>,
    id: String,
    draft: CasesDraft,
) -> AppResult<()> {
    let folder = state.config().exercises_folder;
    run_blocking(move || add_cases(&folder, &id, &draft)).await
}
