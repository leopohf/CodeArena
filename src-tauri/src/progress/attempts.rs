//! `attempts.json`: every Run and Submit per exercise, newest 50 kept.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::State;

use super::time::now_rfc3339;
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult};
use crate::execution::compare::score;
use crate::execution::report::{CaseStatus, Outcome, RunMode, RunReport};
use crate::exercises::detail::exercise_dir;
use crate::exercises::templates::Language;
use crate::files::write_atomic;
use crate::state::AppState;

pub const ATTEMPTS_FILE: &str = "attempts.json";
const FORMAT_VERSION: u32 = 1;
/// Attempts kept per exercise (decision D4).
pub const MAX_PER_EXERCISE: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptCase {
    pub number: usize,
    pub status: CaseStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    /// 1-based per exercise; never reused after old attempts are dropped.
    pub number: u32,
    pub date: String,
    pub mode: RunMode,
    pub language: Language,
    pub outcome: Outcome,
    pub cases: Vec<AttemptCase>,
    pub passed: usize,
    pub total: usize,
    pub score: u32,
    pub duration_ms: u64,
    pub note: Option<String>,
    pub code: String,
    pub time_used_sec: Option<u64>,
    pub time_limit_sec: Option<u64>,
}

/// Time spent in a timed run, sent by the frontend.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timed {
    pub used_sec: u64,
    pub limit_sec: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Store {
    version: u32,
    /// Oldest first, by exercise id.
    exercises: HashMap<String, Vec<Attempt>>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            exercises: HashMap::new(),
        }
    }
}

pub struct AttemptStore {
    path: PathBuf,
    /// Serializes read-modify-write.
    lock: Mutex<()>,
}

impl AttemptStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(ATTEMPTS_FILE),
            lock: Mutex::new(()),
        }
    }

    /// Missing file: empty. Unreadable file: set aside as
    /// `attempts.json.invalid` (numbered if taken); `progress.json` is untouched.
    fn read(&self) -> AppResult<Store> {
        if !self.path.is_file() {
            return Ok(Store::default());
        }
        if let Ok(store) = serde_json::from_slice(&fs::read(&self.path)?) {
            return Ok(store);
        }
        let base = format!("{ATTEMPTS_FILE}.invalid");
        let mut aside = self.path.with_file_name(&base);
        let mut n = 1;
        while aside.exists() {
            aside = self.path.with_file_name(format!("{base}.{n}"));
            n += 1;
        }
        fs::rename(&self.path, &aside)?;
        Ok(Store::default())
    }

    /// Stores the attempt, assigning its number.
    pub fn record(&self, id: &str, mut attempt: Attempt) -> AppResult<()> {
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut store = self.read()?;
        if store.version > FORMAT_VERSION {
            return Err(AppError::Validation(
                "Tu historial de intentos es de una versión más nueva de CodeArena.".to_string(),
            ));
        }
        let list = store.exercises.entry(id.to_string()).or_default();
        // The newest attempt always survives the cap, so max + 1 never repeats.
        attempt.number = list.last().map_or(1, |a| a.number + 1);
        list.push(attempt);
        if list.len() > MAX_PER_EXERCISE {
            list.drain(..list.len() - MAX_PER_EXERCISE);
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(&store)
            .map_err(|e| AppError::Config(format!("no se pudo guardar el historial: {e}")))?;
        write_atomic(&self.path, json.as_bytes())?;
        Ok(())
    }

    /// Newest first. `id` comes from the frontend, so it is validated.
    pub fn list(&self, folder: &Path, id: &str) -> AppResult<Vec<Attempt>> {
        exercise_dir(folder, id)?;
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut list = self.read()?.exercises.remove(id).unwrap_or_default();
        list.reverse();
        Ok(list)
    }
}

/// Why the attempt did not fully pass, in Spanish, for the history list.
fn note(report: &RunReport) -> Option<String> {
    if report.outcome == Outcome::CompileError {
        let first = report
            .compile_output
            .as_deref()
            .and_then(|o| o.lines().map(str::trim).find(|l| !l.is_empty()))
            .unwrap_or("");
        return Some(format!("Error de compilación: {first}"));
    }
    // A case that did not run (Run skips hidden ones) is not a failure.
    let case = report
        .cases
        .iter()
        .find(|c| !matches!(c.status, CaseStatus::Passed | CaseStatus::NotRun))?;
    let n = case.number;
    if case.hidden {
        return Some(format!("Caso {n} (oculto): no superado."));
    }
    let expected = case.expected.as_deref().unwrap_or_default();
    let Some(actual) = case.actual.as_deref().or(case.message.as_deref()) else {
        let why = match case.status {
            CaseStatus::Timeout => "tiempo excedido",
            CaseStatus::Error => "error",
            _ => "no superado",
        };
        return Some(format!("Caso {n}: {why}."));
    };
    Some(format!(
        "Caso {n}: se esperaba {expected} y se obtuvo {actual}."
    ))
}

pub fn attempt_from(report: &RunReport, code: String, timed: Option<Timed>) -> Attempt {
    Attempt {
        number: 0,
        date: now_rfc3339(),
        mode: report.mode,
        language: report.language,
        outcome: report.outcome,
        cases: report
            .cases
            .iter()
            .map(|c| AttemptCase {
                number: c.number,
                status: c.status,
            })
            .collect(),
        passed: report.passed,
        total: report.total,
        score: score(report.passed, report.total),
        duration_ms: report.duration_ms,
        note: note(report),
        code,
        time_used_sec: timed.map(|t| t.used_sec),
        time_limit_sec: timed.map(|t| t.limit_sec),
    }
}

#[tauri::command]
pub async fn attempts_list(
    state: State<'_, AppState>,
    attempts: State<'_, Arc<AttemptStore>>,
    id: String,
) -> AppResult<Vec<Attempt>> {
    let folder = state.config().exercises_folder;
    let store = attempts.inner().clone();
    run_blocking(move || store.list(&folder, &id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::report::CaseResult;
    use crate::exercises::fixtures::base;
    use crate::exercises::loading::EXERCISE_FILE;

    fn case(number: usize, hidden: bool, status: CaseStatus) -> CaseResult {
        CaseResult {
            number,
            hidden,
            input: None,
            expected: Some("4".into()),
            actual: Some("5".into()),
            status,
            message: None,
            ms: None,
        }
    }

    fn report(cases: Vec<CaseResult>) -> RunReport {
        let passed = cases
            .iter()
            .filter(|c| c.status == CaseStatus::Passed)
            .count();
        RunReport {
            mode: RunMode::Submit,
            language: Language::Java,
            outcome: Outcome::Completed,
            compile_output: None,
            total: cases.len(),
            cases,
            passed,
            score: None,
            duration_ms: 7,
            output: String::new(),
            output_truncated: false,
            revealed: false,
            progress_error: None,
        }
    }

    fn attempt(r: &RunReport) -> Attempt {
        attempt_from(r, "code".into(), None)
    }

    /// A folder holding exercises `x` and `y`.
    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for id in ["x", "y"] {
            fs::create_dir(dir.path().join(id)).unwrap();
            fs::write(dir.path().join(id).join(EXERCISE_FILE), base()).unwrap();
        }
        dir
    }

    #[test]
    fn lists_newest_first_and_numbers_continue_after_the_cap() {
        let (dir, data) = (folder(), tempfile::tempdir().unwrap());
        let store = AttemptStore::new(data.path());
        let a = attempt(&report(vec![case(1, false, CaseStatus::Passed)]));
        for _ in 0..MAX_PER_EXERCISE + 3 {
            store.record("x", a.clone()).unwrap();
        }
        store.record("y", a).unwrap();
        let list = store.list(dir.path(), "x").unwrap();
        assert_eq!(list.len(), MAX_PER_EXERCISE);
        assert_eq!(list[0].number as usize, MAX_PER_EXERCISE + 3);
        assert_eq!(list.last().unwrap().number, 4);
        assert_eq!(store.list(dir.path(), "y").unwrap()[0].number, 1);
    }

    #[test]
    fn corrupt_file_is_set_aside_and_progress_is_untouched() {
        let (dir, data) = (folder(), tempfile::tempdir().unwrap());
        fs::write(data.path().join("progress.json"), "keep").unwrap();
        fs::write(data.path().join(ATTEMPTS_FILE), "{ roto").unwrap();
        let store = AttemptStore::new(data.path());
        assert!(store.list(dir.path(), "x").unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(data.path().join("attempts.json.invalid")).unwrap(),
            "{ roto"
        );
        let a = attempt(&report(vec![case(1, false, CaseStatus::Passed)]));
        store.record("x", a).unwrap();
        assert_eq!(store.list(dir.path(), "x").unwrap().len(), 1);
        assert_eq!(
            fs::read_to_string(data.path().join("progress.json")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn notes_explain_the_first_failure() {
        let mut r = report(vec![case(1, false, CaseStatus::Passed)]);
        assert_eq!(attempt(&r).note, None);
        assert_eq!(attempt(&r).score, 100);

        r.cases.push(case(2, false, CaseStatus::Failed));
        r.cases.push(case(3, true, CaseStatus::Failed));
        assert_eq!(
            attempt(&r).note.as_deref(),
            Some("Caso 2: se esperaba 4 y se obtuvo 5.")
        );
        r.cases[1].actual = None;
        r.cases[1].message = Some("boom".into());
        assert_eq!(
            attempt(&r).note.as_deref(),
            Some("Caso 2: se esperaba 4 y se obtuvo boom.")
        );
        r.cases[1].message = None;
        r.cases[1].status = CaseStatus::Timeout;
        assert_eq!(attempt(&r).note.as_deref(), Some("Caso 2: tiempo excedido."));

        r.cases.remove(1);
        assert_eq!(
            attempt(&r).note.as_deref(),
            Some("Caso 3 (oculto): no superado.")
        );

        r.outcome = Outcome::CompileError;
        r.compile_output = Some("\n  \nMain.java:3: error: oops\nmore".into());
        assert_eq!(
            attempt(&r).note.as_deref(),
            Some("Error de compilación: Main.java:3: error: oops")
        );
    }

    #[test]
    fn score_matches_the_report_rounding_and_is_zero_without_cases() {
        let r = report(vec![
            case(1, false, CaseStatus::Passed),
            case(2, false, CaseStatus::Passed),
            case(3, false, CaseStatus::Failed),
        ]);
        assert_eq!(attempt(&r).score, 67);
        assert_eq!(attempt(&report(vec![])).score, 0);
    }

    #[test]
    fn timed_is_optional() {
        let r = report(vec![]);
        let free = attempt(&r);
        assert_eq!((free.time_used_sec, free.time_limit_sec), (None, None));
        let timed: Timed = serde_json::from_str(r#"{"usedSec":30,"limitSec":600}"#).unwrap();
        let t = attempt_from(&r, String::new(), Some(timed));
        assert_eq!((t.time_used_sec, t.time_limit_sec), (Some(30), Some(600)));
        assert_eq!(serde_json::to_value(&t).unwrap()["timeLimitSec"], 600);
    }

    #[test]
    fn list_rejects_an_unsafe_id() {
        let (dir, data) = (folder(), tempfile::tempdir().unwrap());
        let store = AttemptStore::new(data.path());
        assert!(matches!(
            store.list(dir.path(), "../x"),
            Err(AppError::Validation(_))
        ));
    }
}
