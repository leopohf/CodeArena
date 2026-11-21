//! Reads the AI's JSON answer into typed values.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::exercises::model::{Difficulty, FunctionSpec, Templates};
use crate::exercises::types::DataType;

/// The exercise document the AI returns (see the Phase 8 contracts).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedExercise {
    pub title: String,
    pub topic: String,
    pub difficulty: Difficulty,
    pub statement: String,
    pub function: FunctionSpec,
    pub templates: Templates,
    /// Each input is a JSON array (as text) with one element per parameter.
    pub inputs: Vec<String>,
    pub reference: String,
}

const INCOMPLETE: &str = "La respuesta de la IA está incompleta o no es JSON válido.";

/// The JSON inside `text`: the whole text when it parses; else the content of
/// the first ```json fence; else the first balanced `{…}` (string-aware).
pub fn extract_json(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    if serde_json::from_str::<Value>(trimmed).is_ok() {
        return Some(trimmed);
    }
    if let Some(start) = text.find("```json") {
        let body = &text[start + "```json".len()..];
        if let Some(end) = body.find("```") {
            let fenced = body[..end].trim();
            if serde_json::from_str::<Value>(fenced).is_ok() {
                return Some(fenced);
            }
        }
    }
    first_balanced_object(text)
}

fn first_balanced_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, c) in text[start..].char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..start + offset + 1]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parses and checks the exercise document. Errors are Spanish and name the field.
pub fn parse_generated_exercise(text: &str) -> AppResult<GeneratedExercise> {
    let json = extract_json(text).ok_or_else(|| AppError::Validation(INCOMPLETE.to_string()))?;
    let doc: GeneratedExercise = serde_json::from_str(json).map_err(|e| {
        AppError::Validation(format!(
            "La respuesta de la IA no tiene el formato esperado: {e}"
        ))
    })?;
    for (i, p) in doc.function.parameters.iter().enumerate() {
        p.type_name
            .parse::<DataType>()
            .map_err(|e| AppError::Validation(format!("function.parameters[{i}].type: {e}")))?;
    }
    doc.function
        .returns
        .parse::<DataType>()
        .map_err(|e| AppError::Validation(format!("function.returns: {e}")))?;
    Ok(doc)
}

/// The cases document the AI returns: new inputs and, when the exercise has
/// none, a reference solution.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedCases {
    pub inputs: Vec<String>,
    #[serde(default)]
    pub reference: Option<String>,
}

pub fn parse_generated_cases(text: &str) -> AppResult<GeneratedCases> {
    let json = extract_json(text).ok_or_else(|| AppError::Validation(INCOMPLETE.to_string()))?;
    serde_json::from_str(json).map_err(|e| {
        AppError::Validation(format!(
            "La respuesta de la IA no tiene el formato esperado: {e}"
        ))
    })
}

/// Checks each raw input (a JSON array as text) against the signature.
/// Returns the valid argument lists and Spanish reasons for the discarded ones.
pub fn parse_inputs(raw: &[String], f: &FunctionSpec) -> (Vec<Vec<Value>>, Vec<String>) {
    let types: Vec<Option<DataType>> = f
        .parameters
        .iter()
        .map(|p| p.type_name.parse::<DataType>().ok())
        .collect();
    let mut valid = Vec::new();
    let mut discarded = Vec::new();
    for (i, text) in raw.iter().enumerate() {
        let n = i + 1;
        match check_input(text, &types) {
            Ok(args) => valid.push(args),
            Err(reason) => match bare_argument(text, &types) {
                Some(args) => valid.push(args),
                None => discarded.push(format!("Entrada {n}: {reason}")),
            },
        }
    }
    (valid, discarded)
}

/// Models often write the lone argument itself instead of a one-element
/// list. With a single parameter, accept the whole value if it fits its type.
fn bare_argument(text: &str, types: &[Option<DataType>]) -> Option<Vec<Value>> {
    let [Some(t)] = types else {
        return None;
    };
    let value: Value = serde_json::from_str(text).ok()?;
    t.check(&value, "argumento 1").ok()?;
    Some(vec![value])
}

fn check_input(text: &str, types: &[Option<DataType>]) -> Result<Vec<Value>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "no es un JSON válido".to_string())?;
    let Value::Array(args) = value else {
        return Err("se esperaba una lista de argumentos".to_string());
    };
    if args.len() != types.len() {
        return Err(format!("se esperaban {} argumentos", types.len()));
    }
    for (i, (arg, t)) in args.iter().zip(types).enumerate() {
        match t {
            Some(t) => t.check(arg, &format!("argumento {}", i + 1))?,
            None => return Err(format!("argumento {}: tipo desconocido", i + 1)),
        }
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::model::Parameter;

    fn spec(types: &[&str]) -> FunctionSpec {
        FunctionSpec {
            name: "f".into(),
            parameters: types
                .iter()
                .enumerate()
                .map(|(i, t)| Parameter {
                    name: format!("p{i}"),
                    type_name: (*t).into(),
                })
                .collect(),
            returns: "int".into(),
        }
    }

    fn doc(param_type: &str) -> String {
        format!(
            r#"{{"title":"T","topic":"Pilas","difficulty":"easy","statement":"s",
"function":{{"name":"f","parameters":[{{"name":"x","type":"{param_type}"}}],"returns":"int"}},
"templates":{{"java":"j","typescript":"t"}},"inputs":["[1]"],"reference":"r"}}"#
        )
    }

    #[test]
    fn extract_json_plain_fenced_and_with_prose() {
        assert_eq!(extract_json(" {\"a\":1} "), Some("{\"a\":1}"));
        assert_eq!(
            extract_json("Aquí:\n```json\n{\"a\": 1}\n```\nlisto"),
            Some("{\"a\": 1}")
        );
        assert_eq!(
            extract_json("Claro: {\"a\":{\"b\":2}} fin"),
            Some("{\"a\":{\"b\":2}}")
        );
        assert_eq!(extract_json("{\"a\": \"cortado"), None);
        assert_eq!(extract_json("sin json"), None);
    }

    #[test]
    fn extract_json_recovers_fence_whose_statement_has_a_code_block() {
        let inner = r#"{"statement":"Ejemplo:\n```java\nf(1)\n```\nfin","b":1}"#;
        let text = format!("Aquí va:\n```json\n{inner}\n```\n");
        assert_eq!(extract_json(&text), Some(inner));
    }

    #[test]
    fn extract_json_ignores_braces_inside_strings() {
        let t = r#"x {"a":"}{ \" }","b":1} y"#;
        assert_eq!(extract_json(t), Some(r#"{"a":"}{ \" }","b":1}"#));
    }

    #[test]
    fn parse_accepts_a_valid_document_and_reports_truncation() {
        assert!(parse_generated_exercise(&doc("int[]")).is_ok());
        let cut = &doc("int")[..40];
        let e = parse_generated_exercise(cut).unwrap_err().to_string();
        assert!(e.contains("incompleta"), "{e}");
    }

    #[test]
    fn parse_rejects_unknown_types() {
        let e = parse_generated_exercise(&doc("object"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("function.parameters[0].type"), "{e}");
        assert!(e.contains("object"), "{e}");
    }

    #[test]
    fn parse_cases_document() {
        let c = parse_generated_cases("```json\n{\"inputs\":[\"[1]\"],\"reference\":null}\n```")
            .unwrap();
        assert_eq!(c.inputs, ["[1]"]);
        assert_eq!(c.reference, None);
        let c = parse_generated_cases(r#"{"inputs":[],"reference":"r"}"#).unwrap();
        assert_eq!(c.reference.as_deref(), Some("r"));
        let e = parse_generated_cases(r#"{"inputs":"#)
            .unwrap_err()
            .to_string();
        assert!(e.contains("incompleta"), "{e}");
        assert!(parse_generated_cases(r#"{"inputs":[],"extra":1}"#).is_err());
    }

    #[test]
    fn inputs_with_wrong_arity_are_discarded() {
        let f = spec(&["int", "string"]);
        let raw: Vec<String> = ["[1,\"a\"]", "[1]", "{\"a\":1}", "[\"x\",\"a\"]", "nope"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (ok, bad) = parse_inputs(&raw, &f);
        assert_eq!(ok.len(), 1);
        assert_eq!(bad[0], "Entrada 2: se esperaban 2 argumentos");
        assert_eq!(bad.len(), 4);
        assert!(bad[2].starts_with("Entrada 4: argumento 1"), "{bad:?}");
    }

    #[test]
    fn single_parameter_accepts_the_bare_argument() {
        let f = spec(&["int[]"]);
        let raw: Vec<String> = ["[1, 2, 3, 4, 5]", "[]", "[[1,2]]", "[[1]]", "[\"a\"]"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (ok, bad) = parse_inputs(&raw, &f);
        assert_eq!(
            ok,
            vec![
                vec![serde_json::json!([1, 2, 3, 4, 5])],
                vec![serde_json::json!([])],
                vec![serde_json::json!([1, 2])],
                vec![serde_json::json!([1])],
            ]
        );
        assert_eq!(bad.len(), 1, "{bad:?}");
        let (ok, _) = parse_inputs(&["5".to_string()], &spec(&["int"]));
        assert_eq!(ok, vec![vec![serde_json::json!(5)]]);
        let (ok, bad) = parse_inputs(&["5".to_string()], &spec(&["int", "int"]));
        assert!(ok.is_empty() && bad.len() == 1);
    }
}
