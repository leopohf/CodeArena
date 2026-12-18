//! Structure of `exercise.yaml`. File keys and Rust fields are both in English.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_saphyr::{MessageFormatter, UserMessageFormatter};

/// Per-case time limit when `exercise.yaml` does not set `time_limit_ms`.
pub const DEFAULT_TIME_LIMIT_MS: u64 = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExerciseFile {
    pub version: u32,
    pub title: String,
    pub topic: String,
    pub difficulty: Difficulty,
    pub statement: String,
    pub function: FunctionSpec,
    #[serde(default)]
    pub time_limit_ms: Option<u64>,
    /// Solving time for timed mode, in minutes. Not the per-run `time_limit_ms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_minutes: Option<u32>,
    #[serde(default)]
    pub templates: Option<Templates>,
    #[serde(default)]
    pub cases: Vec<TestCase>,
}

impl ExerciseFile {
    /// `max_minutes`, or a default by difficulty when the file has none.
    pub fn solving_minutes(&self) -> u32 {
        self.max_minutes.unwrap_or(match self.difficulty {
            Difficulty::Easy => 15,
            Difficulty::Medium => 30,
            Difficulty::Hard => 45,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionSpec {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub returns: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Templates {
    #[serde(default)]
    pub java: Option<String>,
    #[serde(default)]
    pub typescript: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    pub input: Vec<Value>,
    pub expected: Value,
    #[serde(default)]
    pub visible: bool,
}

/// Reads an `exercise.yaml`. The error is a single line: `línea L, columna C: <reason>`.
pub fn parse(text: &str) -> Result<ExerciseFile, String> {
    serde_saphyr::from_str(text).map_err(|e| describe_error(&e))
}

fn describe_error(e: &serde_saphyr::Error) -> String {
    // The renderer's code snippet does not look good in the UI; the reason
    // comes from the parser (in English) and we add the location here.
    // No control characters: the text partly comes from the YAML itself.
    let reason: String = UserMessageFormatter
        .format_message(e.without_snippet())
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match e.location() {
        Some(l) => format!("línea {}, columna {}: {reason}", l.line(), l.column()),
        None => reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_error_reports_line_and_column_without_snippet() {
        let e = parse("version: 1\ntitle: x\ntopic Pilas\n").unwrap_err();
        assert!(e.starts_with("línea 3, columna 1: "), "{e}");
        assert!(!e.contains('\n') && !e.contains("-->"), "{e}");
        assert!(!e.contains(" at line "), "{e}");
        assert!(!e.contains('\\'), "quotes must not be escaped: {e}");
    }

    #[test]
    fn solving_minutes_uses_file_value_or_difficulty_default() {
        let base = crate::exercises::fixtures::base();
        assert_eq!(parse(&base).unwrap().solving_minutes(), 30);
        let easy = parse(&base.replace("difficulty: medium", "difficulty: easy")).unwrap();
        assert_eq!(easy.solving_minutes(), 15);
        let hard = parse(&base.replace("difficulty: medium", "difficulty: hard")).unwrap();
        assert_eq!(hard.solving_minutes(), 45);
        let set = parse(&format!("{base}max_minutes: 12\n")).unwrap();
        assert_eq!(set.solving_minutes(), 12);
    }

    #[test]
    fn max_minutes_is_written_only_when_set() {
        let mut e = parse(&crate::exercises::fixtures::base()).unwrap();
        assert!(!serde_saphyr::to_string(&e).unwrap().contains("max_minutes"));
        e.max_minutes = Some(20);
        assert!(serde_saphyr::to_string(&e)
            .unwrap()
            .contains("max_minutes: 20"));
    }
}
