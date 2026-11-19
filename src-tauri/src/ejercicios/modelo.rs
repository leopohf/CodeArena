//! Estructura de `ejercicio.yaml`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Tiempo por caso cuando el ejercicio no indica `limite_ms`.
pub const LIMITE_MS_POR_DEFECTO: u64 = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EjercicioYaml {
    pub version: u32,
    pub titulo: String,
    pub tema: String,
    pub dificultad: Dificultad,
    pub enunciado: String,
    pub funcion: Funcion,
    #[serde(default)]
    pub limite_ms: Option<u64>,
    #[serde(default)]
    pub plantillas: Option<Plantillas>,
    #[serde(default)]
    pub casos: Vec<Caso>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dificultad {
    Facil,
    Media,
    Dificil,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Funcion {
    pub nombre: String,
    pub parametros: Vec<Parametro>,
    pub retorno: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parametro {
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plantillas {
    #[serde(default)]
    pub java: Option<String>,
    #[serde(default)]
    pub typescript: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caso {
    pub entrada: Vec<Value>,
    pub esperado: Value,
    #[serde(default)]
    pub visible: bool,
}

/// Lee un `ejercicio.yaml`. El error es legible e incluye línea y columna.
pub fn parsear(texto: &str) -> Result<EjercicioYaml, String> {
    serde_saphyr::from_str(texto).map_err(|e| e.to_string())
}
