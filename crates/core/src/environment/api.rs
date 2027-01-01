//! Whether the tools are ready, and the command that installs them.

use super::detect::{detect, EnvironmentStatus};
use super::scripts::{display_command, script_command, Script, Target};
use crate::blocking::run_blocking;
use crate::error::AppResult;
use crate::execution::tools::{forget_all, ToolOverrides};
use crate::Core;

impl Core {
    /// Looks the tools up again (a tool installed meanwhile is found) and
    /// reports their status.
    pub async fn environment_status(&self) -> AppResult<EnvironmentStatus> {
        let overrides = ToolOverrides::from(&self.config());
        run_blocking(move || {
            forget_all();
            Ok(detect(&overrides))
        })
        .await
    }

    /// The exact command line the install confirmation shows; the same one
    /// [`Core::spawn_script`] runs.
    pub fn install_command(&self, tool: Target) -> String {
        display_command(&script_command(&self.paths.scripts, Script::Install, tool))
    }
}
