//! Tauri configuration commands. Folders and files are picked through
//! dialogs opened here, so the frontend never sends a path.

use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::appearance::{apply_to_window, validate_font_size, MonoFont, Theme};
use super::{save, validate_name, Config};
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult};
use crate::execution::tools::{forget_all, validate_java_home, validate_node};
use crate::exercises::templates::Language;
use crate::pty::shell::validate_shell;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolKind {
    Java,
    Node,
}

#[tauri::command]
pub fn config_get(state: State<'_, AppState>) -> AppResult<Config> {
    Ok(state.config())
}

/// Applies `change`, saves the result and returns it.
async fn update(state: &AppState, change: impl FnOnce(&mut Config)) -> AppResult<Config> {
    let config = state.update_config(change);
    let dir = state.config_dir.clone();
    let saved = config.clone();
    run_blocking(move || save(&dir, &saved)).await?;
    Ok(config)
}

#[tauri::command]
pub async fn config_set_language(state: State<'_, AppState>, language: Language) -> AppResult<()> {
    update(&state, |c| c.language = language).await.map(|_| ())
}

#[tauri::command]
pub async fn config_set_name(state: State<'_, AppState>, name: String) -> AppResult<Config> {
    let name = validate_name(&name)?;
    update(&state, |c| c.name = name).await
}

fn picked_path(picked: Option<tauri_plugin_dialog::FilePath>) -> AppResult<Option<PathBuf>> {
    picked
        .map(|p| {
            p.into_path()
                .map_err(|e| AppError::Config(format!("ruta no válida: {e}")))
        })
        .transpose()
}

#[tauri::command]
pub async fn config_pick_exercises_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Config>> {
    let current = state.config().exercises_folder;
    let picked = run_blocking(move || {
        picked_path(
            app.dialog()
                .file()
                .set_title("Carpeta de ejercicios")
                .set_directory(current)
                .blocking_pick_folder(),
        )
    })
    .await?;
    match picked {
        Some(folder) => Ok(Some(update(&state, |c| c.exercises_folder = folder).await?)),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_pick_java_home(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Config>> {
    let picked = run_blocking(move || {
        let picked = picked_path(
            app.dialog()
                .file()
                .set_title("Carpeta raíz del JDK")
                .blocking_pick_folder(),
        )?;
        if let Some(dir) = &picked {
            validate_java_home(dir)?;
        }
        Ok(picked)
    })
    .await?;
    match picked {
        Some(dir) => {
            let config = update(&state, |c| c.java_home = Some(dir)).await?;
            forget_all();
            Ok(Some(config))
        }
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_pick_node(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Config>> {
    let picked = run_blocking(move || {
        let picked = picked_path(
            app.dialog()
                .file()
                .set_title("Ejecutable de Node.js")
                .blocking_pick_file(),
        )?;
        if let Some(file) = &picked {
            validate_node(file)?;
        }
        Ok(picked)
    })
    .await?;
    match picked {
        Some(file) => {
            let config = update(&state, |c| c.node_path = Some(file)).await?;
            forget_all();
            Ok(Some(config))
        }
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_clear_tool_path(
    state: State<'_, AppState>,
    tool: ToolKind,
) -> AppResult<Config> {
    let config = update(&state, |c| match tool {
        ToolKind::Java => c.java_home = None,
        ToolKind::Node => c.node_path = None,
    })
    .await?;
    forget_all();
    Ok(config)
}

#[tauri::command]
pub async fn config_set_appearance(
    app: AppHandle,
    state: State<'_, AppState>,
    theme: Theme,
    mono_font: MonoFont,
    font_size: u8,
) -> AppResult<Config> {
    let font_size = validate_font_size(font_size)?;
    let config = update(&state, |c| {
        c.appearance.theme = theme;
        c.appearance.mono_font = mono_font;
        c.appearance.font_size = font_size;
    })
    .await?;
    if let Some(window) = app.get_webview_window("main") {
        apply_to_window(&window, theme);
    }
    Ok(config)
}

#[tauri::command]
pub async fn config_pick_shell(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Config>> {
    let picked = run_blocking(move || {
        let picked = picked_path(
            app.dialog()
                .file()
                .set_title("Shell del terminal")
                .blocking_pick_file(),
        )?;
        if let Some(file) = &picked {
            validate_shell(file)?;
        }
        Ok(picked)
    })
    .await?;
    match picked {
        Some(shell) => Ok(Some(
            update(&state, |c| c.appearance.shell = Some(shell)).await?,
        )),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_clear_shell(state: State<'_, AppState>) -> AppResult<Config> {
    update(&state, |c| c.appearance.shell = None).await
}
