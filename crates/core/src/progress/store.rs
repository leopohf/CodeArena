//! `progress.json`: the submissions, written atomically.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::exercises::templates::Language;
use crate::files::write_atomic;

pub const PROGRESS_FILE: &str = "progress.json";
const FORMAT_VERSION: u32 = 1;

/// One "Enviar". Stored and sent to the interface with these exact keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Submission {
    pub exercise: String,
    /// Kept so the history still reads well if the exercise is deleted.
    pub title: String,
    /// RFC 3339, UTC.
    pub date: String,
    pub language: Language,
    pub passed: usize,
    pub total: usize,
    pub score: u32,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub version: u32,
    pub submissions: Vec<Submission>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            submissions: Vec::new(),
        }
    }
}

pub struct ProgressStore {
    path: PathBuf,
    /// Serializes read-modify-write so concurrent records are never lost.
    lock: Mutex<()>,
    /// Where an unreadable history was moved, to tell the student.
    recovered: Mutex<Option<PathBuf>>,
}

impl ProgressStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(PROGRESS_FILE),
            lock: Mutex::new(()),
            recovered: Mutex::new(None),
        }
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn load(&self) -> AppResult<Progress> {
        let _guard = self.guard();
        self.read()
    }

    /// Missing file: empty history. Unreadable file: set aside as
    /// `progress.json.invalid` (numbered if taken) so nothing is lost.
    fn read(&self) -> AppResult<Progress> {
        if !self.path.is_file() {
            return Ok(Progress::default());
        }
        match serde_json::from_slice::<Progress>(&fs::read(&self.path)?) {
            Ok(progress) => Ok(progress),
            Err(_) => {
                let aside = self.free_invalid_path();
                fs::rename(&self.path, &aside)?;
                *self.recovered.lock().unwrap_or_else(|p| p.into_inner()) = Some(aside);
                Ok(Progress::default())
            }
        }
    }

    fn free_invalid_path(&self) -> PathBuf {
        let base = format!("{PROGRESS_FILE}.invalid");
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let mut candidate = dir.join(&base);
        let mut n = 1;
        while candidate.exists() {
            candidate = dir.join(format!("{base}.{n}"));
            n += 1;
        }
        candidate
    }

    /// Path of the last unreadable history set aside in this session.
    pub fn recovered_from(&self) -> Option<String> {
        self.recovered
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .map(|p| p.display().to_string())
    }

    pub fn record(&self, submission: Submission) -> AppResult<()> {
        let _guard = self.guard();
        let mut progress = self.read()?;
        // Rewriting a newer format would drop the fields this version does
        // not know about.
        if progress.version > FORMAT_VERSION {
            return Err(AppError::Validation(
                "Tu historial es de una versión más nueva de CodeArena; actualiza la aplicación para seguir guardando envíos."
                    .to_string(),
            ));
        }
        progress.submissions.push(submission);
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(&progress)
            .map_err(|e| AppError::Config(format!("no se pudo guardar el progreso: {e}")))?;
        write_atomic(&self.path, json.as_bytes())?;
        Ok(())
    }

    /// Submissions of `exercise` that did not score 100.
    pub fn failed_count(&self, exercise: &str) -> AppResult<usize> {
        Ok(self
            .load()?
            .submissions
            .iter()
            .filter(|s| s.exercise == exercise && s.score < 100)
            .count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;

    fn sub(exercise: &str, score: u32) -> Submission {
        Submission {
            exercise: exercise.into(),
            title: "Título".into(),
            date: "2026-11-19T15:15:03Z".into(),
            language: Language::Java,
            passed: 1,
            total: 2,
            score,
            duration_ms: 12,
        }
    }

    #[test]
    fn missing_file_is_empty_progress() {
        let dir = tempfile::tempdir().unwrap();
        let p = ProgressStore::new(dir.path()).load().unwrap();
        assert_eq!(p.version, 1);
        assert!(p.submissions.is_empty());
    }

    #[test]
    fn record_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        store.record(sub("a", 50)).unwrap();
        store.record(sub("b", 100)).unwrap();
        let p = store.load().unwrap();
        assert_eq!(p.submissions, vec![sub("a", 50), sub("b", 100)]);
        let raw = fs::read_to_string(dir.path().join(PROGRESS_FILE)).unwrap();
        assert!(raw.contains("\"duration_ms\": 12"), "{raw}");
    }

    #[test]
    fn record_is_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        store.record(sub("a", 50)).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, [PROGRESS_FILE]);
        let raw = fs::read_to_string(dir.path().join(PROGRESS_FILE)).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&raw).is_ok());
    }

    #[test]
    fn corrupt_progress_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        fs::write(dir.path().join(PROGRESS_FILE), "{ roto").unwrap();
        assert_eq!(store.recovered_from(), None);
        assert!(store.load().unwrap().submissions.is_empty());
        assert_eq!(
            fs::read_to_string(dir.path().join("progress.json.invalid")).unwrap(),
            "{ roto"
        );
        // The student is told where the old history went.
        let recovered = store.recovered_from().unwrap();
        assert!(recovered.ends_with("progress.json.invalid"), "{recovered}");
        fs::write(dir.path().join(PROGRESS_FILE), "otra vez").unwrap();
        assert!(store.load().unwrap().submissions.is_empty());
        assert_eq!(
            fs::read_to_string(dir.path().join("progress.json.invalid.1")).unwrap(),
            "otra vez"
        );
        // Recording after a corruption starts a fresh, valid history.
        store.record(sub("a", 10)).unwrap();
        assert_eq!(store.load().unwrap().submissions.len(), 1);
    }

    #[test]
    fn newer_progress_version_is_not_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        let future = r#"{"version":2,"submissions":[],"badges":["x"]}"#;
        fs::write(dir.path().join(PROGRESS_FILE), future).unwrap();
        let err = store.record(sub("a", 10)).unwrap_err().to_string();
        assert!(err.contains("versión más nueva"), "{err}");
        assert_eq!(
            fs::read_to_string(dir.path().join(PROGRESS_FILE)).unwrap(),
            future,
            "unknown fields survive"
        );
    }

    #[test]
    fn failed_count_counts_scores_below_100_per_exercise() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProgressStore::new(dir.path());
        for score in [0, 99, 100, 50] {
            store.record(sub("a", score)).unwrap();
        }
        store.record(sub("b", 0)).unwrap();
        assert_eq!(store.failed_count("a").unwrap(), 3);
        assert_eq!(store.failed_count("b").unwrap(), 1);
        assert_eq!(store.failed_count("c").unwrap(), 0);
    }

    #[test]
    fn concurrent_records_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(ProgressStore::new(dir.path()));
        let handles: Vec<_> = (0..8)
            .map(|t| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for i in 0..10 {
                        store.record(sub(&format!("e{t}-{i}"), 0)).unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(store.load().unwrap().submissions.len(), 80);
    }
}
