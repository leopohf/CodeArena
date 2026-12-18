mod ai;
mod blocking;
mod config;
mod environment;
mod error;
mod execution;
mod exercises;
mod files;
mod progress;
mod pty;
mod state;

use std::sync::Mutex;

use tauri::path::BaseDirectory;
use tauri::webview::PageLoadEvent;
use tauri::{App, Manager, RunEvent, WindowEvent};

use crate::config::appearance::apply_to_window;
use crate::config::{default_folder, initial_config};
use crate::exercises::samples::prepare_folder;
use crate::progress::store::ProgressStore;
use crate::pty::manager::PtyManager;
use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            setup_app(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ai::cancel::ai_cancel,
            ai::commands::ai_generate_cases,
            ai::commands::ai_generate_exercise,
            ai::commands::ai_key_delete,
            ai::commands::ai_key_set,
            ai::commands::ai_key_status,
            ai::commands::ai_test_connection,
            ai::commands::config_set_ai,
            config::commands::config_get,
            config::commands::config_clear_shell,
            config::commands::config_clear_tool_path,
            config::commands::config_pick_exercises_folder,
            config::commands::config_pick_java_home,
            config::commands::config_pick_node,
            config::commands::config_pick_shell,
            config::commands::config_set_appearance,
            config::commands::config_set_language,
            config::commands::config_set_name,
            environment::commands::environment_install_command,
            environment::commands::environment_status,
            execution::commands::solution_cancel,
            execution::commands::solution_run,
            exercises::commands::exercise_add_cases,
            exercises::commands::exercise_create,
            exercises::commands::exercise_get,
            exercises::commands::exercises_list,
            exercises::commands::solution_read,
            exercises::commands::solution_write,
            progress::attempts::attempts_list,
            progress::commands::progress_export,
            progress::commands::progress_get,
            pty::commands::pty_ack,
            pty::commands::pty_kill,
            pty::commands::pty_resize,
            pty::commands::pty_spawn,
            pty::commands::pty_spawn_script,
            pty::commands::pty_write,
        ])
        // No shell may outlive its window, its page or the app. A reload
        // (⌘R, dev full reload) starts a new page whose code knows nothing
        // of the old sessions.
        .on_page_load(|webview, payload| match payload.event() {
            PageLoadEvent::Started => {
                if let Some(ptys) = webview.try_state::<PtyManager>() {
                    ptys.kill_all();
                }
            }
            PageLoadEvent::Finished => {}
        })
        .on_window_event(|window, event| {
            // Sessions belong to the main window (the only one today).
            if let WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    window.state::<PtyManager>().kill_all();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while starting CodeArena")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<PtyManager>().kill_all();
            }
        });
}

/// Loads the configuration and, on first launch, copies the samples.
fn setup_app(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let paths = app.path();
    let home = paths.home_dir()?;
    let documents = paths.document_dir().ok();
    let config_dir = paths.app_config_dir()?;
    let config = initial_config(&config_dir, default_folder(&home, documents.as_deref()));
    let samples = paths.resolve("samples", BaseDirectory::Resource)?;
    // If this fails the app still starts: the list will show the folder error.
    if let Err(e) = prepare_folder(&config.exercises_folder, &samples) {
        eprintln!("Could not prepare the exercises folder: {e}");
    }
    app.manage(std::sync::Arc::new(ProgressStore::new(
        &paths.app_data_dir()?,
    )));
    app.manage(std::sync::Arc::new(
        crate::progress::attempts::AttemptStore::new(&paths.app_data_dir()?),
    ));
    app.manage(PtyManager::default());
    app.manage(crate::ai::cancel::Generations::default());
    app.manage::<std::sync::Arc<dyn crate::ai::secrets::SecretStore>>(std::sync::Arc::new(
        crate::ai::secrets::KeyringStore,
    ));
    app.manage(std::sync::Arc::new(
        crate::execution::commands::RunRegistry::default(),
    ));
    if let Some(window) = app.get_webview_window("main") {
        // Created hidden so it appears already painted for the theme (no
        // dark flash in light mode); the page draws over the same colour.
        apply_to_window(&window, config.appearance.theme);
        let _ = window.show();
    }
    app.manage(AppState {
        config: Mutex::new(config),
        config_dir,
    });
    Ok(())
}
