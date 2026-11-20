//! Tauri commands for the progress history.

use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::export::{export_document, render, ExportFormat};
use super::store::{Progress, ProgressStore};
use super::time::now_rfc3339;
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult};
use crate::files::write_atomic;

#[tauri::command]
pub async fn progress_get(progress: State<'_, Arc<ProgressStore>>) -> AppResult<Progress> {
    let store = progress.inner().clone();
    run_blocking(move || store.load()).await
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
        let picked = app
            .dialog()
            .file()
            .set_title("Exportar progreso")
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
        write_atomic(&path, text.as_bytes())?;
        Ok(Some(path.display().to_string()))
    })
    .await
}
