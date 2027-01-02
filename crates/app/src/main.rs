//! CodeArena's native interface. A preview until it replaces the Tauri app.

// Prevents an additional console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod backend;
mod components;
mod logic;
mod root;
mod screens;
mod shortcuts;
#[cfg(test)]
mod testing;
mod theme;

use std::sync::Arc;

use codearena_core::ai::secrets::SecretStore;
use codearena_core::Paths;
use gpui_kit::*;

use crate::backend::{system_paths, Backend};
use crate::root::Root;

/// Everything the window needs before it opens.
fn setup(paths: Paths, secrets: Arc<dyn SecretStore>, cx: &mut App) {
    gpui_kit::init(cx);
    gpui_kit::component::set_locale("es");
    if let Err(e) = assets::load_fonts(cx) {
        eprintln!("Could not load the fonts: {e}");
    }
    Backend::install(paths, secrets, cx);
    theme::apply(&Backend::core(cx).config().appearance, cx);
    shortcuts::init(cx);
    // ⌘Q, closing the window and the system quitting all end here.
    cx.on_app_quit(|cx| {
        Backend::core(cx).shutdown();
        async {}
    })
    .detach();
}

#[cfg(not(feature = "driver"))]
fn secrets() -> Arc<dyn SecretStore> {
    Arc::new(codearena_core::ai::secrets::KeyringStore)
}

/// Driven by a script, the app must not reach the user's keychain.
#[cfg(feature = "driver")]
fn secrets() -> Arc<dyn SecretStore> {
    Arc::new(codearena_core::ai::secrets::MemoryStore::default())
}

fn main() {
    let Some(paths) = system_paths() else {
        eprintln!("There is no home folder");
        std::process::exit(1);
    };
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            setup(paths, secrets(), cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(800.)), cx)),
                // Groups the windows under the app's entry on Linux.
                app_id: Some(backend::IDENTIFIER.into()),
                window_min_size: Some(size(px(900.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("CodeArena".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Root::new(window, cx)))
                .detach_and_log_err(cx);
            cx.activate(true);
        });
}
