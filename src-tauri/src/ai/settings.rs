//! AI provider settings stored in `config.json` (never the key).

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Anthropic,
    Openai,
}

impl Provider {
    /// Keychain account and serde value.
    pub fn id(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::Openai => "openai",
        }
    }
}

pub const ANTHROPIC_URL: &str = "https://api.anthropic.com";
pub const ANTHROPIC_MODEL: &str = "claude-opus-5-5";
#[allow(dead_code)] // used by the settings UI defaults in a later task
pub const OPENAI_URL: &str = "https://api.openai.com/v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub provider: Provider,
    pub model: String,
    #[serde(rename = "baseUrl")]
    pub base_url: String,
    pub temperature: Option<f32>,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            provider: Provider::Anthropic,
            model: ANTHROPIC_MODEL.into(),
            base_url: ANTHROPIC_URL.into(),
            temperature: None,
        }
    }
}

fn invalid(msg: &str) -> AppError {
    AppError::Validation(msg.into())
}

fn is_local_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

fn validate_base_url(url: &str) -> AppResult<String> {
    let url = url.trim().trim_end_matches('/');
    let bad = || {
        invalid(
            "La dirección del servidor debe empezar por https:// (http:// solo para localhost).",
        )
    };
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad());
    }
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(bad());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(bad());
    }
    // Host without the optional port (IPv6 literals keep their brackets).
    let host = match authority.rfind(':') {
        Some(i) if !authority.ends_with(']') => &authority[..i],
        _ => authority,
    };
    if host.is_empty() || (!secure && !is_local_host(&host.to_ascii_lowercase())) {
        return Err(bad());
    }
    Ok(url.to_string())
}

pub fn validate_ai(c: &AiConfig) -> AppResult<AiConfig> {
    let base_url = validate_base_url(&c.base_url)?;
    let model = c.model.trim();
    let n = model.chars().count();
    if n == 0
        || n > 100
        || !model
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '/' | '-'))
    {
        return Err(invalid(
            "El modelo debe tener entre 1 y 100 caracteres (letras, números y . _ : / -).",
        ));
    }
    if let Some(t) = c.temperature {
        if !(0.0..=2.0).contains(&t) {
            return Err(invalid("La temperatura debe estar entre 0 y 2."));
        }
    }
    Ok(AiConfig {
        provider: c.provider,
        model: model.to_string(),
        base_url,
        temperature: c.temperature,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{load_or_create, save, Config, CONFIG_FILE};
    use std::fs;
    use std::path::PathBuf;

    fn cfg(url: &str) -> AiConfig {
        AiConfig {
            base_url: url.into(),
            ..AiConfig::default()
        }
    }

    #[test]
    fn http_base_url_only_for_localhost() {
        assert_eq!(
            validate_ai(&cfg("https://api.openai.com/v1/"))
                .unwrap()
                .base_url,
            "https://api.openai.com/v1"
        );
        for ok in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234/v1",
            "http://[::1]:8080",
            "http://localhost",
        ] {
            assert!(validate_ai(&cfg(ok)).is_ok(), "{ok}");
        }
        for bad in [
            "http://example.com/v1",
            "http://localhost.evil.com",
            "http://127.0.0.1.evil.com",
            "ftp://localhost",
            "api.openai.com",
            "https://",
            "https://user@host.com",
            "",
        ] {
            assert!(validate_ai(&cfg(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn model_and_temperature_are_checked() {
        let mut c = AiConfig::default();
        assert!(validate_ai(&c).is_ok());
        c.model = "llama3.1:8b".into();
        assert!(validate_ai(&c).is_ok());
        c.model = "".into();
        assert!(validate_ai(&c).is_err());
        c.model = "a b".into();
        assert!(validate_ai(&c).is_err());
        c.model = "m".repeat(101);
        assert!(validate_ai(&c).is_err());
        c.model = "m".into();
        c.temperature = Some(2.5);
        assert!(validate_ai(&c).is_err());
        c.temperature = Some(2.0);
        assert!(validate_ai(&c).is_ok());
    }

    #[test]
    fn provider_serializes_lowercase() {
        assert_eq!(serde_json::to_value(Provider::Openai).unwrap(), "openai");
        assert_eq!(
            serde_json::to_value(AiConfig::default()).unwrap(),
            serde_json::json!({"provider":"anthropic","model":"claude-opus-5-5","baseUrl":"https://api.anthropic.com","temperature":null})
        );
    }

    #[test]
    fn old_config_gets_default_ai() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_FILE), r#"{"exercisesFolder":"/e"}"#).unwrap();
        let c = load_or_create(dir.path(), PathBuf::from("/other")).unwrap();
        assert_eq!(c.ai, AiConfig::default());
    }

    #[test]
    fn config_json_never_has_a_key_field() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config {
            exercises_folder: PathBuf::from("/e"),
            ..Config::default()
        };
        save(dir.path(), &c).unwrap();
        let text = fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let ai = v["ai"].as_object().unwrap();
        assert!(ai.keys().all(|k| !k.to_lowercase().contains("key")));
        assert!(!text.to_lowercase().contains("apikey"));
    }
}
