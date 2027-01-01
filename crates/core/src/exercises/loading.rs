//! Reading the exercises from the user's folder.

use std::fs;
use std::path::Path;

use serde::Serialize;

use super::model::{parse, Difficulty};
use super::validation::validate;
use crate::error::{AppError, AppResult};

pub const EXERCISE_FILE: &str = "exercise.yaml";
/// Maximum size of `exercise.yaml`; guards against accidental files.
pub const MAX_FILE_SIZE: u64 = 1024 * 1024;

/// What the list needs from each exercise.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseSummary {
    pub id: String,
    pub title: String,
    pub topic: String,
    pub difficulty: Option<Difficulty>,
    pub num_cases: usize,
    /// Solving time for timed mode; `None` when the file cannot be read.
    pub max_minutes: Option<u32>,
    pub errors: Vec<String>,
}

/// Summarizes each subfolder of `folder` that has an `exercise.yaml`, sorted
/// by id. An exercise's problems go in its `errors`; it only fails if
/// `folder` cannot be read.
pub fn list(folder: &Path) -> AppResult<Vec<ExerciseSummary>> {
    if !folder.exists() {
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no existe",
            folder.display()
        )));
    }
    if !folder.is_dir() {
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es un directorio",
            folder.display()
        )));
    }
    let mut summaries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path().join(EXERCISE_FILE);
        if id.starts_with('.') || !entry.path().is_dir() || !path.is_file() {
            continue;
        }
        summaries.push(summarize(id, &path));
    }
    summaries.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(summaries)
}

fn summarize(id: String, path: &Path) -> ExerciseSummary {
    match read_text(path).and_then(|text| parse(&text)) {
        Ok(e) => {
            let errors = validate(&e);
            ExerciseSummary {
                // An invalid max_minutes (e.g. 0) must not show as a real time.
                max_minutes: errors.is_empty().then(|| e.solving_minutes()),
                errors,
                id,
                title: e.title,
                topic: e.topic,
                difficulty: Some(e.difficulty),
                num_cases: e.cases.len(),
            }
        }
        Err(problem) => ExerciseSummary {
            title: id.clone(),
            id,
            topic: String::new(),
            difficulty: None,
            num_cases: 0,
            max_minutes: None,
            errors: vec![format!("{EXERCISE_FILE}: {problem}")],
        },
    }
}

pub(crate) fn read_text(path: &Path) -> Result<String, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_SIZE {
        return Err("supera 1 MB".to_string());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "no es texto UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::fixtures::base;
    use crate::exercises::model::Difficulty;
    use std::fs;

    fn write(dir: &Path, id: &str, contents: &[u8]) {
        fs::create_dir_all(dir.join(id)).unwrap();
        fs::write(dir.join(id).join(EXERCISE_FILE), contents).unwrap();
    }

    #[test]
    fn list_returns_summary_of_valid_exercise() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "parentesis", base().as_bytes());
        assert_eq!(
            list(dir.path()).unwrap(),
            vec![ExerciseSummary {
                id: "parentesis".into(),
                title: "Paréntesis balanceados".into(),
                topic: "Pilas".into(),
                difficulty: Some(Difficulty::Medium),
                num_cases: 2,
                max_minutes: Some(30),
                errors: vec![],
            }]
        );
    }

    #[test]
    fn list_hides_max_time_of_exercise_with_validation_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a",
            format!("{}max_minutes: 0\n", base()).as_bytes(),
        );
        let a = &list(dir.path()).unwrap()[0];
        assert_eq!(a.max_minutes, None);
        assert!(!a.errors.is_empty());
    }

    #[test]
    fn list_includes_broken_exercise_with_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", base().as_bytes());
        write(dir.path(), "b", b"title: [sin cerrar");
        let items = list(dir.path()).unwrap();
        assert_eq!(items.len(), 2);
        let b = &items[1];
        assert_eq!(
            (b.id.as_str(), b.title.as_str(), b.topic.as_str()),
            ("b", "b", "")
        );
        assert_eq!(b.difficulty, None);
        assert_eq!(b.errors.len(), 1);
        assert!(b.errors[0].starts_with("exercise.yaml: "), "{:?}", b.errors);
    }

    #[test]
    fn list_includes_validation_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a",
            base().replace("version: 1", "version: 2").as_bytes(),
        );
        let a = &list(dir.path()).unwrap()[0];
        assert_eq!(a.title, "Paréntesis balanceados");
        assert_eq!(a.errors, vec!["version: debe ser 1"]);
    }

    #[test]
    fn list_ignores_hidden_and_folders_without_yaml() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ".git", base().as_bytes());
        fs::create_dir_all(dir.path().join("notas")).unwrap();
        fs::write(dir.path().join("suelto.yaml"), base()).unwrap();
        assert_eq!(list(dir.path()).unwrap(), vec![]);
    }

    #[test]
    fn list_rejects_yaml_larger_than_1mb() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", &vec![b'#'; MAX_FILE_SIZE as usize + 1]);
        assert_eq!(
            list(dir.path()).unwrap()[0].errors,
            vec!["exercise.yaml: supera 1 MB"]
        );
    }

    #[test]
    fn list_rejects_non_utf8_yaml() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", &[0xff, 0xfe]);
        assert_eq!(
            list(dir.path()).unwrap()[0].errors,
            vec!["exercise.yaml: no es texto UTF-8"]
        );
    }

    #[test]
    fn list_sorts_by_id() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "b", base().as_bytes());
        write(dir.path(), "a", base().as_bytes());
        let ids: Vec<_> = list(dir.path())
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, vec!["a", "b"]);
    }

    #[test]
    fn list_missing_folder_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("no");
        let Err(AppError::Config(m)) = list(&path) else {
            panic!("expected AppError::Config");
        };
        assert_eq!(
            m,
            format!("la carpeta de ejercicios «{}» no existe", path.display())
        );
    }

    #[test]
    fn list_folder_that_is_a_file_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("archivo");
        fs::write(&path, "x").unwrap();
        let Err(AppError::Config(m)) = list(&path) else {
            panic!("expected AppError::Config");
        };
        assert_eq!(
            m,
            format!(
                "la carpeta de ejercicios «{}» no es un directorio",
                path.display()
            )
        );
    }

    #[test]
    fn summary_serializes_in_camel_case() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a", base().as_bytes());
        let v = serde_json::to_value(&list(dir.path()).unwrap()[0]).unwrap();
        assert_eq!(v["numCases"], 2);
        assert_eq!(v["difficulty"], "medium");
    }
}
