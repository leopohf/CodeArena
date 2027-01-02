//! Opens the real interface in a headless window, on a real `Core` with
//! temporary folders (`Backend::core(cx)`).

use std::path::Path;
use std::sync::Arc;

use codearena_core::ai::secrets::MemoryStore;
use codearena_core::Paths;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{px, size, AnyWindowHandle, App, AppContext as _, TestAppContext, Window};

use crate::root::Root;

pub struct TestApp {
    window: AnyWindowHandle,
    folders: tempfile::TempDir,
}

pub fn open_app(cx: &mut TestAppContext) -> TestApp {
    // `Core` works on Tokio threads the test scheduler does not know about.
    cx.executor().allow_parking();
    let folders = tempfile::tempdir().unwrap();
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
    let paths = Paths {
        home: folders.path().to_path_buf(),
        documents: None,
        config_dir: folders.path().join("config"),
        data_dir: folders.path().join("data"),
        samples: bundled.join("samples"),
        scripts: bundled.join("scripts"),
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
    /// One of the app's temporary folders: `config` or `data`.
    pub fn folder(&self, name: &str) -> std::path::PathBuf {
        self.folders.path().join(name)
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
