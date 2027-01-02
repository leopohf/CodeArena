//! The one entry point to the backend. Each area adds its operations in its
//! own `api.rs`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::ai::cancel::Generations;
use crate::ai::secrets::SecretStore;
use crate::config::{default_folder, initial_config};
use crate::execution::api::RunRegistry;
use crate::exercises::samples::prepare_folder;
use crate::progress::attempts::AttemptStore;
use crate::progress::store::ProgressStore;
use crate::pty::manager::PtyManager;
use crate::state::AppState;

/// Folders the app works with; the interface knows where the system puts them.
#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    pub documents: Option<PathBuf>,
    /// Where `config.json` lives.
    pub config_dir: PathBuf,
    /// Where the history lives.
    pub data_dir: PathBuf,
    /// Bundled sample exercises.
    pub samples: PathBuf,
    /// Bundled install and check scripts.
    pub scripts: PathBuf,
}

/// Its async operations need a Tokio runtime.
pub struct Core {
    pub(crate) state: AppState,
    pub(crate) paths: Paths,
    pub(crate) progress: Arc<ProgressStore>,
    pub(crate) attempts: Arc<AttemptStore>,
    pub(crate) secrets: Arc<dyn SecretStore>,
    pub(crate) runs: RunRegistry,
    pub(crate) generations: Generations,
    pub(crate) ptys: PtyManager,
}

impl Core {
    /// Loads the configuration and, on first launch, copies the samples.
    pub fn open(paths: Paths, secrets: Arc<dyn SecretStore>) -> Self {
        let default = default_folder(&paths.home, paths.documents.as_deref());
        let config = initial_config(&paths.config_dir, default);
        // If this fails the app still starts: the list will show the folder error.
        if let Err(e) = prepare_folder(&config.exercises_folder, &paths.samples) {
            eprintln!("Could not prepare the exercises folder: {e}");
        }
        Core {
            state: AppState {
                config: Mutex::new(config),
                saving: Default::default(),
                config_dir: paths.config_dir.clone(),
            },
            progress: Arc::new(ProgressStore::new(&paths.data_dir)),
            attempts: Arc::new(AttemptStore::new(&paths.data_dir)),
            secrets,
            runs: RunRegistry::default(),
            generations: Generations::default(),
            ptys: PtyManager::default(),
            paths,
        }
    }

    /// Ends everything still running. Call it before the app closes.
    pub fn shutdown(&self) {
        self.runs.cancel_all();
        self.generations.cancel_all();
        self.ptys.kill_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::secrets::MemoryStore;
    use crate::error::AppError;
    use crate::execution::report::RunMode;
    use crate::execution::tool_for_tests;
    use crate::exercises::templates::Language;
    use std::path::Path;
    use std::time::Duration;

    const ID: &str = "reverse-string";

    fn open() -> (tempfile::TempDir, Arc<Core>) {
        let dir = tempfile::tempdir().unwrap();
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
        let paths = Paths {
            home: dir.path().to_path_buf(),
            documents: None,
            config_dir: dir.path().join("config"),
            data_dir: dir.path().join("data"),
            samples: bundled.join("samples"),
            scripts: bundled.join("scripts"),
        };
        let core = Core::open(paths, Arc::new(MemoryStore::default()));
        (dir, Arc::new(core))
    }

    #[tokio::test]
    async fn open_creates_the_config_and_copies_the_samples() {
        let (dir, core) = open();
        assert!(dir.path().join("config/config.json").is_file());
        assert_eq!(
            core.config().exercises_folder,
            dir.path().join("Documents/CodeArena")
        );
        assert_eq!(core.exercises().await.unwrap().len(), 6);
    }

    #[tokio::test]
    async fn submitting_records_an_attempt_and_a_submission() {
        if tool_for_tests("node").is_none() {
            eprintln!("skipped: node is not in the PATH");
            return;
        }
        let (_dir, core) = open();
        let ts = Language::Typescript;
        let report = core
            .run(1, ID.into(), ts, RunMode::Submit, None)
            .await
            .unwrap();
        assert!(report.score.is_some());
        assert_eq!(core.attempts(ID.into()).await.unwrap().len(), 1);
        assert_eq!(core.progress().await.unwrap().submissions.len(), 1);

        core.run(2, ID.into(), ts, RunMode::Run, None)
            .await
            .unwrap();
        assert_eq!(core.attempts(ID.into()).await.unwrap().len(), 2);
        assert_eq!(
            core.progress().await.unwrap().submissions.len(),
            1,
            "Run is not a submission"
        );
    }

    #[tokio::test]
    async fn a_cancelled_run_is_not_a_submission() {
        if tool_for_tests("node").is_none() {
            eprintln!("skipped: node is not in the PATH");
            return;
        }
        let (_dir, core) = open();
        let ts = Language::Typescript;
        let code = core.read_solution(ID.into(), ts).await.unwrap();
        core.write_solution(ID.into(), ts, format!("while (true) {{}}\n{code}"))
            .await
            .unwrap();
        let running = tokio::spawn({
            let core = core.clone();
            async move { core.run(7, ID.into(), ts, RunMode::Submit, None).await }
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        core.cancel_run(7);
        let result = running.await.unwrap();
        assert!(matches!(result, Err(AppError::Cancelled)), "{result:?}");
        assert!(core.progress().await.unwrap().submissions.is_empty());
        assert!(core.attempts(ID.into()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_setting_that_cannot_be_saved_is_not_kept() {
        let (dir, core) = open();
        core.set_name("Ana".into()).await.unwrap();
        // A file where the folder should be: nothing can be written there.
        let config = dir.path().join("config");
        std::fs::rename(&config, dir.path().join("moved")).unwrap();
        std::fs::write(&config, "").unwrap();

        assert!(core.set_name("Eva".into()).await.is_err());
        assert_eq!(core.config().name.as_deref(), Some("Ana"));
    }

    #[tokio::test]
    async fn an_invalid_java_home_leaves_the_config_untouched() {
        let (dir, core) = open();
        let before = core.config();
        assert!(core.set_java_home(dir.path().join("nope")).await.is_err());
        assert_eq!(core.config(), before);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn shutdown_kills_the_shells() {
        let (_dir, core) = open();
        let (tx, rx) = std::sync::mpsc::channel();
        core.spawn_shell(ID, 80, 24, |_| {}, move |_| tx.send(()).unwrap())
            .unwrap();
        assert!(rx.try_recv().is_err(), "the shell is running");
        core.shutdown();
        rx.recv_timeout(Duration::from_secs(5))
            .expect("the shell ended");
    }
}
