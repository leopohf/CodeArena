//! Tauri commands for the progress history.

use std::sync::Arc;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::export::{export_document, render, ExportFormat};
use serde::Serialize;

use super::store::{Progress, ProgressStore, Submission};
use super::time::now_rfc3339;
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult, Context};
use crate::files::write_atomic;

/// The history plus, if it had to be set aside, where the old file went.
#[derive(Debug, Serialize)]
pub struct ProgressView {
    pub version: u32,
    pub submissions: Vec<Submission>,
    pub recovered_from: Option<String>,
}

#[tauri::command]
pub async fn progress_get(progress: State<'_, Arc<ProgressStore>>) -> AppResult<ProgressView> {
    let store = progress.inner().clone();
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

/// Asks where to save (native dialog, opened here so the frontend never
/// sends a file path) and writes the export. `None` when cancelled.
#[tauri::command]
pub async fn progress_export(
    app: AppHandle,
    progress: State<'_, Arc<ProgressStore>>,
    format: ExportFormat,
) -> AppResult<Option<String>> {
    let store = progress.inner().clone();
    run_blocking(move || {
        let extension = format.extension();
        let mut dialog = app.dialog().file().set_title("Exportar progreso");
        // Without a starting folder macOS shows an empty "Where" and no Save.
        if let Ok(documents) = app.path().document_dir() {
            dialog = dialog.set_directory(documents);
        }
        let picked = dialog
            .set_file_name(format!("codearena-progress.{extension}"))
            .add_filter(extension.to_uppercase(), &[extension])
            .blocking_save_file();
        let Some(picked) = picked else {
            return Ok(None);
        };
        let path = picked
            .into_path()
            .map_err(|e| AppError::Config(format!("ruta de exportación no válida: {e}")))?;
        let text = render(&export_document(&store.load()?, &now_rfc3339()), format)?;
        write_atomic(&path, text.as_bytes()).context("guardar la exportación")?;
        Ok(Some(path.display().to_string()))
    })
    .await
}
