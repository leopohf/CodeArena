//! Changing the settings. Paths are validated before they are saved.

use std::path::PathBuf;

use serde::Deserialize;

use super::appearance::{validate_font_size, MonoFont, Theme};
use super::{save, validate_name, Config};
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::execution::tools::{forget_all, validate_java_home, validate_node};
use crate::exercises::templates::Language;
use crate::pty::shell::validate_shell;
use crate::Core;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolKind {
    Java,
    Node,
}

impl Core {
    pub fn config(&self) -> Config {
        self.state.config()
    }

    /// Applies `change`, saves the result and returns it. A change that
    /// cannot be saved is not kept.
    pub(crate) async fn update(&self, change: impl FnOnce(&mut Config)) -> AppResult<Config> {
        let _saving = self.state.saving.lock().await;
        let mut config = self.config();
        change(&mut config);
        let dir = self.state.config_dir.clone();
        let saved = config.clone();
        run_blocking(move || save(&dir, &saved)).await?;
        self.state.set_config(config.clone());
        Ok(config)
    }

    pub async fn set_language(&self, language: Language) -> AppResult<()> {
        self.update(|c| c.language = language).await.map(|_| ())
    }

    pub async fn set_name(&self, name: String) -> AppResult<Config> {
        let name = validate_name(&name)?;
        self.update(|c| c.name = name).await
    }

    pub async fn set_exercises_folder(&self, folder: PathBuf) -> AppResult<Config> {
        self.update(|c| c.exercises_folder = folder).await
    }

    /// `dir` is the JDK root.
    pub async fn set_java_home(&self, dir: PathBuf) -> AppResult<Config> {
        let dir = run_blocking(move || validate_java_home(&dir).map(|_| dir)).await?;
        let config = self.update(|c| c.java_home = Some(dir)).await?;
        forget_all();
        Ok(config)
    }

    /// `file` is the `node` executable.
    pub async fn set_node(&self, file: PathBuf) -> AppResult<Config> {
        let file = run_blocking(move || validate_node(&file).map(|_| file)).await?;
        let config = self.update(|c| c.node_path = Some(file)).await?;
        forget_all();
        Ok(config)
    }

    pub async fn clear_tool_path(&self, tool: ToolKind) -> AppResult<Config> {
        let config = self
            .update(|c| match tool {
                ToolKind::Java => c.java_home = None,
                ToolKind::Node => c.node_path = None,
            })
            .await?;
        forget_all();
        Ok(config)
    }

    pub async fn set_appearance(
        &self,
        theme: Theme,
        mono_font: MonoFont,
        font_size: u8,
    ) -> AppResult<Config> {
        let font_size = validate_font_size(font_size)?;
        self.update(|c| {
            c.appearance.theme = theme;
            c.appearance.mono_font = mono_font;
            c.appearance.font_size = font_size;
        })
        .await
    }

    pub async fn set_shell(&self, file: PathBuf) -> AppResult<Config> {
        let file = run_blocking(move || validate_shell(&file).map(|_| file)).await?;
        self.update(|c| c.appearance.shell = Some(file)).await
    }

    pub async fn clear_shell(&self) -> AppResult<Config> {
        self.update(|c| c.appearance.shell = None).await
    }
}
