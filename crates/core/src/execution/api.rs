//! Running a solution and recording its result.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::report::{CaseResult, Outcome, RunMode, RunReport};
use super::runner::run as run_exercise;
use super::tools::ToolOverrides;
use crate::blocking::run_blocking;
use crate::error::{AppResult, Context};
use crate::exercises::detail::load;
use crate::exercises::solutions::read_solution;
use crate::exercises::templates::Language;
use crate::progress::attempts::{attempt_from, Timed};
use crate::progress::store::{ProgressStore, Submission};
use crate::progress::time::now_rfc3339;
use crate::Core;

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

/// Cancel flags of the runs in progress, by the id the interface chose.
#[derive(Default)]
pub struct RunRegistry(Mutex<HashMap<u32, Arc<AtomicBool>>>);

impl RunRegistry {
    fn runs(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Arc<AtomicBool>>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn start(&self, run: u32) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.runs().insert(run, flag.clone());
        flag
    }

    pub fn cancel(&self, run: u32) {
        if let Some(flag) = self.runs().get(&run) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn cancel_all(&self) {
        for flag in self.runs().values() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn finish(&self, run: u32) {
        self.runs().remove(&run);
    }
}

impl Core {
    /// `run` identifies this execution for [`Core::cancel_run`]. A cancelled
    /// run is not recorded as a submission.
    pub async fn run(
        &self,
        run: u32,
        id: String,
        language: Language,
        mode: RunMode,
        timed: Option<Timed>,
    ) -> AppResult<RunReport> {
        let config = self.config();
        let overrides = ToolOverrides::from(&config);
        let folder = config.exercises_folder;
        let store = self.progress.clone();
        let history = self.attempts.clone();
        let cancel = self.runs.start(run);
        let result = run_blocking(move || {
            let reveal = should_reveal(&store, &id, mode);
            // Snapshot before running: autosave may change the file during a slow run.
            let code = read_solution(&folder, &id, language).unwrap_or_default();
            let mut report =
                run_exercise(&folder, &id, language, mode, reveal, &overrides, &cancel)?;
            finalize_reveal(&mut report);
            // The history is secondary: a failure here never fails the run.
            if let Err(e) = history.record(&id, attempt_from(&report, code, timed)) {
                eprintln!("Could not record the attempt: {e}");
            }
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
        .await;
        self.runs.finish(run);
        result
    }

    /// Stops a run in progress; it ends with [`AppError::Cancelled`](crate::error::AppError).
    pub fn cancel_run(&self, run: u32) {
        self.runs.cancel(run);
    }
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
    fn cancel_sets_the_flag_of_that_run_only() {
        let runs = RunRegistry::default();
        let first = runs.start(1);
        let second = runs.start(2);
        runs.cancel(2);
        assert!(!first.load(Ordering::Relaxed));
        assert!(second.load(Ordering::Relaxed));
        runs.finish(2);
        // Cancelling a finished or unknown run is harmless.
        runs.cancel(2);
        runs.cancel(99);
        assert!(!first.load(Ordering::Relaxed));
    }

    #[test]
    fn progress_failure_is_explained_in_spanish() {
        let (_dir, store) = broken_store();
        let mut r = report(50);
        record_submission(&store, &mut r, "two-sum", "Suma".into(), Language::Java);
        let message = r.progress_error.unwrap();
        assert!(!message.contains("os error"), "{message}");
        assert!(
            message.ends_with("ya existe un archivo con ese nombre."),
            "{message}"
        );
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
