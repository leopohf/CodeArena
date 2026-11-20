//! Tauri command to run a solution against its test cases.

use std::sync::Arc;

use tauri::State;

use super::report::{CaseResult, Outcome, RunMode, RunReport};
use super::runner::run;
use crate::blocking::run_blocking;
use crate::error::AppResult;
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

#[tauri::command]
pub async fn solution_run(
    state: State<'_, AppState>,
    progress: State<'_, Arc<ProgressStore>>,
    id: String,
    language: Language,
    mode: RunMode,
) -> AppResult<RunReport> {
    let folder = state.config().exercises_folder;
    let store = progress.inner().clone();
    run_blocking(move || {
        let submit = mode == RunMode::Submit;
        let reveal = submit && store.failed_count(&id)? + 1 >= REVEAL_AFTER_FAILURES;
        let mut report = run(&folder, &id, language, mode, reveal)?;
        finalize_reveal(&mut report);
        // A compile error is not a submission: nothing ran.
        if submit && matches!(report.outcome, Outcome::Completed | Outcome::TimedOut) {
            store.record(Submission {
                title: load(&folder, &id)?.title,
                exercise: id,
                date: now_rfc3339(),
                language,
                passed: report.passed,
                total: report.total,
                score: report.score.unwrap_or(0),
                duration_ms: report.duration_ms,
            })?;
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

    #[test]
    fn a_failing_submission_keeps_the_reveal() {
        let mut r = report(50);
        finalize_reveal(&mut r);
        assert!(r.revealed && r.cases[1].input.is_some());
    }
}
