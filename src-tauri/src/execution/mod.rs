//! Running a student's solution against the exercise's test cases (design §6).

pub mod commands;
pub mod compare;
pub mod java;
pub mod report;
pub mod runner;
pub mod tools;
pub mod typescript;

use crate::exercises::model::TestCase;

/// File both harnesses read their inputs from.
pub const CASES_FILE: &str = "cases.json";

/// Compact JSON array holding each case's argument list.
pub fn cases_json(cases: &[TestCase]) -> String {
    serde_json::Value::Array(
        cases
            .iter()
            .map(|c| serde_json::Value::Array(c.input.clone()))
            .collect(),
    )
    .to_string()
}

/// `name` looked up in the test process's PATH. Integration tests that need a
/// real toolchain skip themselves (with a note) when it returns `None`.
#[cfg(test)]
pub(crate) fn tool_for_tests(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}
