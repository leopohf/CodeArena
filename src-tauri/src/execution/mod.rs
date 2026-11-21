//! Running a student's solution against the exercise's test cases (design §6).

pub mod commands;
pub mod compare;
pub mod java;
pub mod reference;
pub mod report;
pub mod runner;
pub mod tools;
pub mod typescript;

use crate::exercises::model::TestCase;

/// File both harnesses read their inputs from.
pub const CASES_FILE: &str = "cases.json";

/// Compact JSON array holding each case's argument list.
pub fn cases_json(cases: &[TestCase]) -> String {
    let inputs: Vec<Vec<serde_json::Value>> = cases.iter().map(|c| c.input.clone()).collect();
    inputs_json(&inputs)
}

/// Compact JSON array of argument lists (the harness input without expecteds).
pub fn inputs_json(inputs: &[Vec<serde_json::Value>]) -> String {
    serde_json::Value::Array(
        inputs
            .iter()
            .map(|i| serde_json::Value::Array(i.clone()))
            .collect(),
    )
    .to_string()
}

/// `name` looked up in the test process's PATH. Integration tests that need a
/// real toolchain skip themselves (with a note) when it returns `None`.
#[cfg(test)]
pub(crate) fn tool_for_tests(name: &str) -> Option<std::path::PathBuf> {
    // find_in_path also tries `.exe` / `.cmd` on Windows.
    tools::find_in_path(name, &std::env::var_os("PATH")?)
}
