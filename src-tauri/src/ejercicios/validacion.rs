//! Reglas de validación de `exercise.yaml` (diseño §5). Las rutas de los
//! mensajes usan las claves del archivo (en inglés); el texto, en español.

use std::collections::HashSet;

use super::modelo::EjercicioYaml;
use super::tipos::TipoDato;

/// Palabras reservadas de Java y TypeScript: no sirven como nombre de función
/// ni de parámetro porque el código generado no compilaría en alguno de los dos.
const RESERVADAS: &[&str] = &[
    // Java
    "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class",
    "const", "continue", "default", "do", "double", "else", "enum", "extends", "final",
    "finally", "float", "for", "goto", "if", "implements", "import", "instanceof", "int",
    "interface", "long", "native", "new", "package", "private", "protected", "public",
    "return", "short", "static", "strictfp", "super", "switch", "synchronized", "this",
    "throw", "throws", "transient", "try", "void", "volatile", "while", "var", "record",
    "yield", "true", "false", "null",
    // TypeScript
    "await", "debugger", "delete", "export", "function", "in", "let", "of", "typeof",
    "with", "any", "number", "string", "symbol", "undefined",
];

const LIMITE_MS_MIN: u64 = 100;
const LIMITE_MS_MAX: u64 = 10_000;

/// Devuelve los problemas del ejercicio como `"<ruta>: <problema>"`.
/// Vacío significa válido.
pub fn validar(e: &EjercicioYaml) -> Vec<String> {
    let mut errores = Vec::new();

    if e.version != 1 {
        errores.push("version: debe ser 1".to_string());
    }
    for (campo, valor) in [
        ("title", &e.titulo),
        ("topic", &e.tema),
        ("statement", &e.enunciado),
    ] {
        if valor.trim().is_empty() {
            errores.push(format!("{campo}: no puede estar vacío"));
        }
    }

    if let Some(problema) = problema_de_identificador(&e.funcion.nombre) {
        errores.push(format!("function.name: {problema}"));
    }

    let mut vistos = HashSet::new();
    let mut tipos_parametros = Vec::with_capacity(e.funcion.parametros.len());
    for (i, p) in e.funcion.parametros.iter().enumerate() {
        let ruta = format!("function.parameters[{i}]");
        if let Some(problema) = problema_de_identificador(&p.nombre) {
            errores.push(format!("{ruta}.name: {problema}"));
        } else if !vistos.insert(p.nombre.as_str()) {
            errores.push(format!("{ruta}.name: «{}» repetido", p.nombre));
        }
        match p.tipo.parse::<TipoDato>() {
            Ok(t) => tipos_parametros.push(Some(t)),
            Err(problema) => {
                errores.push(format!("{ruta}.type: {problema}"));
                tipos_parametros.push(None);
            }
        }
    }
    let retorno = match e.funcion.retorno.parse::<TipoDato>() {
        Ok(t) => Some(t),
        Err(problema) => {
            errores.push(format!("function.returns: {problema}"));
            None
        }
    };

    if let Some(limite) = e.limite_ms {
        if !(LIMITE_MS_MIN..=LIMITE_MS_MAX).contains(&limite) {
            errores.push(format!(
                "time_limit_ms: debe estar entre {LIMITE_MS_MIN} y {LIMITE_MS_MAX}"
            ));
        }
    }

    for (i, caso) in e.casos.iter().enumerate() {
        let ruta = format!("cases[{i}]");
        if caso.entrada.len() != tipos_parametros.len() {
            errores.push(format!(
                "{ruta}.input: se esperaban {} valores y hay {}",
                tipos_parametros.len(),
                caso.entrada.len()
            ));
        } else {
            for (j, (valor, tipo)) in caso.entrada.iter().zip(&tipos_parametros).enumerate() {
                // Sin tipo válido no hay contra qué comprobar: ya se informó arriba.
                if let Some(tipo) = tipo {
                    if let Err(problema) = tipo.comprobar(valor, &format!("{ruta}.input[{j}]")) {
                        errores.push(problema);
                    }
                }
            }
        }
        if let Some(retorno) = &retorno {
            if let Err(problema) = retorno.comprobar(&caso.esperado, &format!("{ruta}.expected")) {
                errores.push(problema);
            }
        }
    }

    errores
}

fn problema_de_identificador(nombre: &str) -> Option<String> {
    let mut chars = nombre.chars();
    let valido = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valido {
        Some(format!("«{nombre}» no es un identificador válido"))
    } else if RESERVADAS.contains(&nombre) {
        Some(format!("«{nombre}» es una palabra reservada"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ejercicios::fixtures::base;
    use crate::ejercicios::modelo::parsear;

    fn errores(yaml: &str) -> Vec<String> {
        validar(&parsear(yaml).unwrap())
    }

    #[test]
    fn yaml_valido_no_tiene_errores() {
        assert_eq!(errores(&base()), Vec::<String>::new());
    }

    #[test]
    fn campo_desconocido_es_error_de_parseo() {
        let e = parsear(&format!("{}author: yo\n", base())).unwrap_err();
        assert!(e.contains("author"), "{e}");
    }

    #[test]
    fn dificultad_invalida_es_error_de_parseo() {
        assert!(parsear(&base().replace("difficulty: medium", "difficulty: extreme")).is_err());
    }

    #[test]
    fn version_distinta_de_1() {
        assert_eq!(
            errores(&base().replace("version: 1", "version: 2")),
            vec!["version: debe ser 1"]
        );
    }

    #[test]
    fn titulo_vacio() {
        assert_eq!(
            errores(&base().replace("title: Paréntesis balanceados", "title: \"  \"")),
            vec!["title: no puede estar vacío"]
        );
    }

    #[test]
    fn nombre_de_funcion_reservado() {
        assert_eq!(
            errores(&base().replace("name: esBalanceada", "name: class")),
            vec!["function.name: «class» es una palabra reservada"]
        );
    }

    #[test]
    fn nombre_de_parametro_invalido() {
        assert_eq!(
            errores(&base().replace("name: s,", "name: 2s,")),
            vec!["function.parameters[0].name: «2s» no es un identificador válido"]
        );
    }

    #[test]
    fn parametros_repetidos() {
        let yaml = base()
            .replace(
                "- { name: s, type: string }",
                "- { name: s, type: string }\n    - { name: s, type: int }",
            )
            .replace("[\"()\"]", "[\"()\", 1]")
            .replace("[\"((\"]", "[\"((\", 2]");
        assert_eq!(
            errores(&yaml),
            vec!["function.parameters[1].name: «s» repetido"]
        );
    }

    #[test]
    fn tipo_desconocido() {
        assert_eq!(
            errores(&base().replace("returns: boolean", "returns: bool")),
            vec!["function.returns: tipo desconocido «bool»"]
        );
    }

    #[test]
    fn limite_fuera_de_rango() {
        assert_eq!(
            errores(&format!("{}time_limit_ms: 50\n", base())),
            vec!["time_limit_ms: debe estar entre 100 y 10000"]
        );
    }

    #[test]
    fn caso_con_aridad_incorrecta() {
        assert_eq!(
            errores(&base().replace("[\"()\"]", "[\"()\", \"x\"]")),
            vec!["cases[0].input: se esperaban 1 valores y hay 2"]
        );
    }

    #[test]
    fn caso_con_tipo_incorrecto() {
        assert_eq!(
            errores(&base().replace("expected: true", "expected: \"si\"")),
            vec!["cases[0].expected: se esperaba boolean"]
        );
    }

    #[test]
    fn sin_casos_es_valido() {
        let yaml = base();
        let sin_casos = &yaml[..yaml.find("cases:").unwrap()];
        assert_eq!(errores(&format!("{sin_casos}cases: []\n")), Vec::<String>::new());
        assert_eq!(errores(sin_casos), Vec::<String>::new());
    }

    #[test]
    fn int_fuera_de_rango_en_caso() {
        let yaml = base()
            .replace("{ name: s, type: string }", "{ name: n, type: int }")
            .replace("[\"()\"]", "[3000000000]")
            .replace("[\"((\"]", "[1]");
        assert_eq!(
            errores(&yaml),
            vec!["cases[0].input[0]: se esperaba int"]
        );
    }
}
