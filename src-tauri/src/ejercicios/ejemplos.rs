//! Ejercicios de ejemplo incluidos en la app y preparación de la carpeta.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, Resultado};

/// Deja lista la carpeta de ejercicios. Si no existe, la crea (con sus
/// padres), copia en ella cada subcarpeta de `ejemplos` y devuelve `true`.
/// Si ya existe como directorio no toca nada y devuelve `false`.
///
/// La copia se hace en una carpeta temporal hermana que se renombra al final:
/// si algo falla no queda una carpeta a medias que impediría reintentarlo en
/// el siguiente arranque.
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
    if !ejemplos.is_dir() {
        return Err(AppError::Config(format!(
            "no se encuentran los ejercicios de ejemplo en «{}»",
            ejemplos.display()
        )));
    }
    let temporal = ruta_temporal(carpeta)?;
    if temporal.exists() {
        // Resto de un intento anterior interrumpido; es nuestra, se puede borrar.
        fs::remove_dir_all(&temporal)?;
    }
    let resultado = copiar_ejemplos(ejemplos, &temporal).and_then(|()| {
        fs::rename(&temporal, carpeta)?;
        Ok(())
    });
    if resultado.is_err() {
        let _ = fs::remove_dir_all(&temporal);
    }
    resultado.map(|()| true)
}

/// `<padre>/.<nombre>.preparando`, en el mismo sistema de archivos que `carpeta`
/// para que el renombrado final sea atómico.
fn ruta_temporal(carpeta: &Path) -> Resultado<PathBuf> {
    match (carpeta.parent(), carpeta.file_name()) {
        (Some(padre), Some(nombre)) => {
            fs::create_dir_all(padre)?;
            Ok(padre.join(format!(".{}.preparando", nombre.to_string_lossy())))
        }
        _ => Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es válida",
            carpeta.display()
        ))),
    }
}

fn copiar_ejemplos(ejemplos: &Path, destino: &Path) -> Resultado<()> {
    fs::create_dir_all(destino)?;
    for entrada in fs::read_dir(ejemplos)? {
        let entrada = entrada?;
        if entrada.file_type()?.is_dir() {
            copiar_directorio(&entrada.path(), &destino.join(entrada.file_name()))?;
        }
    }
    Ok(())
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
    fn preparar_carpeta_sin_ejemplos_no_deja_carpeta_a_medias() {
        let dir = tempfile::tempdir().unwrap();
        let carpeta = dir.path().join("ejercicios");
        assert!(preparar_carpeta(&carpeta, &dir.path().join("no-existe")).is_err());
        assert!(!carpeta.exists(), "no debe quedar una carpeta vacía");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "ni temporales");
    }

    #[test]
    fn preparar_carpeta_reemplaza_temporal_previo() {
        let dir = tempfile::tempdir().unwrap();
        let ejemplos = ejemplos_de_prueba(dir.path());
        let carpeta = dir.path().join("ejercicios");
        let temporal = dir.path().join(".ejercicios.preparando");
        fs::create_dir_all(temporal.join("basura")).unwrap();
        assert!(preparar_carpeta(&carpeta, &ejemplos).unwrap());
        assert!(carpeta.join("a").join(ARCHIVO_EJERCICIO).is_file());
        assert!(!carpeta.join("basura").exists());
        assert!(!temporal.exists());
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
