//! State shared between commands.

use std::sync::Mutex;

use crate::config::Config;

pub struct AppState {
    pub config: Mutex<Config>,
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
}
