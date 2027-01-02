//! Opens the real interface in a headless window, on a real `Core` with
//! temporary folders (`Backend::core(cx)`).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use codearena_core::ai::secrets::MemoryStore;
use codearena_core::config::{save, Config};
use codearena_core::Paths;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{px, size, AnyWindowHandle, App, AppContext as _, TestAppContext, Window};

use crate::root::Root;

pub struct TestApp {
    window: AnyWindowHandle,
    folders: tempfile::TempDir,
}

/// The configured tools do not exist, so what is installed on this machine
/// never changes what a test sees (and no login shell is asked).
pub fn open_app(cx: &mut TestAppContext) -> TestApp {
    open_app_with(cx, |_| {})
}

/// `prepare` receives the home folder before the app starts: it can write
/// exercises in `Documents/CodeArena`, the history in `data`, or stand-ins for
/// the environment scripts in `scripts`: the real ones are never there, so no
/// test can install anything.
pub fn open_app_with(cx: &mut TestAppContext, prepare: impl FnOnce(&Path)) -> TestApp {
    // `Core` works on Tokio threads the test scheduler does not know about.
    cx.executor().allow_parking();
    let folders = tempfile::tempdir().unwrap();
    let config = Config {
        exercises_folder: folders.path().join("Documents/CodeArena"),
        java_home: Some(folders.path().join("jdk")),
        node_path: Some(folders.path().join("node")),
        ..Config::default()
    };
    save(&folders.path().join("config"), &config).unwrap();
    prepare(folders.path());
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
    let paths = Paths {
        home: folders.path().to_path_buf(),
        documents: None,
        config_dir: folders.path().join("config"),
        data_dir: folders.path().join("data"),
        samples: bundled.join("samples"),
        scripts: folders.path().join("scripts"),
    };
    cx.update(|cx| crate::setup(paths, Arc::new(MemoryStore::default()), cx));
    let window = cx.open_window(size(px(1280.), px(800.)), |window, cx| {
        let root = cx.new(|cx| Root::new(window, cx));
        gpui_kit::base::Root::new(root, window, cx)
    });
    let app = TestApp {
        window: window.into(),
        folders,
    };
    app.update(cx, |_, _| {});
    app
}

impl TestApp {
    pub fn home(&self) -> &Path {
        self.folders.path()
    }

    /// Repeats `ready` until it is true. `Core` answers in real time, which
    /// the test clock does not see.
    pub fn wait_for(
        &self,
        cx: &mut TestAppContext,
        mut ready: impl FnMut(&mut Window, &mut App) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.update(cx, &mut ready) {
            assert!(Instant::now() < deadline, "the interface never got there");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Draws the window, runs `steps` on it and lets what they started finish.
    pub fn update<R>(
        &self,
        cx: &mut TestAppContext,
        steps: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                steps(window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        result
    }
}
