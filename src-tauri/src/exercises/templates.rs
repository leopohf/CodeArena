//! Starting code for a solution: the exercise's own template or one generated
//! from the function signature.

use serde::{Deserialize, Serialize};

use super::model::{ExerciseFile, FunctionSpec, Templates};
use super::types::DataType;
use crate::error::{AppError, AppResult};

/// Languages a solution can be written in. Serialized as stored on disk.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Java,
    Typescript,
}

impl Language {
    /// Name of the solution file inside the exercise folder.
    pub fn solution_file(self) -> &'static str {
        match self {
            Language::Java => "Solution.java",
            Language::Typescript => "solution.ts",
        }
    }
}

/// Scalar type and number of `[]` of a type.
fn split(t: &DataType) -> (&DataType, usize) {
    let mut current = t;
    let mut dimensions = 0;
    while let DataType::List(inner) = current {
        current = inner;
        dimensions += 1;
    }
    (current, dimensions)
}

pub fn java_type(t: &DataType) -> String {
    let (scalar, dimensions) = split(t);
    let base = match scalar {
        DataType::Int => "int",
        DataType::Long => "long",
        DataType::Double => "double",
        DataType::Boolean => "boolean",
        DataType::String | DataType::List(_) => "String",
    };
    format!("{base}{}", "[]".repeat(dimensions))
}

pub fn ts_type(t: &DataType) -> String {
    let (scalar, dimensions) = split(t);
    let base = match scalar {
        DataType::Int | DataType::Long | DataType::Double => "number",
        DataType::Boolean => "boolean",
        DataType::String | DataType::List(_) => "string",
    };
    format!("{base}{}", "[]".repeat(dimensions))
}

fn java_default(t: &DataType) -> String {
    match split(t) {
        (_, 0) => match t {
            DataType::Long => "0L".into(),
            DataType::Double => "0.0".into(),
            DataType::Boolean => "false".into(),
            DataType::String => "\"\"".into(),
            _ => "0".into(),
        },
        (scalar, dimensions) => {
            format!(
                "new {}[0]{}",
                java_type(scalar),
                "[]".repeat(dimensions - 1)
            )
        }
    }
}

fn ts_default(t: &DataType) -> &'static str {
    match t {
        DataType::List(_) => "[]",
        DataType::Boolean => "false",
        DataType::String => "''",
        _ => "0",
    }
}

fn parse_type(text: &str) -> AppResult<DataType> {
    text.parse().map_err(AppError::Validation)
}

/// Empty solution that compiles: the signature returning a default value.
pub fn default_template(lang: Language, f: &FunctionSpec) -> AppResult<String> {
    let returns = parse_type(&f.returns)?;
    let mut params = Vec::with_capacity(f.parameters.len());
    for p in &f.parameters {
        let t = parse_type(&p.type_name)?;
        params.push(match lang {
            Language::Java => format!("{} {}", java_type(&t), p.name),
            Language::Typescript => format!("{}: {}", p.name, ts_type(&t)),
        });
    }
    let params = params.join(", ");
    Ok(match lang {
        Language::Java => format!(
            "public class Solution {{\n    public static {} {}({params}) {{\n        return {};\n    }}\n}}\n",
            java_type(&returns),
            f.name,
            java_default(&returns)
        ),
        Language::Typescript => format!(
            "export function {}({params}): {} {{\n  return {}\n}}\n",
            f.name,
            ts_type(&returns),
            ts_default(&returns)
        ),
    })
}

/// The exercise's template for `lang`, or one generated from the signature.
pub fn starting_code(lang: Language, e: &ExerciseFile) -> AppResult<String> {
    let own = e
        .templates
        .as_ref()
        .and_then(|Templates { java, typescript }| match lang {
            Language::Java => java.clone(),
            Language::Typescript => typescript.clone(),
        });
    match own {
        Some(code) => Ok(code),
        None => default_template(lang, &e.function),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::fixtures::base;
    use crate::exercises::model::{parse, Parameter};

    fn spec(name: &str, params: &[(&str, &str)], returns: &str) -> FunctionSpec {
        FunctionSpec {
            name: name.into(),
            parameters: params
                .iter()
                .map(|(n, t)| Parameter {
                    name: (*n).into(),
                    type_name: (*t).into(),
                })
                .collect(),
            returns: returns.into(),
        }
    }

    fn two_sum() -> FunctionSpec {
        spec("twoSum", &[("nums", "int[]"), ("target", "int")], "int[]")
    }

    #[test]
    fn java_and_ts_type_names() {
        let t = |s: &str| s.parse::<DataType>().unwrap();
        assert_eq!(java_type(&t("string[][]")), "String[][]");
        assert_eq!(java_type(&t("long")), "long");
        assert_eq!(ts_type(&t("double[]")), "number[]");
        assert_eq!(ts_type(&t("boolean")), "boolean");
        assert_eq!(ts_type(&t("string")), "string");
    }

    #[test]
    fn java_template_matches_expected_text() {
        assert_eq!(
            default_template(Language::Java, &two_sum()).unwrap(),
            "public class Solution {\n    public static int[] twoSum(int[] nums, int target) {\n        return new int[0];\n    }\n}\n"
        );
    }

    #[test]
    fn ts_template_matches_expected_text() {
        assert_eq!(
            default_template(Language::Typescript, &two_sum()).unwrap(),
            "export function twoSum(nums: number[], target: number): number[] {\n  return []\n}\n"
        );
    }

    #[test]
    fn java_defaults_per_type() {
        let ret = |t: &str| default_template(Language::Java, &spec("f", &[], t)).unwrap();
        assert!(ret("long").contains("return 0L;"));
        assert!(ret("double").contains("return 0.0;"));
        assert!(ret("boolean").contains("return false;"));
        assert!(ret("string").contains("return \"\";"));
        assert!(ret("string[][]").contains("return new String[0][];"));
        assert!(ret("int").contains("public static int f() {"));
    }

    #[test]
    fn ts_defaults_per_type() {
        let ret = |t: &str| default_template(Language::Typescript, &spec("f", &[], t)).unwrap();
        assert!(ret("int").contains("return 0\n"));
        assert!(ret("boolean").contains("return false\n"));
        assert!(ret("string").contains("return ''\n"));
        assert!(ret("int[][]").contains("return []\n"));
    }

    #[test]
    fn starting_code_prefers_file_template() {
        let mut e = parse(&base()).unwrap();
        assert!(starting_code(Language::Java, &e)
            .unwrap()
            .contains("esBalanceada(String s)"));
        e.templates = Some(Templates {
            java: Some("// mine\n".into()),
            typescript: None,
        });
        assert_eq!(starting_code(Language::Java, &e).unwrap(), "// mine\n");
        assert!(starting_code(Language::Typescript, &e)
            .unwrap()
            .starts_with("export function"));
    }

    #[test]
    fn language_solution_files() {
        assert_eq!(Language::Java.solution_file(), "Solution.java");
        assert_eq!(Language::Typescript.solution_file(), "solution.ts");
        assert_eq!(
            serde_json::to_value(Language::Typescript).unwrap(),
            "typescript"
        );
    }
}
