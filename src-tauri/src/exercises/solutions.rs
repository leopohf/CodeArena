//! The student's solution files inside each exercise folder.

use std::path::Path;

use super::detail::{exercise_dir, load};
use super::loading::{read_text, MAX_FILE_SIZE};
use super::templates::{starting_code, Language};
use crate::error::{AppError, AppResult, Context};
use crate::files::write_atomic;

/// The solution for `lang`. The first time it is created from the starting
/// code. An unreadable file is reported and left untouched.
pub fn read_solution(folder: &Path, id: &str, lang: Language) -> AppResult<String> {
    let path = exercise_dir(folder, id)?.join(lang.solution_file());
    if path.is_file() {
        return read_text(&path).map_err(|problem| {
            AppError::Validation(format!("{}: {problem}", lang.solution_file()))
        });
    }
    let code = starting_code(lang, &load(folder, id)?)?;
    write_atomic(&path, code.as_bytes()).context("crear tu solución")?;
    Ok(code)
}

pub fn write_solution(folder: &Path, id: &str, lang: Language, code: &str) -> AppResult<()> {
    if code.len() as u64 > MAX_FILE_SIZE {
        return Err(AppError::Validation("la solución supera 1 MB".to_string()));
    }
    let path = exercise_dir(folder, id)?.join(lang.solution_file());
    write_atomic(&path, code.as_bytes()).context("guardar tu solución")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::exercises::fixtures::base;
    use crate::exercises::loading::EXERCISE_FILE;
    use std::fs;

    fn folder_with_exercise() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a").join(EXERCISE_FILE), base()).unwrap();
        dir
    }

    #[test]
    fn read_creates_solution_from_template_once() {
        let dir = folder_with_exercise();
        let code = read_solution(dir.path(), "a", Language::Java).unwrap();
        assert!(code.contains("public static boolean esBalanceada(String s)"));
        assert_eq!(
            fs::read_to_string(dir.path().join("a/Solution.java")).unwrap(),
            code
        );
        write_solution(dir.path(), "a", Language::Java, "// edited\n").unwrap();
        assert_eq!(
            read_solution(dir.path(), "a", Language::Java).unwrap(),
            "// edited\n"
        );
    }

    #[test]
    fn write_then_read_round_trips_unicode() {
        let dir = folder_with_exercise();
        let code = "// ñandú «ok» 🚀\nexport function f() {}\n";
        write_solution(dir.path(), "a", Language::Typescript, code).unwrap();
        assert_eq!(
            read_solution(dir.path(), "a", Language::Typescript).unwrap(),
            code
        );
        assert!(dir.path().join("a/solution.ts").is_file());
    }

    #[test]
    fn read_reports_non_utf8_and_keeps_file() {
        let dir = folder_with_exercise();
        let path = dir.path().join("a/Solution.java");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let Err(AppError::Validation(m)) = read_solution(dir.path(), "a", Language::Java) else {
            panic!("expected AppError::Validation");
        };
        assert_eq!(m, "Solution.java: no es texto UTF-8");
        assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);
    }

    #[test]
    fn read_rejects_files_over_1mb() {
        let dir = folder_with_exercise();
        fs::write(
            dir.path().join("a/solution.ts"),
            vec![b'x'; 1024 * 1024 + 1],
        )
        .unwrap();
        let Err(AppError::Validation(m)) = read_solution(dir.path(), "a", Language::Typescript)
        else {
            panic!("expected AppError::Validation");
        };
        assert_eq!(m, "solution.ts: supera 1 MB");
    }

    #[test]
    fn write_rejects_code_over_1mb() {
        let dir = folder_with_exercise();
        let big = "x".repeat(1024 * 1024 + 1);
        let Err(AppError::Validation(m)) = write_solution(dir.path(), "a", Language::Java, &big)
        else {
            panic!("expected AppError::Validation");
        };
        assert_eq!(m, "la solución supera 1 MB");
        assert!(!dir.path().join("a/Solution.java").exists());
    }

    #[test]
    fn write_rejects_invalid_id_without_touching_disk() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("exercises");
        fs::create_dir_all(folder.join("a")).unwrap();
        fs::write(folder.join("a").join(EXERCISE_FILE), base()).unwrap();
        fs::create_dir_all(root.path().join("escape")).unwrap();
        fs::write(root.path().join("escape").join(EXERCISE_FILE), base()).unwrap();
        assert!(write_solution(&folder, "../escape", Language::Java, "x").is_err());
        assert!(read_solution(&folder, "../escape", Language::Java).is_err());
        assert!(!root.path().join("escape/Solution.java").exists());
    }

    #[test]
    fn write_leaves_no_tmp_file() {
        let dir = folder_with_exercise();
        write_solution(dir.path(), "a", Language::Java, "x").unwrap();
        let mut names: Vec<_> = fs::read_dir(dir.path().join("a"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["Solution.java", "exercise.yaml"]);
    }
}
