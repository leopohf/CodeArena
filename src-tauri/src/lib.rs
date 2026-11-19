mod config;
mod error;
mod exercises;
mod state;

use std::sync::Mutex;

use tauri::path::BaseDirectory;
use tauri::{App, Manager};

use crate::config::{default_folder, initial_config};
use crate::exercises::samples::prepare_folder;
use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            setup_app(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config::commands::config_get,
            exercises::commands::exercise_get,
            exercises::commands::exercises_list,
        ])
        .run(tauri::generate_context!())
        .expect("error while starting CodeArena");
}

/// Loads the configuration and, on first launch, copies the samples.
fn setup_app(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let paths = app.path();
    let home = paths.home_dir()?;
    let documents = paths.document_dir().ok();
    let config = initial_config(
        &paths.app_config_dir()?,
        default_folder(&home, documents.as_deref()),
    );
    let samples = paths.resolve("samples", BaseDirectory::Resource)?;
    // If this fails the app still starts: the list will show the folder error.
    if let Err(e) = prepare_folder(&config.exercises_folder, &samples) {
        eprintln!("Could not prepare the exercises folder: {e}");
    }
    app.manage(AppState {
        config: Mutex::new(config),
    });
    Ok(())
}
