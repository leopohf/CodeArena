//! Estado compartido entre comandos.

use std::sync::Mutex;

use crate::config::Config;

pub struct EstadoApp {
    pub config: Mutex<Config>,
}

impl EstadoApp {
    /// Copia de la configuración actual. Un mutex envenenado (pánico en otro
    /// hilo) no impide leerla: el dato sigue siendo válido.
    pub fn config(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(|envenenado| envenenado.into_inner())
            .clone()
    }
}
