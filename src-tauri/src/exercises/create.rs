//! Writing a reviewed AI draft into the exercises folder: a new exercise
//! folder, or new cases appended to an existing one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::detail::{exercise_dir, load};
use super::loading::{EXERCISE_FILE, MAX_FILE_SIZE};
use super::model::{ExerciseFile, TestCase};
use super::templates::Language;
use super::validation::validate;
use crate::ai::generate::{CasesDraft, ExerciseDraft, ReferenceCode};
use crate::error::{AppError, AppResult, Context};
use crate::files::write_atomic;

/// Folder inside the exercise that holds the reference solution.
pub const REFERENCE_DIR: &str = "reference";
const MAX_ID_CHARS: usize = 48;

/// Reference file name (class `Reference` / module `reference.ts`).
pub fn reference_file(language: Language) -> &'static str {
    match language {
        Language::Java => "Reference.java",
        Language::Typescript => "reference.ts",
    }
}

/// The exercise's saved reference, if it has one (TypeScript first).
pub fn existing_reference(dir: &Path) -> AppResult<Option<ReferenceCode>> {
    for language in [Language::Typescript, Language::Java] {
        let path = dir.join(REFERENCE_DIR).join(reference_file(language));
        if path.is_file() {
            let code = super::loading::read_text(&path).map_err(|problem| {
                AppError::Validation(format!(
                    "{REFERENCE_DIR}/{}: {problem}",
                    reference_file(language)
                ))
            })?;
            return Ok(Some(ReferenceCode { language, code }));
        }
    }
    Ok(None)
}

/// Folder name for `title`: lowercase ASCII, accents folded, other
/// characters turned into single `-`, at most 48 characters; `exercise` when
/// nothing is left. `-2`, `-3`… are added while `taken` says the name is used.
pub fn slug(title: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        match fold(c) {
            Some(c) => base.push(c),
            None if !base.ends_with('-') => base.push('-'),
            None => {}
        }
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "exercise" } else { base };
    let reserved = matches!(base, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|p| {
            base.strip_prefix(p)
                .is_some_and(|d| matches!(d, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        });
    let base = if reserved {
        format!("{base}-1")
    } else {
        base.to_string()
    };
    let base = base.as_str();
    let fit = |suffix: &str| {
        let head: String = base.chars().take(MAX_ID_CHARS - suffix.len()).collect();
        format!("{}{suffix}", head.trim_end_matches('-'))
    };
    let mut candidate = fit("");
    let mut n = 2u32;
    while taken(&candidate) {
        candidate = fit(&format!("-{n}"));
        n += 1;
    }
    candidate
}

/// `c` as a lowercase ASCII letter or digit (accents dropped), if it is one.
fn fold(c: char) -> Option<char> {
    if c.is_ascii_alphanumeric() {
        return Some(c.to_ascii_lowercase());
    }
    let folded = match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        _ => return None,
    };
    Some(folded)
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::Validation(message.into())
}

/// The validator's verdict plus the rules a confirmed draft must meet.
fn check_exercise(e: &ExerciseFile) -> AppResult<()> {
    let errors = validate(e);
    if !errors.is_empty() {
        return Err(invalid(format!(
            "El ejercicio no es válido: {}",
            errors.join("; ")
        )));
    }
    if e.cases.is_empty() {
        return Err(invalid("El ejercicio necesita al menos un caso."));
    }
    if !e.cases.iter().any(|c| c.visible) {
        return Err(invalid("El ejercicio necesita al menos un caso visible."));
    }
    Ok(())
}

fn check_reference(r: &ReferenceCode) -> AppResult<()> {
    if r.code.trim().is_empty() {
        return Err(invalid("La solución de referencia está vacía."));
    }
    if r.code.len() as u64 > MAX_FILE_SIZE {
        return Err(invalid("La solución de referencia supera 1 MB."));
    }
    Ok(())
}

fn yaml(e: &ExerciseFile) -> AppResult<String> {
    serde_saphyr::to_string(e).map_err(|_| invalid("No se pudo preparar el archivo exercise.yaml."))
}

type WriteFile<'a> = &'a dyn Fn(&Path, &[u8]) -> io::Result<()>;

/// Creates the exercise folder for `draft` and returns its id. Everything is
/// written to a hidden staging folder first and renamed at the end, so a
/// failure leaves nothing behind. An existing folder is never touched.
pub fn create_exercise(folder: &Path, draft: &ExerciseDraft) -> AppResult<String> {
    create_with(folder, draft, &|path, contents| {
        write_atomic(path, contents)
    })
}

fn create_with(folder: &Path, draft: &ExerciseDraft, write: WriteFile) -> AppResult<String> {
    check_exercise(&draft.exercise)?;
    check_reference(&draft.reference)?;
    if !folder.is_dir() {
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no existe",
            folder.display()
        )));
    }
    let used = |name: &str| fs::symlink_metadata(folder.join(name)).is_ok();
    let id = slug(&draft.exercise.title, &|id| {
        used(id) || used(&staging_name(id))
    });
    let staging = folder.join(staging_name(&id));
    fs::create_dir(&staging).context("crear la carpeta del ejercicio")?;
    let result = fill_and_publish(&staging, &folder.join(&id), draft, write);
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result.map(|()| id)
}

fn staging_name(id: &str) -> String {
    format!(".{id}.staging")
}

fn fill_and_publish(
    staging: &Path,
    target: &Path,
    draft: &ExerciseDraft,
    write: WriteFile,
) -> AppResult<()> {
    let text = yaml(&draft.exercise)?;
    write(&staging.join(EXERCISE_FILE), text.as_bytes()).context("guardar exercise.yaml")?;
    let reference = reference_path(staging, draft.reference.language);
    fs::create_dir(staging.join(REFERENCE_DIR)).context("guardar la solución de referencia")?;
    write(&reference, draft.reference.code.as_bytes())
        .context("guardar la solución de referencia")?;
    // Renaming onto an empty folder would replace it: never overwrite.
    if fs::symlink_metadata(target).is_ok() {
        return Err(invalid(
            "Ya existe una carpeta con ese nombre; vuelve a intentarlo.",
        ));
    }
    fs::rename(staging, target).context("crear la carpeta del ejercicio")
}

fn reference_path(dir: &Path, language: Language) -> PathBuf {
    dir.join(REFERENCE_DIR).join(reference_file(language))
}

/// Appends the draft's cases to exercise `id`, skipping inputs it already
/// has. The previous file is kept as `exercise.yaml.bak` (comments in the
/// YAML are not preserved; the backup has them).
pub fn add_cases(folder: &Path, id: &str, draft: &CasesDraft) -> AppResult<()> {
    let dir = exercise_dir(folder, id)?;
    let mut exercise = load(folder, id)?;
    let mut added: Vec<TestCase> = Vec::new();
    for case in &draft.cases {
        let known = exercise
            .cases
            .iter()
            .chain(&added)
            .any(|c| c.input == case.input);
        if !known {
            added.push(case.clone());
        }
    }
    if added.is_empty() {
        return Err(invalid(
            "No hay casos nuevos: todos ya estaban en el ejercicio.",
        ));
    }
    exercise.cases.extend(added);
    check_exercise(&exercise)?;
    let new_reference = match &draft.reference {
        Some(r) if existing_reference(&dir)?.is_none() => {
            check_reference(r)?;
            Some(r)
        }
        _ => None,
    };
    let text = yaml(&exercise)?;

    if let Some(r) = new_reference {
        fs::create_dir_all(dir.join(REFERENCE_DIR)).context("guardar la solución de referencia")?;
        write_atomic(&reference_path(&dir, r.language), r.code.as_bytes())
            .context("guardar la solución de referencia")?;
    }
    let path = dir.join(EXERCISE_FILE);
    fs::copy(&path, dir.join(format!("{EXERCISE_FILE}.bak")))
        .context("guardar la copia de exercise.yaml")?;
    write_atomic(&path, text.as_bytes()).context("guardar exercise.yaml")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::loading::list;
    use crate::exercises::model::{Difficulty, FunctionSpec, Parameter, Templates};
    use serde_json::json;

    fn exercise(cases: &[(i64, bool)]) -> ExerciseFile {
        ExerciseFile {
            version: 1,
            title: "Paréntesis balanceados!".into(),
            topic: "Pilas".into(),
            difficulty: Difficulty::Medium,
            statement: "Devuelve el doble.\n\n```java\ndoble(2) // 4\n```\n".into(),
            function: FunctionSpec {
                name: "doble".into(),
                parameters: vec![Parameter {
                    name: "n".into(),
                    type_name: "int".into(),
                }],
                returns: "int".into(),
            },
            time_limit_ms: Some(2000),
            max_minutes: None,
            templates: Some(Templates {
                java: Some("public class Solution {}\n".into()),
                typescript: Some("export function doble(n: number): number { return 0; }\n".into()),
            }),
            cases: cases
                .iter()
                .map(|&(n, visible)| TestCase {
                    input: vec![json!(n)],
                    expected: json!(2 * n),
                    visible,
                })
                .collect(),
        }
    }

    fn draft() -> ExerciseDraft {
        ExerciseDraft {
            exercise: exercise(&[(1, true), (2, true), (3, true), (4, false)]),
            reference: ReferenceCode {
                language: Language::Typescript,
                code: "export function doble(n: number): number { return 2 * n; }\n".into(),
            },
            discarded: vec![],
        }
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn slug_is_unique_and_ascii() {
        let taken = |s: &str| s == "parentesis-balanceados";
        assert_eq!(
            slug("Paréntesis balanceados!", &taken),
            "parentesis-balanceados-2"
        );
        let two = |s: &str| s == "suma" || s == "suma-2";
        assert_eq!(slug("Suma", &two), "suma-3");
        let free = |_: &str| false;
        assert_eq!(slug("  Año: ¿Niño Über?  ", &free), "ano-nino-uber");
        assert_eq!(slug("¡¿!?", &free), "exercise");
        assert_eq!(slug("日本", &free), "exercise");
        assert_eq!(slug("CON", &free), "con-1");
        assert_eq!(slug("Aux", &free), "aux-1");
        assert_eq!(slug("com3", &free), "com3-1");
        assert_eq!(slug("LPT9", &free), "lpt9-1");
        assert_eq!(slug("com10", &free), "com10");
        assert_eq!(slug("console", &free), "console");
        assert_eq!(slug("nul", &|s: &str| s == "nul-1"), "nul-1-2");
        let long = slug(&"palabra ".repeat(20), &free);
        assert!(long.len() <= 48 && !long.ends_with('-'), "{long}");
        let a48 = "a".repeat(48);
        let first = |s: &str| s == a48;
        assert_eq!(slug(&"a".repeat(60), &free), a48);
        assert_eq!(
            slug(&"a".repeat(60), &first),
            format!("{}-2", "a".repeat(46))
        );
    }

    #[test]
    fn create_writes_folder_atomically() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("parentesis-balanceados")).unwrap();
        let fail_reference = |path: &Path, contents: &[u8]| {
            if path.ends_with("reference.ts") {
                Err(io::Error::other("disco roto"))
            } else {
                fs::write(path, contents)
            }
        };
        assert!(create_with(dir.path(), &draft(), &fail_reference).is_err());
        assert_eq!(entries(dir.path()), ["parentesis-balanceados"]);
        assert!(entries(&dir.path().join("parentesis-balanceados")).is_empty());

        let id = create_exercise(dir.path(), &draft()).unwrap();
        assert_eq!(id, "parentesis-balanceados-2");
        assert_eq!(
            entries(dir.path()),
            ["parentesis-balanceados", "parentesis-balanceados-2"]
        );
        let created = dir.path().join(&id);
        assert_eq!(entries(&created), ["exercise.yaml", "reference"]);
        assert_eq!(
            fs::read_to_string(created.join("reference/reference.ts")).unwrap(),
            draft().reference.code
        );
    }

    #[test]
    fn create_rejects_invalid_drafts() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = draft();
        d.exercise.function.name = "class".into();
        let e = create_exercise(dir.path(), &d).unwrap_err().to_string();
        assert!(e.contains("function.name"), "{e}");
        let mut d = draft();
        d.exercise.cases.clear();
        assert!(create_exercise(dir.path(), &d).is_err());
        let mut d = draft();
        d.exercise.cases.iter_mut().for_each(|c| c.visible = false);
        let e = create_exercise(dir.path(), &d).unwrap_err().to_string();
        assert_eq!(e, "El ejercicio necesita al menos un caso visible.");
        let mut d = draft();
        d.reference.code = "  ".into();
        assert!(create_exercise(dir.path(), &d).is_err());
        assert!(entries(dir.path()).is_empty());
    }

    #[test]
    fn created_exercise_lists_without_errors() {
        let dir = tempfile::tempdir().unwrap();
        let id = create_exercise(dir.path(), &draft()).unwrap();
        let listed = list(dir.path()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);
        assert_eq!(listed[0].errors, Vec::<String>::new());
        assert_eq!(listed[0].num_cases, 4);
        assert_eq!(listed[0].title, "Paréntesis balanceados!");
        let loaded = load(dir.path(), &id).unwrap();
        assert_eq!(loaded.statement, draft().exercise.statement);
        assert_eq!(
            loaded.cases.iter().filter(|c| c.visible).count(),
            3,
            "visibility survives the round trip"
        );
    }

    #[test]
    fn add_cases_skips_duplicates_and_keeps_backup() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = draft();
        d.exercise.cases.truncate(2);
        d.reference.language = Language::Java;
        d.reference.code = "public class Reference {}\n".into();
        let id = create_exercise(dir.path(), &d).unwrap();
        let ex = dir.path().join(&id);
        let before = fs::read_to_string(ex.join(EXERCISE_FILE)).unwrap();

        let new = CasesDraft {
            cases: vec![
                TestCase {
                    input: vec![json!(2)],
                    expected: json!(4),
                    visible: true,
                },
                TestCase {
                    input: vec![json!(9)],
                    expected: json!(18),
                    visible: false,
                },
                TestCase {
                    input: vec![json!(9)],
                    expected: json!(18),
                    visible: false,
                },
            ],
            reference: Some(ReferenceCode {
                language: Language::Typescript,
                code: "export function doble(n: number) { return 2 * n; }\n".into(),
            }),
            discarded: vec![],
        };
        add_cases(dir.path(), &id, &new).unwrap();
        let after = load(dir.path(), &id).unwrap();
        let inputs: Vec<_> = after.cases.iter().map(|c| c.input[0].clone()).collect();
        assert_eq!(inputs, [json!(1), json!(2), json!(9)]);
        assert_eq!(
            fs::read_to_string(ex.join("exercise.yaml.bak")).unwrap(),
            before
        );
        // It already had a reference: the draft's one is not written.
        assert_eq!(entries(&ex.join(REFERENCE_DIR)), ["Reference.java"]);
        assert!(!ex.join("exercise.yaml.tmp").exists());

        // Nothing new: an error, and the file is untouched.
        let current = fs::read_to_string(ex.join(EXERCISE_FILE)).unwrap();
        let mut same = new.clone();
        same.cases.truncate(1);
        assert!(add_cases(dir.path(), &id, &same).is_err());
        assert_eq!(fs::read_to_string(ex.join(EXERCISE_FILE)).unwrap(), current);

        // Invalid ids never reach the disk.
        assert!(add_cases(dir.path(), "../x", &new).is_err());
    }

    #[test]
    fn add_cases_writes_a_new_reference_and_rejects_bad_cases() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(
            dir.path().join("a").join(EXERCISE_FILE),
            crate::exercises::fixtures::base(),
        )
        .unwrap();
        let bad = CasesDraft {
            cases: vec![TestCase {
                input: vec![json!(1)],
                expected: json!(true),
                visible: false,
            }],
            reference: None,
            discarded: vec![],
        };
        let e = add_cases(dir.path(), "a", &bad).unwrap_err().to_string();
        assert!(e.contains("cases[2].input[0]"), "{e}");
        assert!(!dir.path().join("a/exercise.yaml.bak").exists());

        let good = CasesDraft {
            cases: vec![TestCase {
                input: vec![json!("[]")],
                expected: json!(true),
                visible: false,
            }],
            reference: Some(ReferenceCode {
                language: Language::Java,
                code: "public class Reference {}\n".into(),
            }),
            discarded: vec![],
        };
        add_cases(dir.path(), "a", &good).unwrap();
        assert_eq!(load(dir.path(), "a").unwrap().cases.len(), 3);
        assert_eq!(
            existing_reference(&dir.path().join("a")).unwrap(),
            good.reference
        );
    }
}
