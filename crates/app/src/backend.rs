//! The only door to `codearena-core` from the interface.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use codearena_core::ai::secrets::SecretStore;
use codearena_core::error::{AppError, AppResult};
use codearena_core::{Core, Paths};
use gpui_kit::{App, AppContext, Global, Task};
use tokio::runtime::Runtime;

/// Apart from the Tauri app's folders, so two running apps cannot overwrite
/// each other's settings and history.
const IDENTIFIER: &str = "app.codearena.desktop.preview";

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
    // shortcut: read from the source tree, until the app is packaged (Task 16).
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
    Some(Paths {
        home: dirs::home_dir()?,
        documents: dirs::document_dir(),
        config_dir: dirs::config_dir()?.join(IDENTIFIER),
        data_dir: dirs::data_dir()?.join(IDENTIFIER),
        samples: bundled.join("samples"),
        scripts: bundled.join("scripts"),
    })
}
