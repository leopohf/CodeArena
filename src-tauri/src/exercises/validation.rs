//! Validation rules for `exercise.yaml` (design §5). Paths in the messages
//! use the file keys (in English); the text is in Spanish.

use std::collections::HashSet;

use super::model::ExerciseFile;
use super::types::DataType;

/// Java and TypeScript reserved words: they cannot be used as a function or
/// parameter name because the generated code would not compile in one of them.
const RESERVED_WORDS: &[&str] = &[
    // Java
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "var",
    "record",
    "yield",
    "true",
    "false",
    "null",
    // TypeScript
    "await",
    "debugger",
    "delete",
    "export",
    "function",
    "in",
    "let",
    "of",
    "typeof",
    "with",
    "any",
    "number",
    "string",
    "symbol",
    "undefined",
];

const TIME_LIMIT_MS_MIN: u64 = 100;
const TIME_LIMIT_MS_MAX: u64 = 10_000;

/// Returns the exercise's problems as `"<path>: <problem>"`.
/// Empty means valid.
pub fn validate(e: &ExerciseFile) -> Vec<String> {
    let mut errors = Vec::new();

    if e.version != 1 {
        errors.push("version: debe ser 1".to_string());
    }
    for (field, value) in [
        ("title", &e.title),
        ("topic", &e.topic),
        ("statement", &e.statement),
    ] {
        if value.trim().is_empty() {
            errors.push(format!("{field}: no puede estar vacío"));
        }
    }

    if let Some(problem) = identifier_problem(&e.function.name) {
        errors.push(format!("function.name: {problem}"));
    }

    let mut seen = HashSet::new();
    let mut parameter_types = Vec::with_capacity(e.function.parameters.len());
    for (i, p) in e.function.parameters.iter().enumerate() {
        let path = format!("function.parameters[{i}]");
        if let Some(problem) = identifier_problem(&p.name) {
            errors.push(format!("{path}.name: {problem}"));
        } else if !seen.insert(p.name.as_str()) {
            errors.push(format!("{path}.name: «{}» repetido", p.name));
        }
        match p.type_name.parse::<DataType>() {
            Ok(t) => parameter_types.push(Some(t)),
            Err(problem) => {
                errors.push(format!("{path}.type: {problem}"));
                parameter_types.push(None);
            }
        }
    }
    let returns = match e.function.returns.parse::<DataType>() {
        Ok(t) => Some(t),
        Err(problem) => {
            errors.push(format!("function.returns: {problem}"));
            None
        }
    };

    if let Some(limit) = e.time_limit_ms {
        if !(TIME_LIMIT_MS_MIN..=TIME_LIMIT_MS_MAX).contains(&limit) {
            errors.push(format!(
                "time_limit_ms: debe estar entre {TIME_LIMIT_MS_MIN} y {TIME_LIMIT_MS_MAX}"
            ));
        }
    }

    if let Some(m) = e.max_minutes {
        if !(1..=180).contains(&m) {
            errors.push("max_minutes: debe estar entre 1 y 180".to_string());
        }
    }

    for (i, case) in e.cases.iter().enumerate() {
        let path = format!("cases[{i}]");
        if case.input.len() != parameter_types.len() {
            errors.push(format!(
                "{path}.input: se esperaban {} valores y hay {}",
                parameter_types.len(),
                case.input.len()
            ));
        } else {
            for (j, (value, data_type)) in case.input.iter().zip(&parameter_types).enumerate() {
                // Without a valid type there is nothing to check against: already reported above.
                if let Some(data_type) = data_type {
                    if let Err(problem) = data_type.check(value, &format!("{path}.input[{j}]")) {
                        errors.push(problem);
                    }
                }
            }
        }
        if let Some(returns) = &returns {
            if let Err(problem) = returns.check(&case.expected, &format!("{path}.expected")) {
                errors.push(problem);
            }
        }
    }

    errors
}

fn identifier_problem(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let valid = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        Some(format!("«{name}» no es un identificador válido"))
    } else if RESERVED_WORDS.contains(&name) {
        Some(format!("«{name}» es una palabra reservada"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::fixtures::base;
    use crate::exercises::model::parse;

    fn errors(yaml: &str) -> Vec<String> {
        validate(&parse(yaml).unwrap())
    }

    #[test]
    fn valid_yaml_has_no_errors() {
        assert_eq!(errors(&base()), Vec::<String>::new());
    }

    #[test]
    fn unknown_field_is_parse_error() {
        let e = parse(&format!("{}author: yo\n", base())).unwrap_err();
        assert!(e.contains("author"), "{e}");
    }

    #[test]
    fn invalid_difficulty_is_parse_error() {
        assert!(parse(&base().replace("difficulty: medium", "difficulty: extreme")).is_err());
    }

    #[test]
    fn version_other_than_1() {
        assert_eq!(
            errors(&base().replace("version: 1", "version: 2")),
            vec!["version: debe ser 1"]
        );
    }

    #[test]
    fn empty_title() {
        assert_eq!(
            errors(&base().replace("title: Paréntesis balanceados", "title: \"  \"")),
            vec!["title: no puede estar vacío"]
        );
    }

    #[test]
    fn reserved_function_name() {
        assert_eq!(
            errors(&base().replace("name: esBalanceada", "name: class")),
            vec!["function.name: «class» es una palabra reservada"]
        );
    }

    #[test]
    fn invalid_parameter_name() {
        assert_eq!(
            errors(&base().replace("name: s,", "name: 2s,")),
            vec!["function.parameters[0].name: «2s» no es un identificador válido"]
        );
    }

    #[test]
    fn duplicate_parameters() {
        let yaml = base()
            .replace(
                "- { name: s, type: string }",
                "- { name: s, type: string }\n    - { name: s, type: int }",
            )
            .replace("[\"()\"]", "[\"()\", 1]")
            .replace("[\"((\"]", "[\"((\", 2]");
        assert_eq!(
            errors(&yaml),
            vec!["function.parameters[1].name: «s» repetido"]
        );
    }

    #[test]
    fn unknown_type() {
        assert_eq!(
            errors(&base().replace("returns: boolean", "returns: bool")),
            vec!["function.returns: tipo desconocido «bool»"]
        );
    }

    #[test]
    fn time_limit_out_of_range() {
        assert_eq!(
            errors(&format!("{}time_limit_ms: 50\n", base())),
            vec!["time_limit_ms: debe estar entre 100 y 10000"]
        );
    }

    #[test]
    fn max_minutes_out_of_range() {
        assert_eq!(
            errors(&format!("{}max_minutes: 0\n", base())),
            vec!["max_minutes: debe estar entre 1 y 180"]
        );
        assert_eq!(
            errors(&format!("{}max_minutes: 181\n", base())),
            vec!["max_minutes: debe estar entre 1 y 180"]
        );
        for ok in [1, 180] {
            assert_eq!(
                errors(&format!("{}max_minutes: {ok}\n", base())),
                Vec::<String>::new()
            );
        }
    }

    #[test]
    fn case_with_wrong_arity() {
        assert_eq!(
            errors(&base().replace("[\"()\"]", "[\"()\", \"x\"]")),
            vec!["cases[0].input: se esperaban 1 valores y hay 2"]
        );
    }

    #[test]
    fn case_with_wrong_type() {
        assert_eq!(
            errors(&base().replace("expected: true", "expected: \"si\"")),
            vec!["cases[0].expected: se esperaba boolean"]
        );
    }

    #[test]
    fn no_cases_is_valid() {
        let yaml = base();
        let without_cases = &yaml[..yaml.find("cases:").unwrap()];
        assert_eq!(
            errors(&format!("{without_cases}cases: []\n")),
            Vec::<String>::new()
        );
        assert_eq!(errors(without_cases), Vec::<String>::new());
    }

    #[test]
    fn int_out_of_range_in_case() {
        let yaml = base()
            .replace("{ name: s, type: string }", "{ name: n, type: int }")
            .replace("[\"()\"]", "[3000000000]")
            .replace("[\"((\"]", "[1]");
        assert_eq!(errors(&yaml), vec!["cases[0].input[0]: se esperaba int"]);
    }
}
