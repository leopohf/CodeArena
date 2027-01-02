//! Common app error, serializable for the interface.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// An I/O error with what the student was doing, in Spanish.
    #[error("No se pudo {action}: {}", spanish_io(source))]
    IoContext {
        action: String,
        source: std::io::Error,
    },
    #[error("{0}")]
    Config(String),
    /// The student stopped it (for example, by leaving the exercise).
    #[error("Ejecución cancelada")]
    Cancelled,
    /// A problem with an exercise or with data sent by the interface.
    #[error("{0}")]
    Validation(String),
}

pub type AppResult<T> = Result<T, AppError>;

/// The usual causes in Spanish; others keep the system's own text.
fn spanish_io(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::StorageFull => "el disco está lleno.".to_string(),
        ErrorKind::PermissionDenied => "no hay permiso para escribir ahí.".to_string(),
        ErrorKind::ReadOnlyFilesystem => "el disco es de solo lectura.".to_string(),
        ErrorKind::NotFound => "la carpeta no existe.".to_string(),
        ErrorKind::AlreadyExists => "ya existe un archivo con ese nombre.".to_string(),
        ErrorKind::NotADirectory => "la ruta no es una carpeta.".to_string(),
        _ => e.to_string(),
    }
}

pub trait Context<T> {
    /// Names what failed, e.g. `"guardar tu solución"`, for an I/O error.
    fn context(self, action: &str) -> AppResult<T>;
}

impl<T> Context<T> for std::io::Result<T> {
    fn context(self, action: &str) -> AppResult<T> {
        self.map_err(|source| AppError::IoContext {
            action: action.to_string(),
            source,
        })
    }
}

impl<T> Context<T> for AppResult<T> {
    fn context(self, action: &str) -> AppResult<T> {
        self.map_err(|e| match e {
            AppError::Io(source) => AppError::IoContext {
                action: action.to_string(),
                source,
            },
            other => other,
        })
    }
}

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) | AppError::IoContext { .. } => "io",
            AppError::Config(_) => "config",
            AppError::Validation(_) => "validation",
            AppError::Cancelled => "cancelled",
        }
    }
}

/// Reaches the interface as `{ "kind": "...", "message": "..." }`.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("kind", self.kind())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn app_error_serializes_with_kind_and_message() {
        assert_eq!(
            serde_json::to_value(AppError::Config("x".into())).unwrap(),
            json!({"kind": "config", "message": "x"})
        );
        let io = AppError::from(std::io::Error::new(std::io::ErrorKind::NotFound, "no está"));
        assert_eq!(
            serde_json::to_value(io).unwrap(),
            json!({"kind": "io", "message": "no está"})
        );
    }

    #[test]
    fn io_errors_get_spanish_context() {
        use std::io::{Error, ErrorKind};
        let full: AppResult<()> =
            Err(Error::new(ErrorKind::StorageFull, "No space left on device").into());
        let err = full.context("guardar tu progreso").unwrap_err();
        assert_eq!(
            err.to_string(),
            "No se pudo guardar tu progreso: el disco está lleno."
        );
        assert_eq!(serde_json::to_value(&err).unwrap()["kind"], "io");
        let denied: AppResult<()> = Err(Error::from(ErrorKind::PermissionDenied).into());
        assert_eq!(
            denied
                .context("guardar tu solución")
                .unwrap_err()
                .to_string(),
            "No se pudo guardar tu solución: no hay permiso para escribir ahí."
        );
        // Other kinds keep the system's text; non-I/O errors pass through.
        let other: AppResult<()> = Err(Error::other("raro").into());
        assert_eq!(
            other.context("x").unwrap_err().to_string(),
            "No se pudo x: raro"
        );
        let v: AppResult<()> = Err(AppError::Validation("tal".into()));
        assert_eq!(v.context("x").unwrap_err().to_string(), "tal");
    }
}
