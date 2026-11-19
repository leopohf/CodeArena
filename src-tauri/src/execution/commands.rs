//! Tauri command to run a solution against its test cases.

use tauri::State;

use super::report::{RunMode, RunReport};
use super::runner::run;
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::exercises::templates::Language;
use crate::state::AppState;

#[tauri::command]
pub async fn solution_run(
    state: State<'_, AppState>,
    id: String,
    language: Language,
    mode: RunMode,
) -> AppResult<RunReport> {
    let folder = state.config().exercises_folder;
    run_blocking(move || run(&folder, &id, language, mode)).await
}
