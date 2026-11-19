//! Ajustes de la app en `config.json` (directorio de configuración de la app).

pub mod comandos;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Resultado};

pub const ARCHIVO_CONFIG: &str = "config.json";

/// Ajustes persistentes. Los campos que se añadan llevarán `#[serde(default)]`
/// para seguir leyendo archivos antiguos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub carpeta_ejercicios: PathBuf,
}

/// Lee la configuración o crea una con `carpeta_por_defecto`. Un archivo
/// ilegible se aparta como `config.json.invalido` en vez de perderse.
pub fn cargar_o_crear(dir_config: &Path, carpeta_por_defecto: PathBuf) -> Resultado<Config> {
    let ruta = dir_config.join(ARCHIVO_CONFIG);
    if ruta.is_file() {
        match serde_json::from_str(&fs::read_to_string(&ruta)?) {
            Ok(config) => return Ok(config),
            Err(_) => fs::rename(&ruta, dir_config.join(format!("{ARCHIVO_CONFIG}.invalido")))?,
        }
    }
    let config = Config {
        carpeta_ejercicios: carpeta_por_defecto,
    };
    guardar(dir_config, &config)?;
    Ok(config)
}

/// Escritura atómica: un corte a mitad no deja un `config.json` truncado.
pub fn guardar(dir_config: &Path, config: &Config) -> Resultado<()> {
    fs::create_dir_all(dir_config)?;
    let temporal = dir_config.join(format!("{ARCHIVO_CONFIG}.tmp"));
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| AppError::Config(format!("no se pudo guardar la configuración: {e}")))?;
    fs::write(&temporal, json)?;
    fs::rename(&temporal, dir_config.join(ARCHIVO_CONFIG))?;
    Ok(())
}

/// `~/CodeArena/ejercicios`; en Windows, dentro de Documentos.
pub fn carpeta_por_defecto(home: &Path, documentos: Option<&Path>) -> PathBuf {
    let base = if cfg!(windows) {
        documentos.unwrap_or(home)
    } else {
        home
    };
    base.join("CodeArena").join("ejercicios")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn crea_config_por_defecto_si_no_existe() {
        let dir = tempfile::tempdir().unwrap();
        let dir_config = dir.path().join("cfg");
        let c = cargar_o_crear(&dir_config, PathBuf::from("/e")).unwrap();
        assert_eq!(c, Config { carpeta_ejercicios: PathBuf::from("/e") });
        let guardada: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir_config.join(ARCHIVO_CONFIG)).unwrap())
                .unwrap();
        assert_eq!(guardada["carpetaEjercicios"], "/e");
    }

    #[test]
    fn lee_config_existente() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(ARCHIVO_CONFIG),
            r#"{"carpetaEjercicios":"/mis/ejercicios"}"#,
        )
        .unwrap();
        let c = cargar_o_crear(dir.path(), PathBuf::from("/e")).unwrap();
        assert_eq!(c.carpeta_ejercicios, PathBuf::from("/mis/ejercicios"));
    }

    #[test]
    fn config_corrupta_se_aparta_y_se_recrea() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(ARCHIVO_CONFIG), "{ roto").unwrap();
        let c = cargar_o_crear(dir.path(), PathBuf::from("/e")).unwrap();
        assert_eq!(c.carpeta_ejercicios, PathBuf::from("/e"));
        assert_eq!(
            fs::read_to_string(dir.path().join("config.json.invalido")).unwrap(),
            "{ roto"
        );
        assert!(dir.path().join(ARCHIVO_CONFIG).is_file());
    }

    #[test]
    fn guardar_y_volver_a_cargar_es_identico() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config { carpeta_ejercicios: PathBuf::from("/a/b c/ñ") };
        guardar(dir.path(), &c).unwrap();
        assert_eq!(cargar_o_crear(dir.path(), PathBuf::from("/otra")).unwrap(), c);
        assert!(!dir.path().join("config.json.tmp").exists());
    }

    #[cfg(not(windows))]
    #[test]
    fn carpeta_por_defecto_en_unix() {
        assert_eq!(
            carpeta_por_defecto(Path::new("/h"), Some(Path::new("/h/Documents"))),
            PathBuf::from("/h/CodeArena/ejercicios")
        );
    }
}
