//! Error común de la app, serializable para el frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Validacion(String),
}

pub type Resultado<T> = Result<T, AppError>;

impl AppError {
    fn tipo(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::Config(_) => "config",
            AppError::Validacion(_) => "validacion",
        }
    }
}

/// Llega al frontend como `{ "tipo": "...", "mensaje": "..." }`.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("tipo", self.tipo())?;
        s.serialize_field("mensaje", &self.to_string())?;
        s.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn app_error_se_serializa_con_tipo_y_mensaje() {
        assert_eq!(
            serde_json::to_value(AppError::Config("x".into())).unwrap(),
            json!({"tipo": "config", "mensaje": "x"})
        );
        let io = AppError::from(std::io::Error::new(std::io::ErrorKind::NotFound, "no está"));
        assert_eq!(
            serde_json::to_value(io).unwrap(),
            json!({"tipo": "io", "mensaje": "no está"})
        );
    }
}
