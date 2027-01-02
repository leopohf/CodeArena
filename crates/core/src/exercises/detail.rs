//! Locating one exercise by id and building the data the exercise screen needs.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use super::loading::{read_text, EXERCISE_FILE};
use super::model::{parse, Difficulty, ExerciseFile};
use super::validation::validate;
use crate::error::{AppError, AppResult};

/// What the exercise screen shows besides the editor.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseDetail {
    pub id: String,
    pub title: String,
    pub topic: String,
    pub difficulty: Difficulty,
    pub statement: String,
    pub num_cases: usize,
}

impl ExerciseDetail {
    pub fn new(id: &str, e: &ExerciseFile) -> Self {
        Self {
            id: id.to_string(),
            title: e.title.clone(),
            topic: e.topic.clone(),
            difficulty: e.difficulty,
            statement: e.statement.clone(),
            num_cases: e.cases.len(),
        }
    }
}

/// Folder of exercise `id` inside `folder`. The id comes from the interface,
/// so anything that could escape `folder` or point at a hidden entry is
/// rejected before touching the disk. `:` is rejected on every platform
/// because on Windows `C:x` would replace the whole path when joined.
pub fn exercise_dir(folder: &Path, id: &str) -> AppResult<PathBuf> {
    let mut components = Path::new(id).components();
    let single_name = matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(name)), None) if name == id
    );
    let unsafe_id = !single_name || id.starts_with('.') || id.contains(['/', '\\', '\0', ':']);
    if unsafe_id {
        return Err(AppError::Validation(
            "identificador de ejercicio no válido".to_string(),
        ));
    }
    let dir = folder.join(id);
    if !dir.join(EXERCISE_FILE).is_file() {
        return Err(AppError::Validation(format!(
            "no existe el ejercicio «{id}»"
        )));
    }
    Ok(dir)
}

/// Reads, parses and validates exercise `id`; the first problem becomes the error.
pub fn load(folder: &Path, id: &str) -> AppResult<ExerciseFile> {
    let path = exercise_dir(folder, id)?.join(EXERCISE_FILE);
    let invalid = |problem: String| AppError::Validation(format!("{EXERCISE_FILE}: {problem}"));
    let exercise = parse(&read_text(&path).map_err(invalid)?).map_err(invalid)?;
    match validate(&exercise).into_iter().next() {
        Some(first) => Err(AppError::Validation(first)),
        None => Ok(exercise),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::exercises::fixtures::base;
    use crate::exercises::loading::EXERCISE_FILE;
    use std::fs;

    fn write_exercise(folder: &Path, id: &str, yaml: &str) {
        fs::create_dir_all(folder.join(id)).unwrap();
        fs::write(folder.join(id).join(EXERCISE_FILE), yaml).unwrap();
    }

    #[test]
    fn rejects_traversal_and_hidden_ids() {
        let dir = tempfile::tempdir().unwrap();
        write_exercise(dir.path(), "ok", &base());
        // Valid folder names on macOS/Linux, but `C:x` escapes the folder on
        // Windows (where they cannot even be created).
        if cfg!(unix) {
            write_exercise(dir.path(), "C:x", &base());
            write_exercise(dir.path(), "a:b", &base());
        }
        for id in [
            "", ".", "..", "../x", "a/b", "a\\b", ".hidden", "a\0b", "C:x", "C:", "a:b",
        ] {
            assert!(
                matches!(exercise_dir(dir.path(), id), Err(AppError::Validation(_))),
                "id {id:?} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_missing_exercise() {
        let dir = tempfile::tempdir().unwrap();
        let Err(AppError::Validation(m)) = exercise_dir(dir.path(), "nope") else {
            panic!("expected AppError::Validation");
        };
        assert_eq!(m, "no existe el ejercicio «nope»");
    }

    #[test]
    fn accepts_existing_exercise_with_spaces_in_name() {
        let dir = tempfile::tempdir().unwrap();
        write_exercise(dir.path(), "mi ejercicio", &base());
        assert_eq!(
            exercise_dir(dir.path(), "mi ejercicio").unwrap(),
            dir.path().join("mi ejercicio")
        );
    }

    #[test]
    fn load_reports_first_validation_error() {
        let dir = tempfile::tempdir().unwrap();
        write_exercise(dir.path(), "a", &base().replace("version: 1", "version: 2"));
        let Err(AppError::Validation(m)) = load(dir.path(), "a") else {
            panic!("expected AppError::Validation");
        };
        assert_eq!(m, "version: debe ser 1");
    }

    #[test]
    fn detail_serializes_camel_case() {
        let dir = tempfile::tempdir().unwrap();
        write_exercise(dir.path(), "a", &base());
        let detail = ExerciseDetail::new("a", &load(dir.path(), "a").unwrap());
        let v = serde_json::to_value(detail).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "difficulty",
                "id",
                "numCases",
                "statement",
                "title",
                "topic"
            ]
        );
        assert_eq!(v["numCases"], 2);
        assert_eq!(v["difficulty"], "medium");
        assert_eq!(v["title"], "Paréntesis balanceados");
    }

    #[test]
    fn validation_error_serializes_with_its_kind() {
        let v = serde_json::to_value(AppError::Validation("x".into())).unwrap();
        assert_eq!(v["kind"], "validation");
    }
}
