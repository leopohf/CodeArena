//! Lectura de los ejercicios de la carpeta del usuario.

use std::fs;
use std::path::Path;

use serde::Serialize;

use super::modelo::{parsear, Dificultad};
use super::validacion::validar;
use crate::error::{AppError, Resultado};

pub const ARCHIVO_EJERCICIO: &str = "ejercicio.yaml";
/// Tamaño máximo de `ejercicio.yaml`; protege contra archivos accidentales.
pub const TAMANO_MAXIMO: u64 = 1024 * 1024;

/// Lo que el listado necesita de cada ejercicio.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResumenEjercicio {
    pub id: String,
    pub titulo: String,
    pub tema: String,
    pub dificultad: Option<Dificultad>,
    pub num_casos: usize,
    pub errores: Vec<String>,
}

/// Resume cada subcarpeta de `carpeta` que tenga `ejercicio.yaml`, ordenadas
/// por id. Los problemas de un ejercicio van en su `errores`; solo falla si
/// no se puede leer `carpeta`.
pub fn listar(carpeta: &Path) -> Resultado<Vec<ResumenEjercicio>> {
    if !carpeta.exists() {
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no existe",
            carpeta.display()
        )));
    }
    if !carpeta.is_dir() {
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es un directorio",
            carpeta.display()
        )));
    }
    let mut resumenes = Vec::new();
    for entrada in fs::read_dir(carpeta)? {
        let entrada = entrada?;
        let Ok(id) = entrada.file_name().into_string() else {
            continue;
        };
        let ruta = entrada.path().join(ARCHIVO_EJERCICIO);
        if id.starts_with('.') || !entrada.path().is_dir() || !ruta.is_file() {
            continue;
        }
        resumenes.push(resumir(id, &ruta));
    }
    resumenes.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(resumenes)
}

fn resumir(id: String, ruta: &Path) -> ResumenEjercicio {
    match leer(ruta).and_then(|texto| parsear(&texto)) {
        Ok(e) => ResumenEjercicio {
            errores: validar(&e),
            id,
            titulo: e.titulo,
            tema: e.tema,
            dificultad: Some(e.dificultad),
            num_casos: e.casos.len(),
        },
        Err(problema) => ResumenEjercicio {
            titulo: id.clone(),
            id,
            tema: String::new(),
            dificultad: None,
            num_casos: 0,
            errores: vec![format!("{ARCHIVO_EJERCICIO}: {problema}")],
        },
    }
}

fn leer(ruta: &Path) -> Result<String, String> {
    let tamano = fs::metadata(ruta).map_err(|e| e.to_string())?.len();
    if tamano > TAMANO_MAXIMO {
        return Err("supera 1 MB".to_string());
    }
    let bytes = fs::read(ruta).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "no es texto UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ejercicios::fixtures::base;
    use crate::ejercicios::modelo::Dificultad;
    use std::fs;

    fn escribir(dir: &Path, id: &str, contenido: &[u8]) {
        fs::create_dir_all(dir.join(id)).unwrap();
        fs::write(dir.join(id).join(ARCHIVO_EJERCICIO), contenido).unwrap();
    }

    #[test]
    fn listar_devuelve_resumen_de_ejercicio_valido() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "parentesis", base().as_bytes());
        assert_eq!(
            listar(dir.path()).unwrap(),
            vec![ResumenEjercicio {
                id: "parentesis".into(),
                titulo: "Paréntesis balanceados".into(),
                tema: "Pilas".into(),
                dificultad: Some(Dificultad::Media),
                num_casos: 2,
                errores: vec![],
            }]
        );
    }

    #[test]
    fn listar_incluye_ejercicio_roto_con_errores() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "a", base().as_bytes());
        escribir(dir.path(), "b", b"titulo: [sin cerrar");
        let lista = listar(dir.path()).unwrap();
        assert_eq!(lista.len(), 2);
        let b = &lista[1];
        assert_eq!((b.id.as_str(), b.titulo.as_str(), b.tema.as_str()), ("b", "b", ""));
        assert_eq!(b.dificultad, None);
        assert_eq!(b.errores.len(), 1);
        assert!(b.errores[0].starts_with("ejercicio.yaml: "), "{:?}", b.errores);
    }

    #[test]
    fn listar_incluye_errores_de_validacion() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "a", base().replace("version: 1", "version: 2").as_bytes());
        let a = &listar(dir.path()).unwrap()[0];
        assert_eq!(a.titulo, "Paréntesis balanceados");
        assert_eq!(a.errores, vec!["version: debe ser 1"]);
    }

    #[test]
    fn listar_ignora_ocultas_y_sin_yaml() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), ".git", base().as_bytes());
        fs::create_dir_all(dir.path().join("notas")).unwrap();
        fs::write(dir.path().join("suelto.yaml"), base()).unwrap();
        assert_eq!(listar(dir.path()).unwrap(), vec![]);
    }

    #[test]
    fn listar_rechaza_yaml_mayor_de_1mb() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "a", &vec![b'#'; TAMANO_MAXIMO as usize + 1]);
        assert_eq!(listar(dir.path()).unwrap()[0].errores, vec!["ejercicio.yaml: supera 1 MB"]);
    }

    #[test]
    fn listar_rechaza_yaml_no_utf8() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "a", &[0xff, 0xfe]);
        assert_eq!(
            listar(dir.path()).unwrap()[0].errores,
            vec!["ejercicio.yaml: no es texto UTF-8"]
        );
    }

    #[test]
    fn listar_ordena_por_id() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "b", base().as_bytes());
        escribir(dir.path(), "a", base().as_bytes());
        let ids: Vec<_> = listar(dir.path()).unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, vec!["a", "b"]);
    }

    #[test]
    fn listar_carpeta_inexistente_nombra_la_ruta() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("no");
        let Err(AppError::Config(m)) = listar(&ruta) else {
            panic!("se esperaba AppError::Config");
        };
        assert_eq!(m, format!("la carpeta de ejercicios «{}» no existe", ruta.display()));
    }

    #[test]
    fn listar_carpeta_que_es_archivo_nombra_la_ruta() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("archivo");
        fs::write(&ruta, "x").unwrap();
        let Err(AppError::Config(m)) = listar(&ruta) else {
            panic!("se esperaba AppError::Config");
        };
        assert_eq!(
            m,
            format!("la carpeta de ejercicios «{}» no es un directorio", ruta.display())
        );
    }

    #[test]
    fn resumen_se_serializa_en_camel_case() {
        let dir = tempfile::tempdir().unwrap();
        escribir(dir.path(), "a", base().as_bytes());
        let v = serde_json::to_value(&listar(dir.path()).unwrap()[0]).unwrap();
        assert_eq!(v["numCasos"], 2);
        assert_eq!(v["dificultad"], "media");
    }
}
