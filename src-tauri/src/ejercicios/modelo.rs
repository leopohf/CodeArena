//! Estructura de `exercise.yaml`. Las claves del archivo están en inglés
//! (decisión del usuario); los campos en Rust, en español.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_saphyr::{MessageFormatter, UserMessageFormatter};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EjercicioYaml {
    pub version: u32,
    #[serde(rename = "title")]
    pub titulo: String,
    #[serde(rename = "topic")]
    pub tema: String,
    #[serde(rename = "difficulty")]
    pub dificultad: Dificultad,
    #[serde(rename = "statement")]
    pub enunciado: String,
    #[serde(rename = "function")]
    pub funcion: Funcion,
    #[serde(default, rename = "time_limit_ms")]
    pub limite_ms: Option<u64>,
    #[serde(default, rename = "templates")]
    pub plantillas: Option<Plantillas>,
    #[serde(default, rename = "cases")]
    pub casos: Vec<Caso>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dificultad {
    #[serde(rename = "easy")]
    Facil,
    #[serde(rename = "medium")]
    Media,
    #[serde(rename = "hard")]
    Dificil,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Funcion {
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "parameters")]
    pub parametros: Vec<Parametro>,
    #[serde(rename = "returns")]
    pub retorno: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parametro {
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "type")]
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
    #[serde(rename = "input")]
    pub entrada: Vec<Value>,
    #[serde(rename = "expected")]
    pub esperado: Value,
    #[serde(default)]
    pub visible: bool,
}

/// Lee un `exercise.yaml`. El error es una sola línea: `línea L, columna C: <motivo>`.
pub fn parsear(texto: &str) -> Result<EjercicioYaml, String> {
    serde_saphyr::from_str(texto).map_err(|e| describir_error(&e))
}

fn describir_error(e: &serde_saphyr::Error) -> String {
    // El fragmento de código del renderizador no se ve bien en la interfaz;
    // el motivo lo da el parser (en inglés) y la ubicación la añadimos aquí.
    // Sin caracteres de control: el texto viene en parte del propio YAML.
    let motivo: String = UserMessageFormatter
        .format_message(e.without_snippet())
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match e.location() {
        Some(l) => format!("línea {}, columna {}: {motivo}", l.line(), l.column()),
        None => motivo,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_de_parseo_indica_linea_y_columna_sin_fragmento() {
        let e = parsear("version: 1\ntitle: x\ntopic Pilas\n").unwrap_err();
        assert!(e.starts_with("línea 3, columna 1: "), "{e}");
        assert!(!e.contains('\n') && !e.contains("-->"), "{e}");
        assert!(!e.contains(" at line "), "{e}");
        assert!(!e.contains('\\'), "las comillas no deben escaparse: {e}");
    }
}
