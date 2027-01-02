//! Commands of the whole app and their keys: ⌘ on macOS, Ctrl elsewhere.

use gpui_kit::{App, KeyBinding, Menu, MenuItem, NoAction, OsAction};

use crate::components::terminal::KEY_CONTEXT;

gpui_kit::actions!(codearena, [OpenSettings, Quit]);

const MAC: bool = cfg!(target_os = "macos");
pub const SETTINGS: &str = if MAC { "cmd-," } else { "ctrl-," };
const QUIT: &str = if MAC { "cmd-q" } else { "ctrl-q" };

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(SETTINGS, OpenSettings, None),
        KeyBinding::new(QUIT, Quit, None),
    ]);
    // In the terminal these keys belong to the program, not to the window.
    for key in ["tab", "shift-tab", "escape", "enter"] {
        cx.bind_keys([KeyBinding::new(key, NoAction, Some(KEY_CONTEXT))]);
    }
    cx.on_action(|_: &Quit, cx| cx.quit());
    use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    cx.set_menus([
        Menu::new("CodeArena").items([
            MenuItem::action("Ajustes…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Salir de CodeArena", Quit),
        ]),
        Menu::new("Edición").items([
            MenuItem::os_action("Deshacer", Undo, OsAction::Undo),
            MenuItem::os_action("Rehacer", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cortar", Cut, OsAction::Cut),
            MenuItem::os_action("Copiar", Copy, OsAction::Copy),
            MenuItem::os_action("Pegar", Paste, OsAction::Paste),
            MenuItem::os_action("Seleccionar todo", SelectAll, OsAction::SelectAll),
        ]),
    ]);
}

/// The settings shortcut as tooltips show it.
pub const SETTINGS_LABEL: &str = if MAC { "⌘," } else { "Ctrl+," };
