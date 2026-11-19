//! Estructura de `ejercicio.yaml`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_saphyr::{MessageFormatter, UserMessageFormatter};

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

/// Lee un `ejercicio.yaml`. El error es una sola línea: `línea L, columna C: <motivo>`.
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
        let e = parsear("version: 1\ntitulo: x\ntema Pilas\n").unwrap_err();
        assert!(e.starts_with("línea 3, columna 1: "), "{e}");
        assert!(!e.contains('\n') && !e.contains("-->"), "{e}");
        assert!(!e.contains(" at line "), "{e}");
        assert!(!e.contains('\\'), "las comillas no deben escaparse: {e}");
    }
}
