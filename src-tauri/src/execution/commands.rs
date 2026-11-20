//! Tauri command to run a solution against its test cases.

use std::sync::Arc;

use tauri::State;

use super::report::{CaseResult, Outcome, RunMode, RunReport};
use super::runner::run;
use super::tools::ToolOverrides;
use crate::blocking::run_blocking;
use crate::error::{AppResult, Context};
use crate::exercises::detail::load;
use crate::exercises::templates::Language;
use crate::progress::store::{ProgressStore, Submission};
use crate::progress::time::now_rfc3339;
use crate::state::AppState;

/// Failed submissions of an exercise (both languages) after which its hidden
/// cases are shown, counting the current one (user's rule).
pub const REVEAL_AFTER_FAILURES: usize = 5;

/// A submission that scores 100 reveals nothing: the rule is about helping a
/// student who keeps failing.
pub fn finalize_reveal(report: &mut RunReport) {
    if report.revealed && report.score == Some(100) {
        report.revealed = false;
        for case in report.cases.iter_mut().filter(|c| c.hidden) {
            conceal(case);
        }
    }
}

fn conceal(case: &mut CaseResult) {
    case.input = None;
    case.expected = None;
    case.actual = None;
}

/// Whether this run should show hidden cases. The history is secondary: if
/// it cannot be read, the run goes ahead without revealing.
pub fn should_reveal(store: &ProgressStore, id: &str, mode: RunMode) -> bool {
    mode == RunMode::Submit
        && match store.failed_count(id) {
            Ok(failed) => failed + 1 >= REVEAL_AFTER_FAILURES,
            Err(e) => {
                eprintln!("Could not read the progress history: {e}");
                false
            }
        }
}

/// Saves a submission. A failure never hides the results: it is reported on
/// the report itself.
pub fn record_submission(
    store: &ProgressStore,
    report: &mut RunReport,
    id: &str,
    title: String,
    language: Language,
) {
    let saved = store.record(Submission {
        exercise: id.to_string(),
        title,
        date: now_rfc3339(),
        language,
        passed: report.passed,
        total: report.total,
        score: report.score.unwrap_or(0),
        duration_ms: report.duration_ms,
    });
    if let Err(e) = saved.context("guardar el envío en tu progreso") {
        report.progress_error = Some(e.to_string());
    }
}

#[tauri::command]
pub async fn solution_run(
    state: State<'_, AppState>,
    progress: State<'_, Arc<ProgressStore>>,
    id: String,
    language: Language,
    mode: RunMode,
) -> AppResult<RunReport> {
    let config = state.config();
    let overrides = ToolOverrides::from(&config);
    let folder = config.exercises_folder;
    let store = progress.inner().clone();
    run_blocking(move || {
        let reveal = should_reveal(&store, &id, mode);
        let mut report = run(&folder, &id, language, mode, reveal, &overrides)?;
        finalize_reveal(&mut report);
        // A compile error is not a submission: nothing ran.
        let ran = matches!(report.outcome, Outcome::Completed | Outcome::TimedOut);
        if mode == RunMode::Submit && ran {
            let title = load(&folder, &id)
                .map(|e| e.title)
                .unwrap_or_else(|_| id.clone());
            record_submission(&store, &mut report, &id, title, language);
        }
        Ok(report)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::report::CaseStatus;

    fn report(score: u32) -> RunReport {
        let case = |hidden: bool| CaseResult {
            number: 1,
            hidden,
            input: Some("1".into()),
            expected: Some("2".into()),
            actual: Some("2".into()),
            status: CaseStatus::Passed,
            message: None,
            ms: Some(1.0),
        };
        RunReport {
            mode: RunMode::Submit,
            language: Language::Java,
            outcome: Outcome::Completed,
            compile_output: None,
            cases: vec![case(false), case(true)],
            passed: 2,
            total: 2,
            score: Some(score),
            duration_ms: 1,
            output: String::new(),
            output_truncated: false,
            revealed: true,
            progress_error: None,
        }
    }

    #[test]
    fn a_perfect_submission_reveals_nothing() {
        let mut r = report(100);
        finalize_reveal(&mut r);
        assert!(!r.revealed);
        assert!(
            r.cases[1].input.is_none()
                && r.cases[1].expected.is_none()
                && r.cases[1].actual.is_none()
        );
        assert!(
            r.cases[0].input.is_some(),
            "visible cases keep their details"
        );
    }

    /// A store whose file cannot be written: its directory is a regular file.
    fn broken_store() -> (tempfile::TempDir, ProgressStore) {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("data");
        std::fs::write(&blocker, "not a directory").unwrap();
        let store = ProgressStore::new(&blocker);
        (dir, store)
    }

    #[test]
    fn a_progress_failure_keeps_the_report_and_says_so() {
        let (_dir, store) = broken_store();
        let mut r = report(50);
        record_submission(&store, &mut r, "two-sum", "Suma".into(), Language::Java);
        assert!(r
            .progress_error
            .as_deref()
            .is_some_and(|m| m.starts_with("No se pudo guardar el envío en tu progreso")));
        assert_eq!(r.score, Some(50), "the results are intact");
    }

    #[test]
    fn progress_failure_is_explained_in_spanish() {
        let (_dir, store) = broken_store();
        let mut r = report(50);
        record_submission(&store, &mut r, "two-sum", "Suma".into(), Language::Java);
        let message = r.progress_error.unwrap();
        assert!(!message.contains("os error"), "{message}");
        assert!(message.ends_with("ya existe un archivo con ese nombre."), "{message}");
    }

    #[test]
    fn reveal_is_off_when_the_history_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        // A directory where the file should be cannot be read as one.
        std::fs::create_dir_all(data.join("progress.json")).unwrap();
        let store = ProgressStore::new(&data);
        assert!(!should_reveal(&store, "two-sum", RunMode::Submit));
    }

    #[test]
    fn a_recorded_submission_has_no_progress_error() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        let mut r = report(50);
        record_submission(&store, &mut r, "two-sum", "Suma".into(), Language::Java);
        assert_eq!(r.progress_error, None);
        assert_eq!(store.load().unwrap().submissions.len(), 1);
    }

    #[test]
    fn a_failing_submission_keeps_the_reveal() {
        let mut r = report(50);
        finalize_reveal(&mut r);
        assert!(r.revealed && r.cases[1].input.is_some());
    }
}
