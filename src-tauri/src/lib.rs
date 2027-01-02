//! The Tauri interface over `codearena-core`.

mod commands;
mod window;

use std::sync::Arc;

use codearena_core::ai::secrets::KeyringStore;
use codearena_core::{Core, Paths};
use tauri::path::BaseDirectory;
use tauri::webview::PageLoadEvent;
use tauri::{App, Manager, RunEvent, WindowEvent};

use crate::window::apply_to_window;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            setup_app(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ai_cancel,
            commands::ai_generate_cases,
            commands::ai_generate_exercise,
            commands::ai_key_delete,
            commands::ai_key_set,
            commands::ai_key_status,
            commands::ai_test_connection,
            commands::config_set_ai,
            commands::config_get,
            commands::config_clear_shell,
            commands::config_clear_tool_path,
            commands::config_pick_exercises_folder,
            commands::config_pick_java_home,
            commands::config_pick_node,
            commands::config_pick_shell,
            commands::config_set_appearance,
            commands::config_set_language,
            commands::config_set_name,
            commands::environment_install_command,
            commands::environment_status,
            commands::solution_cancel,
            commands::solution_run,
            commands::exercise_add_cases,
            commands::exercise_create,
            commands::exercise_get,
            commands::exercises_list,
            commands::solution_read,
            commands::solution_write,
            commands::attempts_list,
            commands::progress_export,
            commands::progress_get,
            commands::pty_ack,
            commands::pty_kill,
            commands::pty_resize,
            commands::pty_spawn,
            commands::pty_spawn_script,
            commands::pty_write,
        ])
        // No shell may outlive its window, its page or the app. A reload
        // (⌘R, dev full reload) starts a new page whose code knows nothing
        // of the old sessions.
        .on_page_load(|webview, payload| match payload.event() {
            PageLoadEvent::Started => {
                if let Some(core) = webview.try_state::<Core>() {
                    core.kill_ptys();
                }
            }
            PageLoadEvent::Finished => {}
        })
        .on_window_event(|window, event| {
            // Sessions belong to the main window (the only one today).
            if let WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    window.state::<Core>().shutdown();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while starting CodeArena")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Core>().shutdown();
            }
        });
}

/// Opens the backend on the system's folders and shows the window.
fn setup_app(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let paths = app.path();
    let core = Core::open(
        Paths {
            home: paths.home_dir()?,
            documents: paths.document_dir().ok(),
            config_dir: paths.app_config_dir()?,
            data_dir: paths.app_data_dir()?,
            samples: paths.resolve("samples", BaseDirectory::Resource)?,
            scripts: paths.resolve("scripts", BaseDirectory::Resource)?,
        },
        Arc::new(KeyringStore),
    );
    let theme = core.config().appearance.theme;
    app.manage(core);
    if let Some(window) = app.get_webview_window("main") {
        // Created hidden so it appears already painted for the theme (no
        // dark flash in light mode); the page draws over the same colour.
        apply_to_window(&window, theme);
        let _ = window.show();
    }
    Ok(())
}
