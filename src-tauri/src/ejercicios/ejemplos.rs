//! Ejercicios de ejemplo incluidos en la app y preparación de la carpeta.

use std::fs;
use std::path::Path;

use crate::error::{AppError, Resultado};

/// Deja lista la carpeta de ejercicios. Si no existe, la crea (con sus
/// padres), copia en ella cada subcarpeta de `ejemplos` y devuelve `true`.
/// Si ya existe como directorio no toca nada y devuelve `false`.
pub fn preparar_carpeta(carpeta: &Path, ejemplos: &Path) -> Resultado<bool> {
    if carpeta.exists() {
        if carpeta.is_dir() {
            return Ok(false);
        }
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es un directorio",
            carpeta.display()
        )));
    }
    fs::create_dir_all(carpeta)?;
    for entrada in fs::read_dir(ejemplos)? {
        let entrada = entrada?;
        if entrada.file_type()?.is_dir() {
            copiar_directorio(&entrada.path(), &carpeta.join(entrada.file_name()))?;
        }
    }
    Ok(true)
}

/// Copia `origen` en `destino` recursivamente.
fn copiar_directorio(origen: &Path, destino: &Path) -> Resultado<()> {
    fs::create_dir_all(destino)?;
    for entrada in fs::read_dir(origen)? {
        let entrada = entrada?;
        let ruta = entrada.path();
        let tipo = entrada.file_type()?;
        if tipo.is_dir() {
            copiar_directorio(&ruta, &destino.join(entrada.file_name()))?;
        } else if tipo.is_file() {
            fs::copy(&ruta, destino.join(entrada.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ejercicios::carga::{listar, ARCHIVO_EJERCICIO};
    use crate::error::AppError;
    use std::fs;
    use std::path::PathBuf;

    fn ejemplos_incluidos() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos")
    }

    /// Crea una carpeta de ejemplos con un ejercicio `a`.
    fn ejemplos_de_prueba(dir: &Path) -> PathBuf {
        let ejemplos = dir.join("ejemplos");
        fs::create_dir_all(ejemplos.join("a")).unwrap();
        fs::write(ejemplos.join("a").join(ARCHIVO_EJERCICIO), "contenido").unwrap();
        ejemplos
    }

    #[test]
    fn ejemplos_incluidos_son_validos() {
        let lista = listar(&ejemplos_incluidos()).unwrap();
        assert_eq!(lista.len(), 6);
        for resumen in &lista {
            assert!(resumen.errores.is_empty(), "{}: {:?}", resumen.id, resumen.errores);
        }
    }

    #[test]
    fn preparar_carpeta_crea_y_copia_ejemplos() {
        let dir = tempfile::tempdir().unwrap();
        let ejemplos = ejemplos_de_prueba(dir.path());
        let carpeta = dir.path().join("usuario").join("ejercicios");

        assert!(preparar_carpeta(&carpeta, &ejemplos).unwrap());
        assert_eq!(
            fs::read_to_string(carpeta.join("a").join(ARCHIVO_EJERCICIO)).unwrap(),
            "contenido"
        );
    }

    #[test]
    fn preparar_carpeta_no_toca_carpeta_existente() {
        let dir = tempfile::tempdir().unwrap();
        let ejemplos = ejemplos_de_prueba(dir.path());
        let carpeta = dir.path().join("ejercicios");
        fs::create_dir_all(&carpeta).unwrap();
        fs::write(carpeta.join("previo.txt"), "mío").unwrap();

        assert!(!preparar_carpeta(&carpeta, &ejemplos).unwrap());
        assert_eq!(fs::read_to_string(carpeta.join("previo.txt")).unwrap(), "mío");
        assert!(!carpeta.join("a").exists());
    }

    #[test]
    fn preparar_carpeta_falla_si_es_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let ejemplos = ejemplos_de_prueba(dir.path());
        let carpeta = dir.path().join("ejercicios");
        fs::write(&carpeta, "no soy carpeta").unwrap();

        match preparar_carpeta(&carpeta, &ejemplos) {
            Err(AppError::Config(mensaje)) => assert_eq!(
                mensaje,
                format!("la carpeta de ejercicios «{}» no es un directorio", carpeta.display())
            ),
            otro => panic!("se esperaba AppError::Config, llegó {otro:?}"),
        }
        assert_eq!(fs::read_to_string(&carpeta).unwrap(), "no soy carpeta");
    }
}
