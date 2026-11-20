//! Data types allowed in an exercise's signature.

use std::fmt;
use std::str::FromStr;

use serde_json::Value;

/// Maximum number of `[]` in a type. Limits recursion with broken or hostile files.
pub const MAX_DIMENSIONS: usize = 4;

/// Largest integer JavaScript represents without loss (2^53 - 1).
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// Type of a parameter or of the return value: a scalar or a (nestable) list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataType {
    Int,
    Long,
    Double,
    Boolean,
    String,
    List(Box<DataType>),
}

impl FromStr for DataType {
    type Err = String;

    /// Accepts `int|long|double|boolean|string` followed by zero or more `[]`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let unknown = || format!("tipo desconocido «{text}»");
        let mut rest = text.trim();
        let mut dimensions = 0;
        while let Some(without_brackets) = rest.strip_suffix("[]") {
            rest = without_brackets;
            dimensions += 1;
            if dimensions > MAX_DIMENSIONS {
                return Err(format!("demasiadas dimensiones (máximo {MAX_DIMENSIONS})"));
            }
        }
        let mut data_type = match rest {
            "int" => DataType::Int,
            "long" => DataType::Long,
            "double" => DataType::Double,
            "boolean" => DataType::Boolean,
            "string" => DataType::String,
            _ => return Err(unknown()),
        };
        for _ in 0..dimensions {
            data_type = DataType::List(Box::new(data_type));
        }
        Ok(data_type)
    }
}

impl fmt::Display for DataType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DataType::Int => f.write_str("int"),
            DataType::Long => f.write_str("long"),
            DataType::Double => f.write_str("double"),
            DataType::Boolean => f.write_str("boolean"),
            DataType::String => f.write_str("string"),
            DataType::List(inner) => write!(f, "{inner}[]"),
        }
    }
}

fn is_yaml_1_1_boolean(word: &str) -> bool {
    ["yes", "no", "on", "off", "y", "n"]
        .iter()
        .any(|w| w.eq_ignore_ascii_case(word))
}

impl DataType {
    /// Checks that `v` is a value of this type. `path` identifies the value
    /// in error messages (e.g. `cases[2].input[0]`).
    pub fn check(&self, v: &Value, path: &str) -> Result<(), String> {
        let accepted = match self {
            DataType::Int => v.as_i64().is_some_and(|n| i32::try_from(n).is_ok()),
            DataType::Long => v.as_i64().is_some_and(|n| n.abs() <= MAX_SAFE_INTEGER),
            DataType::Double => v.as_f64().is_some_and(f64::is_finite),
            DataType::Boolean => v.is_boolean(),
            DataType::String => v.is_string(),
            DataType::List(inner) => {
                let Some(elements) = v.as_array() else {
                    return Err(format!("{path}: se esperaba {self}"));
                };
                for (i, element) in elements.iter().enumerate() {
                    inner.check(element, &format!("{path}[{i}]"))?;
                }
                true
            }
        };
        if accepted {
            Ok(())
        } else if *self == DataType::String && (v.is_boolean() || v.is_number()) {
            // YAML reads unquoted `n`, `yes` or `007` as a boolean or a number.
            Err(format!("{path}: se esperaba {self} (¿faltan comillas?)"))
        } else if *self == DataType::Boolean && v.as_str().is_some_and(is_yaml_1_1_boolean) {
            // Older YAML read these words as booleans; YAML 1.2 keeps them as text.
            Err(format!("{path}: se esperaba {self} (escribe true o false)"))
        } else {
            Err(format!("{path}: se esperaba {self}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn string_hint_when_yaml_turned_text_into_bool_or_number() {
        // Unquoted `n`, `yes` or `007` in exercise.yaml are not text in YAML.
        for v in [json!(false), json!(7.0), json!(7)] {
            assert_eq!(
                DataType::String.check(&v, "x").unwrap_err(),
                "x: se esperaba string (¿faltan comillas?)"
            );
        }
        assert_eq!(
            DataType::String.check(&json!([1]), "x").unwrap_err(),
            "x: se esperaba string"
        );
    }

    #[test]
    fn boolean_hint_for_yaml_1_1_words() {
        // YAML 1.2 reads `yes`, `no`, `on`, `off` as text, not as booleans.
        for word in ["yes", "No", "on", "OFF", "y", "n"] {
            assert_eq!(
                DataType::Boolean.check(&json!(word), "x").unwrap_err(),
                "x: se esperaba boolean (escribe true o false)"
            );
        }
        assert_eq!(
            DataType::Boolean.check(&json!("quizá"), "x").unwrap_err(),
            "x: se esperaba boolean"
        );
    }

    #[test]
    fn parses_simple_types_and_lists() {
        assert_eq!("int".parse::<DataType>().unwrap(), DataType::Int);
        assert_eq!(
            " string[][] ".parse::<DataType>().unwrap(),
            DataType::List(Box::new(DataType::List(Box::new(DataType::String))))
        );
    }

    #[test]
    fn rejects_unknown_type() {
        assert_eq!(
            "integer".parse::<DataType>().unwrap_err(),
            "tipo desconocido «integer»"
        );
        assert!("int[".parse::<DataType>().is_err());
        assert!("[]".parse::<DataType>().is_err());
    }

    #[test]
    fn limits_dimensions() {
        assert!("int[][][][]".parse::<DataType>().is_ok());
        assert_eq!(
            "int[][][][][]".parse::<DataType>().unwrap_err(),
            "demasiadas dimensiones (máximo 4)"
        );
        // A malicious or broken file must not overflow the stack.
        let huge = format!("int{}", "[]".repeat(400_000));
        assert!(huge.parse::<DataType>().is_err());
    }

    #[test]
    fn display_is_canonical() {
        assert!(" int [] ".parse::<DataType>().is_err());
        assert_eq!("int[]".parse::<DataType>().unwrap().to_string(), "int[]");
        assert_eq!(
            "double[][]".parse::<DataType>().unwrap().to_string(),
            "double[][]"
        );
    }

    #[test]
    fn int_rejects_out_of_range_and_decimals() {
        let t = DataType::Int;
        assert!(t.check(&json!(2147483647), "x").is_ok());
        assert!(t.check(&json!(-2147483648i64), "x").is_ok());
        assert_eq!(
            t.check(&json!(3000000000i64), "x").unwrap_err(),
            "x: se esperaba int"
        );
        assert!(t.check(&json!(1.5), "x").is_err());
    }

    #[test]
    fn long_is_limited_to_safe_integer() {
        assert!(DataType::Long.check(&json!(MAX_SAFE_INTEGER), "x").is_ok());
        assert!(DataType::Long.check(&json!(-MAX_SAFE_INTEGER), "x").is_ok());
        assert!(DataType::Long
            .check(&json!(MAX_SAFE_INTEGER + 1), "x")
            .is_err());
        assert!(DataType::Long.check(&json!(u64::MAX), "x").is_err());
    }

    #[test]
    fn double_accepts_integers() {
        assert!(DataType::Double.check(&json!(3), "x").is_ok());
        assert!(DataType::Double.check(&json!(0.25), "x").is_ok());
        assert!(DataType::Double.check(&json!("3"), "x").is_err());
    }

    #[test]
    fn list_reports_element_path() {
        let t: DataType = "int[][]".parse().unwrap();
        assert!(t.check(&json!([[1], [], [2, 3]]), "c").is_ok());
        assert_eq!(
            t.check(&json!([[1], [2, "a"]]), "casos[0].entrada[0]")
                .unwrap_err(),
            "casos[0].entrada[0][1][1]: se esperaba int"
        );
        assert_eq!(
            t.check(&json!([1]), "c").unwrap_err(),
            "c[0]: se esperaba int[]"
        );
    }

    #[test]
    fn string_and_boolean_are_not_confused() {
        assert!(DataType::String.check(&json!(true), "x").is_err());
        assert!(DataType::Boolean.check(&json!("true"), "x").is_err());
        assert!(DataType::Boolean.check(&json!(false), "x").is_ok());
        assert!(DataType::String.check(&json!(""), "x").is_ok());
    }
}
