//! Sample exercises bundled with the app and preparation of the folder.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Gets the exercises folder ready. If it does not exist, creates it (with its
/// parents), copies every subfolder of `samples` into it and returns `true`.
/// If it already exists as a directory, touches nothing and returns `false`.
///
/// The copy goes to a sibling staging folder that is renamed at the end: if
/// something fails, no half-copied folder is left behind that would prevent
/// retrying on the next launch.
pub fn prepare_folder(folder: &Path, samples: &Path) -> AppResult<bool> {
    if folder.exists() {
        if folder.is_dir() {
            return Ok(false);
        }
        return Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es un directorio",
            folder.display()
        )));
    }
    if !samples.is_dir() {
        return Err(AppError::Config(format!(
            "no se encuentran los ejercicios de ejemplo en «{}»",
            samples.display()
        )));
    }
    let staging = staging_path(folder)?;
    if staging.exists() {
        // Leftover from an earlier interrupted attempt; it is ours and can be removed.
        fs::remove_dir_all(&staging)?;
    }
    let result = copy_samples(samples, &staging).and_then(|()| {
        fs::rename(&staging, folder)?;
        Ok(())
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result.map(|()| true)
}

/// `<parent>/.<name>.staging`, on the same file system as `folder` so the
/// final rename is atomic.
fn staging_path(folder: &Path) -> AppResult<PathBuf> {
    match (folder.parent(), folder.file_name()) {
        (Some(parent), Some(name)) => {
            fs::create_dir_all(parent)?;
            Ok(parent.join(format!(".{}.staging", name.to_string_lossy())))
        }
        _ => Err(AppError::Config(format!(
            "la carpeta de ejercicios «{}» no es válida",
            folder.display()
        ))),
    }
}

fn copy_samples(samples: &Path, target: &Path) -> AppResult<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(samples)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Copies `source` into `target` recursively.
fn copy_dir(source: &Path, target: &Path) -> AppResult<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir(&path, &target.join(entry.file_name()))?;
        } else if file_type.is_file() || (file_type.is_symlink() && path.is_file()) {
            // A link to a file is copied as that file (fs::copy follows it);
            // links to folders are skipped, so a loop cannot recurse forever.
            fs::copy(&path, target.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::exercises::loading::{list, EXERCISE_FILE};
    use std::fs;
    use std::path::PathBuf;

    fn bundled_samples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/samples")
    }

    /// Creates a samples folder with one exercise `a`.
    fn test_samples(dir: &Path) -> PathBuf {
        let samples = dir.join("samples");
        fs::create_dir_all(samples.join("a")).unwrap();
        fs::write(samples.join("a").join(EXERCISE_FILE), "content").unwrap();
        samples
    }

    #[test]
    fn prepare_folder_without_samples_leaves_no_partial_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("exercises");
        assert!(prepare_folder(&folder, &dir.path().join("missing")).is_err());
        assert!(!folder.exists(), "no empty folder must be left behind");
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            0,
            "nor staging folders"
        );
    }

    #[test]
    fn prepare_folder_replaces_previous_staging() {
        let dir = tempfile::tempdir().unwrap();
        let samples = test_samples(dir.path());
        let folder = dir.path().join("exercises");
        let staging = dir.path().join(".exercises.staging");
        fs::create_dir_all(staging.join("junk")).unwrap();
        assert!(prepare_folder(&folder, &samples).unwrap());
        assert!(folder.join("a").join(EXERCISE_FILE).is_file());
        assert!(!folder.join("junk").exists());
        assert!(!staging.exists());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_sample_files_are_copied_as_files() {
        let dir = tempfile::tempdir().unwrap();
        let samples = dir.path().join("samples");
        let shared = dir.path().join("shared.yaml");
        fs::write(&shared, "content").unwrap();
        fs::create_dir_all(samples.join("a")).unwrap();
        std::os::unix::fs::symlink(&shared, samples.join("a").join(EXERCISE_FILE)).unwrap();
        let folder = dir.path().join("CodeArena");
        prepare_folder(&folder, &samples).unwrap();
        let copied = folder.join("a").join(EXERCISE_FILE);
        assert!(!copied.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(copied).unwrap(), "content");
    }

    #[test]
    fn bundled_samples_are_valid() {
        let items = list(&bundled_samples()).unwrap();
        assert_eq!(items.len(), 6);
        for summary in &items {
            assert!(
                summary.errors.is_empty(),
                "{}: {:?}",
                summary.id,
                summary.errors
            );
        }
    }

    #[test]
    fn prepare_folder_creates_and_copies_samples() {
        let dir = tempfile::tempdir().unwrap();
        let samples = test_samples(dir.path());
        let folder = dir.path().join("user").join("exercises");

        assert!(prepare_folder(&folder, &samples).unwrap());
        assert_eq!(
            fs::read_to_string(folder.join("a").join(EXERCISE_FILE)).unwrap(),
            "content"
        );
    }

    #[test]
    fn prepare_folder_leaves_existing_folder_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let samples = test_samples(dir.path());
        let folder = dir.path().join("exercises");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("previous.txt"), "mine").unwrap();

        assert!(!prepare_folder(&folder, &samples).unwrap());
        assert_eq!(
            fs::read_to_string(folder.join("previous.txt")).unwrap(),
            "mine"
        );
        assert!(!folder.join("a").exists());
    }

    #[test]
    fn prepare_folder_fails_if_it_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let samples = test_samples(dir.path());
        let folder = dir.path().join("exercises");
        fs::write(&folder, "not a folder").unwrap();

        match prepare_folder(&folder, &samples) {
            Err(AppError::Config(message)) => assert_eq!(
                message,
                format!(
                    "la carpeta de ejercicios «{}» no es un directorio",
                    folder.display()
                )
            ),
            other => panic!("expected AppError::Config, got {other:?}"),
        }
        assert_eq!(fs::read_to_string(&folder).unwrap(), "not a folder");
    }
}
