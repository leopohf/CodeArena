//! Comandos Tauri de configuración.

use tauri::State;

use super::Config;
use crate::error::Resultado;
use crate::estado::EstadoApp;

#[tauri::command]
pub fn config_obtener(estado: State<'_, EstadoApp>) -> Resultado<Config> {
    Ok(estado.config())
}
