//! Comandos Tauri de ejercicios.

use tauri::State;

use super::carga::{listar, ResumenEjercicio};
use crate::error::Resultado;
use crate::estado::EstadoApp;

#[tauri::command]
pub fn ejercicios_listar(estado: State<'_, EstadoApp>) -> Resultado<Vec<ResumenEjercicio>> {
    listar(&estado.config().carpeta_ejercicios)
}
