//! Running a student's solution against the exercise's test cases (design §6).

pub mod commands;
pub mod compare;
pub mod java;
pub mod report;
pub mod runner;
pub mod tools;
pub mod typescript;

/// `name` looked up in the test process's PATH. Integration tests that need a
/// real toolchain skip themselves (with a note) when it returns `None`.
#[cfg(test)]
pub(crate) fn tool_for_tests(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}
