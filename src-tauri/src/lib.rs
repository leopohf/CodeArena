mod config;
mod ejercicios;
mod error;
mod estado;

use std::sync::Mutex;

use tauri::path::BaseDirectory;
use tauri::{App, Manager};

use crate::config::{cargar_o_crear, carpeta_por_defecto};
use crate::ejercicios::ejemplos::preparar_carpeta;
use crate::estado::EstadoApp;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            preparar(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config::comandos::config_obtener,
            ejercicios::comandos::ejercicios_listar,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar CodeArena");
}

/// Carga la configuración y, en el primer arranque, copia los ejemplos.
fn preparar(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let rutas = app.path();
    let home = rutas.home_dir()?;
    let documentos = rutas.document_dir().ok();
    let config = cargar_o_crear(
        &rutas.app_config_dir()?,
        carpeta_por_defecto(&home, documentos.as_deref()),
    )?;
    let ejemplos = rutas.resolve("ejemplos", BaseDirectory::Resource)?;
    // Si falla, la app arranca igual: el listado mostrará el error de la carpeta.
    if let Err(e) = preparar_carpeta(&config.carpeta_ejercicios, &ejemplos) {
        eprintln!("No se pudo preparar la carpeta de ejercicios: {e}");
    }
    app.manage(EstadoApp {
        config: Mutex::new(config),
    });
    Ok(())
}
