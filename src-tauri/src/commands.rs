//! Tauri commands: each one calls [`Core`]. Folders and files are picked
//! through dialogs opened here, so the frontend never sends a path. They are
//! async so that they run off the main thread.

use std::path::PathBuf;

use codearena_core::ai::api::KeyStatus;
use codearena_core::ai::generate::{CasesDraft, ExerciseDraft, GenerateRequest, GenerationEvent};
use codearena_core::ai::settings::{AiConfig, Provider};
use codearena_core::config::api::ToolKind;
use codearena_core::config::appearance::{MonoFont, Theme};
use codearena_core::config::Config;
use codearena_core::environment::detect::EnvironmentStatus;
use codearena_core::environment::scripts::{Script, Target};
use codearena_core::error::{AppError, AppResult};
use codearena_core::execution::report::{RunMode, RunReport};
use codearena_core::exercises::detail::ExerciseDetail;
use codearena_core::exercises::loading::ExerciseSummary;
use codearena_core::exercises::templates::Language;
use codearena_core::progress::api::ProgressView;
use codearena_core::progress::attempts::{Attempt, Timed};
use codearena_core::progress::export::ExportFormat;
use codearena_core::pty::api::PtySessionInfo;
use codearena_core::Core;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::window::apply_to_window;

/// Shows the dialog `show` opens and returns the chosen path, if any.
async fn pick(
    app: &AppHandle,
    show: impl FnOnce(FileDialogBuilder<Wry>) -> Option<FilePath> + Send + 'static,
) -> AppResult<Option<PathBuf>> {
    let dialog = app.dialog().file();
    tauri::async_runtime::spawn_blocking(move || show(dialog))
        .await
        .map_err(|_| AppError::Config("la operación se interrumpió".to_string()))?
        .map(|picked| {
            picked
                .into_path()
                .map_err(|e| AppError::Config(format!("ruta no válida: {e}")))
        })
        .transpose()
}

// Exercises.

#[tauri::command]
pub async fn exercises_list(core: State<'_, Core>) -> AppResult<Vec<ExerciseSummary>> {
    core.exercises().await
}

#[tauri::command]
pub async fn exercise_get(core: State<'_, Core>, id: String) -> AppResult<ExerciseDetail> {
    core.exercise(id).await
}

#[tauri::command]
pub async fn solution_read(
    core: State<'_, Core>,
    id: String,
    language: Language,
) -> AppResult<String> {
    core.read_solution(id, language).await
}

#[tauri::command]
pub async fn solution_write(
    core: State<'_, Core>,
    id: String,
    language: Language,
    code: String,
) -> AppResult<()> {
    core.write_solution(id, language, code).await
}

#[tauri::command]
pub async fn exercise_create(core: State<'_, Core>, draft: ExerciseDraft) -> AppResult<String> {
    core.create_exercise(draft).await
}

#[tauri::command]
pub async fn exercise_add_cases(
    core: State<'_, Core>,
    id: String,
    draft: CasesDraft,
) -> AppResult<()> {
    core.add_cases(id, draft).await
}

// Runs and progress.

#[tauri::command]
pub async fn solution_run(
    core: State<'_, Core>,
    run: u32,
    id: String,
    language: Language,
    mode: RunMode,
    timed: Option<Timed>,
) -> AppResult<RunReport> {
    core.run(run, id, language, mode, timed).await
}

#[tauri::command]
pub fn solution_cancel(core: State<'_, Core>, run: u32) {
    core.cancel_run(run);
}

#[tauri::command]
pub async fn attempts_list(core: State<'_, Core>, id: String) -> AppResult<Vec<Attempt>> {
    core.attempts(id).await
}

#[tauri::command]
pub async fn progress_get(core: State<'_, Core>) -> AppResult<ProgressView> {
    core.progress().await
}

/// Asks where to save and writes the export. `None` when cancelled.
#[tauri::command]
pub async fn progress_export(
    app: AppHandle,
    core: State<'_, Core>,
    format: ExportFormat,
) -> AppResult<Option<String>> {
    // Without a starting folder macOS shows an empty "Where" and no Save.
    let documents = app.path().document_dir().ok();
    let picked = pick(&app, move |dialog| {
        let extension = format.extension();
        let mut dialog = dialog.set_title("Exportar progreso");
        if let Some(documents) = documents {
            dialog = dialog.set_directory(documents);
        }
        dialog
            .set_file_name(format!("codearena-progress.{extension}"))
            .add_filter(extension.to_uppercase(), &[extension])
            .blocking_save_file()
    })
    .await?;
    let Some(path) = picked else {
        return Ok(None);
    };
    core.export_progress(format, path.clone()).await?;
    Ok(Some(path.display().to_string()))
}

// Settings.

#[tauri::command]
pub fn config_get(core: State<'_, Core>) -> Config {
    core.config()
}

#[tauri::command]
pub async fn config_set_language(core: State<'_, Core>, language: Language) -> AppResult<()> {
    core.set_language(language).await
}

#[tauri::command]
pub async fn config_set_name(core: State<'_, Core>, name: String) -> AppResult<Config> {
    core.set_name(name).await
}

#[tauri::command]
pub async fn config_pick_exercises_folder(
    app: AppHandle,
    core: State<'_, Core>,
) -> AppResult<Option<Config>> {
    let current = core.config().exercises_folder;
    let picked = pick(&app, |dialog| {
        dialog
            .set_title("Carpeta de ejercicios")
            .set_directory(current)
            .blocking_pick_folder()
    })
    .await?;
    match picked {
        Some(folder) => core.set_exercises_folder(folder).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_pick_java_home(
    app: AppHandle,
    core: State<'_, Core>,
) -> AppResult<Option<Config>> {
    let picked = pick(&app, |dialog| {
        dialog
            .set_title("Carpeta raíz del JDK")
            .blocking_pick_folder()
    })
    .await?;
    match picked {
        Some(dir) => core.set_java_home(dir).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_pick_node(app: AppHandle, core: State<'_, Core>) -> AppResult<Option<Config>> {
    let picked = pick(&app, |dialog| {
        dialog
            .set_title("Ejecutable de Node.js")
            .blocking_pick_file()
    })
    .await?;
    match picked {
        Some(file) => core.set_node(file).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_clear_tool_path(core: State<'_, Core>, tool: ToolKind) -> AppResult<Config> {
    core.clear_tool_path(tool).await
}

#[tauri::command]
pub async fn config_set_appearance(
    app: AppHandle,
    core: State<'_, Core>,
    theme: Theme,
    mono_font: MonoFont,
    font_size: u8,
) -> AppResult<Config> {
    let config = core.set_appearance(theme, mono_font, font_size).await?;
    if let Some(window) = app.get_webview_window("main") {
        apply_to_window(&window, theme);
    }
    Ok(config)
}

#[tauri::command]
pub async fn config_pick_shell(app: AppHandle, core: State<'_, Core>) -> AppResult<Option<Config>> {
    let picked = pick(&app, |dialog| {
        dialog.set_title("Shell del terminal").blocking_pick_file()
    })
    .await?;
    match picked {
        Some(file) => core.set_shell(file).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn config_clear_shell(core: State<'_, Core>) -> AppResult<Config> {
    core.clear_shell().await
}

// Environment.

#[tauri::command]
pub async fn environment_status(core: State<'_, Core>) -> AppResult<EnvironmentStatus> {
    core.environment_status().await
}

#[tauri::command]
pub fn environment_install_command(core: State<'_, Core>, tool: Target) -> String {
    core.install_command(tool)
}

// Terminal. Output arrives as raw bytes (an `ArrayBuffer` in JavaScript). A
// closed page makes sends fail; the session is killed separately.

#[tauri::command]
pub async fn pty_spawn(
    core: State<'_, Core>,
    id: String,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<u32>>,
) -> AppResult<PtySessionInfo> {
    core.spawn_shell(
        &id,
        cols,
        rows,
        move |bytes| {
            let _ = on_output.send(InvokeResponseBody::Raw(bytes));
        },
        move |code| {
            let _ = on_exit.send(code);
        },
    )
}

#[tauri::command]
pub async fn pty_spawn_script(
    core: State<'_, Core>,
    script: Script,
    tool: Target,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<u32>>,
) -> AppResult<PtySessionInfo> {
    core.spawn_script(
        script,
        tool,
        cols,
        rows,
        move |bytes| {
            let _ = on_output.send(InvokeResponseBody::Raw(bytes));
        },
        move |code| {
            let _ = on_exit.send(code);
        },
    )
}

#[tauri::command]
pub async fn pty_write(core: State<'_, Core>, session: u32, data: String) -> AppResult<()> {
    core.write_pty(session, &data)
}

#[tauri::command]
pub async fn pty_resize(
    core: State<'_, Core>,
    session: u32,
    cols: u16,
    rows: u16,
) -> AppResult<()> {
    core.resize_pty(session, cols, rows)
}

#[tauri::command]
pub async fn pty_ack(core: State<'_, Core>, session: u32, bytes: usize) -> AppResult<()> {
    core.ack_pty(session, bytes);
    Ok(())
}

#[tauri::command]
pub async fn pty_kill(core: State<'_, Core>, session: u32) -> AppResult<()> {
    core.kill_pty(session);
    Ok(())
}

// AI.

#[tauri::command]
pub async fn ai_key_set(core: State<'_, Core>, provider: Provider, key: String) -> AppResult<()> {
    core.set_ai_key(provider, key).await
}

#[tauri::command]
pub async fn ai_key_delete(core: State<'_, Core>, provider: Provider) -> AppResult<()> {
    core.delete_ai_key(provider).await
}

#[tauri::command]
pub async fn ai_key_status(core: State<'_, Core>) -> AppResult<KeyStatus> {
    core.ai_key_status().await
}

#[tauri::command]
pub async fn config_set_ai(core: State<'_, Core>, ai: AiConfig) -> AppResult<Config> {
    core.set_ai(ai).await
}

#[tauri::command]
pub async fn ai_test_connection(core: State<'_, Core>) -> AppResult<String> {
    core.test_ai_connection().await
}

#[tauri::command]
pub async fn ai_generate_exercise(
    core: State<'_, Core>,
    generation: u32,
    request: GenerateRequest,
    on_event: Channel<GenerationEvent>,
) -> AppResult<ExerciseDraft> {
    core.generate_exercise(generation, request, |e| {
        let _ = on_event.send(e);
    })
    .await
}

#[tauri::command]
pub async fn ai_generate_cases(
    core: State<'_, Core>,
    generation: u32,
    id: String,
    count: u8,
    on_event: Channel<GenerationEvent>,
) -> AppResult<CasesDraft> {
    core.generate_cases(generation, id, count, |e| {
        let _ = on_event.send(e);
    })
    .await
}

#[tauri::command]
pub fn ai_cancel(core: State<'_, Core>, generation: u32) {
    core.cancel_generation(generation);
}
