//! CodeArena's native interface. A preview until it replaces the Tauri app.

// Prevents an additional console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod backend;
mod components;
mod root;
mod shortcuts;
#[cfg(test)]
mod testing;
mod theme;

use std::sync::Arc;

use codearena_core::ai::secrets::{KeyringStore, SecretStore};
use codearena_core::{Core, Paths};
use gpui_kit::*;

use crate::backend::{system_paths, Backend};
use crate::root::Root;

/// Everything the window needs before it opens.
fn setup(paths: Paths, secrets: Arc<dyn SecretStore>, cx: &mut App) -> Arc<Core> {
    gpui_kit::init(cx);
    gpui_kit::component::set_locale("es");
    if let Err(e) = assets::load_fonts(cx) {
        eprintln!("Could not load the fonts: {e}");
    }
    let core = Backend::install(paths, secrets, cx);
    theme::apply(&core.config().appearance, cx);
    shortcuts::init(cx);
    // ⌘Q, closing the window and the system quitting all end here.
    cx.on_app_quit(|cx| {
        Backend::core(cx).shutdown();
        async {}
    })
    .detach();
    core
}

fn main() {
    let Some(paths) = system_paths() else {
        eprintln!("There is no home folder");
        std::process::exit(1);
    };
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            setup(paths, Arc::new(KeyringStore), cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(800.)), cx)),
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
