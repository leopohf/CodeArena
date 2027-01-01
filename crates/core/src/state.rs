//! State shared between operations.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::config::Config;

pub struct AppState {
    pub config: Mutex<Config>,
    /// Where `config.json` lives, to save changes made from the UI.
    pub config_dir: PathBuf,
}

impl AppState {
    /// Copy of the current configuration. A poisoned mutex (panic in another
    /// thread) does not prevent reading it: the data is still valid.
    pub fn config(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Applies `change` to the configuration and returns the updated copy.
    pub fn update_config(&self, change: impl FnOnce(&mut Config)) -> Config {
        let mut config = self
            .config
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        change(&mut config);
        config.clone()
    }
}
