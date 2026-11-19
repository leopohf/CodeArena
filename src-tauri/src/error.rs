//! Common app error, serializable for the frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Config(String),
    /// A problem with an exercise or with data sent by the frontend.
    #[error("{0}")]
    Validation(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::Config(_) => "config",
            AppError::Validation(_) => "validation",
        }
    }
}

/// Reaches the frontend as `{ "kind": "...", "message": "..." }`.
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
}
