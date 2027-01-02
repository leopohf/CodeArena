//! The only door to `codearena-core` from the interface.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use codearena_core::ai::secrets::SecretStore;
use codearena_core::error::{AppError, AppResult};
use codearena_core::{Core, Paths};
use gpui_kit::{App, AppContext, Global, Task};
use tokio::runtime::Runtime;

/// Names the folders of the settings and the history. Never change it:
/// students would start from nothing.
pub const IDENTIFIER: &str = "app.codearena.desktop";
/// A build that is not packaged keeps its own, apart from the real ones.
const DEVELOPMENT: &str = "app.codearena.desktop.preview";

pub struct Backend {
    core: Arc<Core>,
    runtime: Runtime,
    /// What the interface remembers, such as the size of its panels.
    ui_file: PathBuf,
}

impl Global for Backend {}

impl Backend {
    pub fn install(paths: Paths, secrets: Arc<dyn SecretStore>, cx: &mut App) {
        let ui_file = paths.data_dir.join("ui.json");
        let core = Arc::new(Core::open(paths, secrets));
        cx.set_global(Backend {
            core,
            ui_file,
            runtime: Runtime::new().expect("start the Tokio runtime"),
        });
    }

    pub fn core(cx: &App) -> &Arc<Core> {
        &cx.global::<Backend>().core
    }

    pub fn ui_file(cx: &App) -> &Path {
        &cx.global::<Backend>().ui_file
    }

    /// Runs `work` and blocks the window until it ends: only for quitting.
    pub fn block<T, F>(cx: &App, work: impl FnOnce(Arc<Core>) -> F) -> T
    where
        F: Future<Output = T>,
    {
        let backend = cx.global::<Backend>();
        backend.runtime.block_on(work(backend.core.clone()))
    }

    /// Runs `work` off the UI thread. Dropping the task stops waiting for the
    /// result; it does not stop the work.
    pub fn call<T, F>(cx: &App, work: impl FnOnce(Arc<Core>) -> F) -> Task<AppResult<T>>
    where
        T: Send + 'static,
        F: Future<Output = AppResult<T>> + Send + 'static,
    {
        let backend = cx.global::<Backend>();
        let running = backend.runtime.spawn(work(backend.core.clone()));
        cx.background_spawn(async move {
            running
                .await
                .unwrap_or_else(|_| Err(AppError::Config("la operación se interrumpió".into())))
        })
    }
}

/// Where this system keeps the app's files. `None` without a home folder.
pub fn system_paths() -> Option<Paths> {
    let packaged = std::env::current_exe().ok().and_then(|exe| resources(&exe));
    let (identifier, bundled) = match packaged {
        Some(folder) => (IDENTIFIER, folder),
        None => {
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
            (DEVELOPMENT, source)
        }
    };
    Some(Paths {
        home: dirs::home_dir()?,
        documents: dirs::document_dir(),
        config_dir: dirs::config_dir()?.join(identifier),
        data_dir: dirs::data_dir()?.join(identifier),
        samples: bundled.join("samples"),
        scripts: bundled.join("scripts"),
    })
}

/// Where the package of each system puts the samples and the scripts.
fn resources(exe: &Path) -> Option<PathBuf> {
    let folder = exe.parent()?;
    let candidates = [
        // CodeArena.app/Contents/MacOS
        folder.join("../Resources"),
        // /usr/bin, also inside an AppImage
        folder.join("../lib").join(exe.file_name()?),
        // The folder of the Windows installer
        folder.to_path_buf(),
    ];
    candidates
        .into_iter()
        .find(|folder| folder.join("samples").is_dir() && folder.join("scripts").is_dir())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use codearena_core::ai::secrets::MemoryStore;
    use codearena_core::config::appearance::Theme;
    use codearena_core::exercises::templates::Language;

    use super::*;

    #[test]
    fn finds_the_resources_of_each_package() {
        for (exe, resources_in) in [
            (
                "CodeArena.app/Contents/MacOS/codearena",
                "CodeArena.app/Contents/Resources",
            ),
            ("usr/bin/codearena", "usr/lib/codearena"),
            ("CodeArena/codearena.exe", "CodeArena"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let exe = root.path().join(exe);
            fs::create_dir_all(exe.parent().unwrap()).unwrap();
            assert_eq!(resources(&exe), None, "{exe:?}");
            let folder = root.path().join(resources_in);
            fs::create_dir_all(folder.join("samples")).unwrap();
            fs::create_dir_all(folder.join("scripts")).unwrap();
            let found = resources(&exe).unwrap().canonicalize().unwrap();
            assert_eq!(found, folder.canonicalize().unwrap());
        }
    }

    /// The files in `fixtures/tauri` have the format that the Tauri app writes.
    #[test]
    fn data_written_by_the_tauri_app_opens() {
        let home = tempfile::tempdir().unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/tauri");
        let [config_dir, data_dir, exercises] =
            ["config", "data", "exercises"].map(|name| home.path().join(name));
        for folder in [&config_dir, &data_dir, &exercises.join("suma")] {
            fs::create_dir_all(folder).unwrap();
        }
        let config = fs::read_to_string(fixtures.join("config.json")).unwrap();
        let mut config: serde_json::Value = serde_json::from_str(&config).unwrap();
        config["exercisesFolder"] = exercises.to_str().unwrap().into();
        fs::write(config_dir.join("config.json"), config.to_string()).unwrap();
        for name in ["progress.json", "attempts.json"] {
            fs::copy(fixtures.join(name), data_dir.join(name)).unwrap();
        }
        fs::write(exercises.join("suma/exercise.yaml"), "title: Suma").unwrap();

        let runtime = Runtime::new().unwrap();
        let core = Core::open(
            Paths {
                home: home.path().into(),
                documents: None,
                samples: home.path().join("none"),
                scripts: home.path().join("none"),
                config_dir,
                data_dir,
            },
            Arc::new(MemoryStore::default()),
        );
        let config = core.config();
        assert_eq!(config.name.as_deref(), Some("Ana"));
        assert_eq!(config.language, Language::Typescript);
        assert_eq!(config.appearance.theme, Theme::Light);
        assert_eq!(config.ai.model, "llama3.1:8b");
        let progress = serde_json::to_value(runtime.block_on(core.progress()).unwrap()).unwrap();
        let text = progress.to_string();
        assert!(text.contains("\"suma\"") && text.contains("100"), "{text}");
        let attempts = runtime.block_on(core.attempts("suma".into())).unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].code, "class Solution {}");
    }
}
