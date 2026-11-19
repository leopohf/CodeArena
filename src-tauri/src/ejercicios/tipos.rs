//! Tipos de datos admitidos en la firma de un ejercicio.

use std::fmt;
use std::str::FromStr;

use serde_json::Value;

/// Máximo de `[]` en un tipo. Limita la recursión con archivos rotos o hostiles.
pub const MAX_DIMENSIONES: usize = 4;

/// Mayor entero que JavaScript representa sin pérdida (2^53 - 1).
pub const MAX_ENTERO_SEGURO: i64 = 9_007_199_254_740_991;

/// Tipo de un parámetro o del retorno: un escalar o una lista (anidable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoDato {
    Int,
    Long,
    Double,
    Boolean,
    String,
    Lista(Box<TipoDato>),
}

impl FromStr for TipoDato {
    type Err = String;

    /// Acepta `int|long|double|boolean|string` seguido de cero o más `[]`.
    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        let desconocido = || format!("tipo desconocido «{texto}»");
        let mut resto = texto.trim();
        let mut dimensiones = 0;
        while let Some(sin_corchetes) = resto.strip_suffix("[]") {
            resto = sin_corchetes;
            dimensiones += 1;
            if dimensiones > MAX_DIMENSIONES {
                return Err(format!("demasiadas dimensiones (máximo {MAX_DIMENSIONES})"));
            }
        }
        let mut tipo = match resto {
            "int" => TipoDato::Int,
            "long" => TipoDato::Long,
            "double" => TipoDato::Double,
            "boolean" => TipoDato::Boolean,
            "string" => TipoDato::String,
            _ => return Err(desconocido()),
        };
        for _ in 0..dimensiones {
            tipo = TipoDato::Lista(Box::new(tipo));
        }
        Ok(tipo)
    }
}

impl fmt::Display for TipoDato {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TipoDato::Int => f.write_str("int"),
            TipoDato::Long => f.write_str("long"),
            TipoDato::Double => f.write_str("double"),
            TipoDato::Boolean => f.write_str("boolean"),
            TipoDato::String => f.write_str("string"),
            TipoDato::Lista(interno) => write!(f, "{interno}[]"),
        }
    }
}

impl TipoDato {
    /// Comprueba que `v` es un valor de este tipo. `ruta` identifica el valor
    /// en los mensajes de error (p. ej. `casos[2].entrada[0]`).
    pub fn comprobar(&self, v: &Value, ruta: &str) -> Result<(), String> {
        let admitido = match self {
            TipoDato::Int => v
                .as_i64()
                .is_some_and(|n| i32::try_from(n).is_ok()),
            TipoDato::Long => v
                .as_i64()
                .is_some_and(|n| n.abs() <= MAX_ENTERO_SEGURO),
            TipoDato::Double => v.as_f64().is_some_and(f64::is_finite),
            TipoDato::Boolean => v.is_boolean(),
            TipoDato::String => v.is_string(),
            TipoDato::Lista(interno) => {
                let Some(elementos) = v.as_array() else {
                    return Err(format!("{ruta}: se esperaba {self}"));
                };
                for (i, elemento) in elementos.iter().enumerate() {
                    interno.comprobar(elemento, &format!("{ruta}[{i}]"))?;
                }
                true
            }
        };
        if admitido {
            Ok(())
        } else {
            Err(format!("{ruta}: se esperaba {self}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parsea_tipos_simples_y_listas() {
        assert_eq!("int".parse::<TipoDato>().unwrap(), TipoDato::Int);
        assert_eq!(
            " string[][] ".parse::<TipoDato>().unwrap(),
            TipoDato::Lista(Box::new(TipoDato::Lista(Box::new(TipoDato::String))))
        );
    }

    #[test]
    fn rechaza_tipo_desconocido() {
        assert_eq!(
            "integer".parse::<TipoDato>().unwrap_err(),
            "tipo desconocido «integer»"
        );
        assert!("int[".parse::<TipoDato>().is_err());
        assert!("[]".parse::<TipoDato>().is_err());
    }

    #[test]
    fn limita_las_dimensiones() {
        assert!("int[][][][]".parse::<TipoDato>().is_ok());
        assert_eq!(
            "int[][][][][]".parse::<TipoDato>().unwrap_err(),
            "demasiadas dimensiones (máximo 4)"
        );
        // Un archivo malicioso o roto no debe desbordar la pila.
        let enorme = format!("int{}", "[]".repeat(400_000));
        assert!(enorme.parse::<TipoDato>().is_err());
    }

    #[test]
    fn display_es_canonico() {
        assert!(" int [] ".parse::<TipoDato>().is_err());
        assert_eq!("int[]".parse::<TipoDato>().unwrap().to_string(), "int[]");
        assert_eq!("double[][]".parse::<TipoDato>().unwrap().to_string(), "double[][]");
    }

    #[test]
    fn int_rechaza_fuera_de_rango_y_decimales() {
        let t = TipoDato::Int;
        assert!(t.comprobar(&json!(2147483647), "x").is_ok());
        assert!(t.comprobar(&json!(-2147483648i64), "x").is_ok());
        assert_eq!(
            t.comprobar(&json!(3000000000i64), "x").unwrap_err(),
            "x: se esperaba int"
        );
        assert!(t.comprobar(&json!(1.5), "x").is_err());
    }

    #[test]
    fn long_limita_a_entero_seguro() {
        assert!(TipoDato::Long.comprobar(&json!(MAX_ENTERO_SEGURO), "x").is_ok());
        assert!(TipoDato::Long.comprobar(&json!(-MAX_ENTERO_SEGURO), "x").is_ok());
        assert!(TipoDato::Long.comprobar(&json!(MAX_ENTERO_SEGURO + 1), "x").is_err());
        assert!(TipoDato::Long.comprobar(&json!(u64::MAX), "x").is_err());
    }

    #[test]
    fn double_acepta_enteros() {
        assert!(TipoDato::Double.comprobar(&json!(3), "x").is_ok());
        assert!(TipoDato::Double.comprobar(&json!(0.25), "x").is_ok());
        assert!(TipoDato::Double.comprobar(&json!("3"), "x").is_err());
    }

    #[test]
    fn lista_informa_ruta_del_elemento() {
        let t: TipoDato = "int[][]".parse().unwrap();
        assert!(t.comprobar(&json!([[1], [], [2, 3]]), "c").is_ok());
        assert_eq!(
            t.comprobar(&json!([[1], [2, "a"]]), "casos[0].entrada[0]").unwrap_err(),
            "casos[0].entrada[0][1][1]: se esperaba int"
        );
        assert_eq!(
            t.comprobar(&json!([1]), "c").unwrap_err(),
            "c[0]: se esperaba int[]"
        );
    }

    #[test]
    fn string_y_boolean_no_se_confunden() {
        assert!(TipoDato::String.comprobar(&json!(true), "x").is_err());
        assert!(TipoDato::Boolean.comprobar(&json!("true"), "x").is_err());
        assert!(TipoDato::Boolean.comprobar(&json!(false), "x").is_ok());
        assert!(TipoDato::String.comprobar(&json!(""), "x").is_ok());
    }
}
