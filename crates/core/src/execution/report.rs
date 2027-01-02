//! What a run reports to the interface.

use serde::{Deserialize, Serialize};

use crate::exercises::templates::Language;

/// "Ejecutar" runs the visible cases; "Enviar" runs all of them and scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    Run,
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    CompileError,
    TimedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseStatus {
    Passed,
    Failed,
    Error,
    Timeout,
    NotRun,
}

/// One test case. Hidden cases carry no input, expected or actual value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseResult {
    /// 1-based position in `exercise.yaml`.
    pub number: usize,
    pub hidden: bool,
    pub input: Option<String>,
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub status: CaseStatus,
    pub message: Option<String>,
    pub ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    pub mode: RunMode,
    pub language: Language,
    pub outcome: Outcome,
    pub compile_output: Option<String>,
    pub cases: Vec<CaseResult>,
    pub passed: usize,
    pub total: usize,
    /// Only for `Submit`: rounded percentage of passed cases.
    pub score: Option<u32>,
    pub duration_ms: u64,
    /// The student's stdout and stderr, capped.
    pub output: String,
    pub output_truncated: bool,
    /// Hidden cases carry their details because of the 5-failure rule.
    pub revealed: bool,
    /// The submission ran but could not be saved in the progress history.
    pub progress_error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report_serializes_camel_case_and_snake_case_enums() {
        let report = RunReport {
            mode: RunMode::Submit,
            language: Language::Java,
            outcome: Outcome::CompileError,
            compile_output: Some("x".into()),
            cases: vec![CaseResult {
                number: 1,
                hidden: true,
                input: None,
                expected: None,
                actual: None,
                status: CaseStatus::NotRun,
                message: None,
                ms: None,
            }],
            passed: 0,
            total: 1,
            score: Some(0),
            duration_ms: 5,
            output: String::new(),
            output_truncated: false,
            revealed: false,
            progress_error: None,
        };
        let v = serde_json::to_value(report).unwrap();
        assert_eq!(v["mode"], "submit");
        assert_eq!(v["outcome"], "compile_error");
        assert_eq!(v["cases"][0]["status"], "not_run");
        assert_eq!(v["compileOutput"], "x");
        assert_eq!(v["durationMs"], 5);
        assert_eq!(v["outputTruncated"], false);
        assert_eq!(v["language"], "java");
        assert_eq!(
            serde_json::from_value::<RunMode>(json!("run")).unwrap(),
            RunMode::Run
        );
    }
}
