//! The progress history and the attempts of each exercise.

use std::path::PathBuf;

use serde::Serialize;

use super::attempts::Attempt;
use super::export::{export_document, render, ExportFormat};
use super::store::{Progress, Submission};
use super::time::now_rfc3339;
use crate::blocking::run_blocking;
use crate::error::{AppResult, Context};
use crate::files::write_atomic;
use crate::Core;

/// The history plus, if it had to be set aside, where the old file went.
#[derive(Debug, Serialize)]
pub struct ProgressView {
    pub version: u32,
    pub submissions: Vec<Submission>,
    pub recovered_from: Option<String>,
}

impl Core {
    pub async fn progress(&self) -> AppResult<ProgressView> {
        let store = self.progress.clone();
        run_blocking(move || {
            let Progress {
                version,
                submissions,
            } = store.load()?;
            Ok(ProgressView {
                version,
                submissions,
                recovered_from: store.recovered_from(),
            })
        })
        .await
    }

    /// Writes the history and its summary to `path`, which the student chose.
    pub async fn export_progress(&self, format: ExportFormat, path: PathBuf) -> AppResult<()> {
        let store = self.progress.clone();
        run_blocking(move || {
            let text = render(&export_document(&store.load()?, &now_rfc3339()), format)?;
            write_atomic(&path, text.as_bytes()).context("guardar la exportación")
        })
        .await
    }

    /// The exercise's run history, newest first.
    pub async fn attempts(&self, id: String) -> AppResult<Vec<Attempt>> {
        let folder = self.config().exercises_folder;
        let store = self.attempts.clone();
        run_blocking(move || store.list(&folder, &id)).await
    }
}
