//! Files built into the app: icons, logo and fonts.

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &[u8] = match path {
            "logo.svg" => include_bytes!("../assets/logo.svg"),
            "icons/codearena/avatar.svg" => include_bytes!("../assets/icons/avatar.svg"),
            "icons/codearena/back.svg" => include_bytes!("../assets/icons/back.svg"),
            "icons/codearena/cases.svg" => include_bytes!("../assets/icons/cases.svg"),
            "icons/codearena/circle.svg" => include_bytes!("../assets/icons/circle.svg"),
            "icons/codearena/clock.svg" => include_bytes!("../assets/icons/clock.svg"),
            "icons/codearena/download.svg" => include_bytes!("../assets/icons/download.svg"),
            "icons/codearena/half-circle.svg" => include_bytes!("../assets/icons/half-circle.svg"),
            "icons/codearena/history.svg" => include_bytes!("../assets/icons/history.svg"),
            "icons/codearena/list.svg" => include_bytes!("../assets/icons/list.svg"),
            "icons/codearena/play.svg" => include_bytes!("../assets/icons/play.svg"),
            "icons/codearena/settings.svg" => include_bytes!("../assets/icons/settings.svg"),
            "icons/codearena/submit.svg" => include_bytes!("../assets/icons/submit.svg"),
            "icons/codearena/terminal.svg" => include_bytes!("../assets/icons/terminal.svg"),
            "icons/codearena/user.svg" => include_bytes!("../assets/icons/user.svg"),
            // The icons the kit's own components draw.
            _ => return gpui_kit::assets::Assets.load(path),
        };
        Ok(Some(bytes.into()))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

pub fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system().add_fonts(vec![
        include_bytes!("../assets/fonts/Inter-Regular.ttf").into(),
        include_bytes!("../assets/fonts/Inter-Medium.ttf").into(),
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf").into(),
        include_bytes!("../assets/fonts/Inter-Bold.ttf").into(),
        include_bytes!("../assets/fonts/JetBrainsMonoNL-Regular.ttf").into(),
        include_bytes!("../assets/fonts/JetBrainsMonoNL-Bold.ttf").into(),
    ])
}
