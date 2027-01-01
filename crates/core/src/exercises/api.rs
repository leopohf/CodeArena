//! Exercises and solutions. Everything touches the disk, so it runs off the
//! caller's thread.

use super::create::{add_cases, create_exercise};
use super::detail::{load, ExerciseDetail};
use super::loading::{list, ExerciseSummary};
use super::solutions::{read_solution, write_solution};
use super::templates::Language;
use crate::ai::generate::{CasesDraft, ExerciseDraft};
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::Core;

impl Core {
    pub async fn exercises(&self) -> AppResult<Vec<ExerciseSummary>> {
        let folder = self.config().exercises_folder;
        run_blocking(move || list(&folder)).await
    }

    pub async fn exercise(&self, id: String) -> AppResult<ExerciseDetail> {
        let folder = self.config().exercises_folder;
        run_blocking(move || {
            let exercise = load(&folder, &id)?;
            Ok(ExerciseDetail::new(&id, &exercise))
        })
        .await
    }

    pub async fn read_solution(&self, id: String, language: Language) -> AppResult<String> {
        let folder = self.config().exercises_folder;
        run_blocking(move || read_solution(&folder, &id, language)).await
    }

    pub async fn write_solution(
        &self,
        id: String,
        language: Language,
        code: String,
    ) -> AppResult<()> {
        let folder = self.config().exercises_folder;
        run_blocking(move || write_solution(&folder, &id, language, &code)).await
    }

    /// Creates the folder of a reviewed AI draft and returns its id. The draft
    /// comes from the interface, so it is validated again.
    pub async fn create_exercise(&self, draft: ExerciseDraft) -> AppResult<String> {
        let folder = self.config().exercises_folder;
        run_blocking(move || create_exercise(&folder, &draft)).await
    }

    /// Appends reviewed AI cases to exercise `id` (validated again).
    pub async fn add_cases(&self, id: String, draft: CasesDraft) -> AppResult<()> {
        let folder = self.config().exercises_folder;
        run_blocking(move || add_cases(&folder, &id, &draft)).await
    }
}
