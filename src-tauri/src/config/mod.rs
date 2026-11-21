//! App settings in `config.json` (the app's configuration directory).

pub mod appearance;
pub mod commands;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult, Context};
use crate::exercises::templates::Language;
use crate::files::write_atomic;

pub const CONFIG_FILE: &str = "config.json";

/// Persistent settings. Fields added later will carry `#[serde(default)]`
/// so older files can still be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(rename = "exercisesFolder")]
    pub exercises_folder: PathBuf,
    /// Language the exercise screen opens with.
    #[serde(default)]
    pub language: Language,
    /// The student's name, shown on "Mi progreso".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// JDK root forced by the student (it contains `bin/javac`).
    #[serde(rename = "javaHome", default, skip_serializing_if = "Option::is_none")]
    pub java_home: Option<PathBuf>,
    /// `node` executable forced by the student.
    #[serde(rename = "nodePath", default, skip_serializing_if = "Option::is_none")]
    pub node_path: Option<PathBuf>,
    #[serde(default)]
    pub appearance: appearance::Appearance,
    /// AI provider settings; the API key is in the system keychain, not here.
    #[serde(default)]
    pub ai: crate::ai::settings::AiConfig,
}

pub const MAX_NAME_CHARS: usize = 60;

/// Trimmed name; empty means "no name".
pub fn validate_name(name: &str) -> AppResult<Option<String>> {
    let name = name.trim();
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(AppError::Validation(format!(
            "El nombre puede tener como máximo {MAX_NAME_CHARS} caracteres."
        )));
    }
    Ok((!name.is_empty()).then(|| name.to_string()))
}

/// Reads the configuration or creates one with `default_folder`. An
/// unreadable file is set aside as `config.json.invalid` instead of being lost.
pub fn load_or_create(config_dir: &Path, default_folder: PathBuf) -> AppResult<Config> {
    let path = config_dir.join(CONFIG_FILE);
    if path.is_file() {
        // `from_slice` also rejects bytes that are not UTF-8.
        match serde_json::from_slice(&fs::read(&path)?) {
            Ok(config) => return Ok(config),
            Err(_) => fs::rename(&path, config_dir.join(format!("{CONFIG_FILE}.invalid")))?,
        }
    }
    let config = Config {
        exercises_folder: default_folder,
        ..Config::default()
    };
    save(config_dir, &config)?;
    Ok(config)
}

/// Atomic write: an interruption halfway does not leave a truncated `config.json`.
pub fn save(config_dir: &Path, config: &Config) -> AppResult<()> {
    fs::create_dir_all(config_dir)?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| AppError::Config(format!("no se pudo guardar la configuración: {e}")))?;
    write_atomic(&config_dir.join(CONFIG_FILE), json.as_bytes()).context("guardar los ajustes")?;
    Ok(())
}

/// Configuration the app starts with; never fails. If it can be neither read
/// nor saved, the default is used in memory only: the app opens anyway.
pub fn initial_config(config_dir: &Path, default_folder: PathBuf) -> Config {
    load_or_create(config_dir, default_folder.clone()).unwrap_or_else(|e| {
        eprintln!("Could not load or save the configuration: {e}");
        Config {
            exercises_folder: default_folder,
            ..Config::default()
        }
    })
}

/// `<Documents>/CodeArena` (on macOS, `~/Documents/CodeArena`). Each
/// exercise, with its solution, is a subfolder of it.
pub fn default_folder(home: &Path, documents: Option<&Path>) -> PathBuf {
    documents
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join("Documents"))
        .join("CodeArena")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn old_config_gets_default_appearance() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE),
            r#"{"exercisesFolder":"/e","name":"Ana"}"#,
        )
        .unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/other")).unwrap();
        assert_eq!(c.appearance, appearance::Appearance::default());
        assert_eq!(c.name.as_deref(), Some("Ana"));
    }

    #[test]
    fn old_config_without_new_fields_loads() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE),
            r#"{"exercisesFolder":"/e","language":"typescript"}"#,
        )
        .unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/other")).unwrap();
        assert_eq!(c.name, None);
        assert_eq!(c.java_home, None);
        assert_eq!(c.node_path, None);
    }

    #[test]
    fn tool_paths_are_saved_with_english_keys() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config {
            exercises_folder: PathBuf::from("/e"),
            java_home: Some(PathBuf::from("/jdk")),
            node_path: Some(PathBuf::from("/n/node")),
            name: Some("Ana".into()),
            ..Config::default()
        };
        save(dir.path(), &c).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap())
                .unwrap();
        assert_eq!(v["javaHome"], "/jdk");
        assert_eq!(v["nodePath"], "/n/node");
        assert_eq!(v["name"], "Ana");
    }

    #[test]
    fn name_is_trimmed_and_limited() {
        assert_eq!(validate_name("  Ana  ").unwrap(), Some("Ana".to_string()));
        assert_eq!(validate_name("   ").unwrap(), None);
        assert_eq!(
            validate_name(&"ñ".repeat(60)).unwrap(),
            Some("ñ".repeat(60))
        );
        assert!(validate_name(&"a".repeat(61)).is_err());
        assert!(validate_name("Ana\u{7}").is_err());
    }

    #[test]
    fn old_config_without_language_defaults_to_java() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_FILE), r#"{"exercisesFolder":"/e"}"#).unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/other")).unwrap();
        assert_eq!(c.language, Language::Java);
        assert_eq!(c.exercises_folder, PathBuf::from("/e"));
    }

    #[test]
    fn language_is_saved_in_english() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config {
            exercises_folder: PathBuf::from("/e"),
            language: Language::Typescript,
            ..Config::default()
        };
        save(dir.path(), &c).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap())
                .unwrap();
        assert_eq!(v["language"], "typescript");
    }

    #[test]
    fn creates_default_config_if_missing() {
        let dir = tempfile::tempdir().unwrap();
        let config_dir = dir.path().join("cfg");
        let c = load_or_create(&config_dir, PathBuf::from("/e")).unwrap();
        assert_eq!(
            c,
            Config {
                exercises_folder: PathBuf::from("/e"),
                language: Language::Java,
                ..Config::default()
            }
        );
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_dir.join(CONFIG_FILE)).unwrap())
                .unwrap();
        assert_eq!(saved["exercisesFolder"], "/e");
    }

    #[test]
    fn reads_existing_config() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE),
            r#"{"exercisesFolder":"/mis/ejercicios"}"#,
        )
        .unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/e")).unwrap();
        assert_eq!(c.exercises_folder, PathBuf::from("/mis/ejercicios"));
    }

    #[test]
    fn corrupt_config_is_set_aside_and_recreated() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_FILE), "{ roto").unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/e")).unwrap();
        assert_eq!(c.exercises_folder, PathBuf::from("/e"));
        assert_eq!(
            fs::read_to_string(dir.path().join("config.json.invalid")).unwrap(),
            "{ roto"
        );
        assert!(dir.path().join(CONFIG_FILE).is_file());
    }

    #[test]
    fn non_utf8_config_is_set_aside_and_recreated() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_FILE), [0xff, 0xfe]).unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/e")).unwrap();
        assert_eq!(c.exercises_folder, PathBuf::from("/e"));
        assert!(dir.path().join("config.json.invalid").is_file());
    }

    #[test]
    fn initial_config_uses_default_if_it_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        // The configuration directory is a file: it can be neither created nor written.
        let config_dir = dir.path().join("cfg");
        fs::write(&config_dir, "x").unwrap();
        assert_eq!(
            initial_config(&config_dir, PathBuf::from("/e")),
            Config {
                exercises_folder: PathBuf::from("/e"),
                language: Language::Java,
                ..Config::default()
            }
        );
    }

    #[test]
    fn save_and_reload_is_identical() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config {
            exercises_folder: PathBuf::from("/a/b c/ñ"),
            language: Language::Java,
            ..Config::default()
        };
        save(dir.path(), &c).unwrap();
        assert_eq!(
            load_or_create(dir.path(), PathBuf::from("/otra")).unwrap(),
            c
        );
        assert!(!dir.path().join("config.json.tmp").exists());
    }

    #[test]
    fn default_folder_in_documents() {
        assert_eq!(
            default_folder(Path::new("/h"), Some(Path::new("/h/Documentos"))),
            PathBuf::from("/h/Documentos/CodeArena")
        );
    }

    #[test]
    fn default_folder_without_documents_uses_home_documents() {
        assert_eq!(
            default_folder(Path::new("/h"), None),
            PathBuf::from("/h/Documents/CodeArena")
        );
    }
}
