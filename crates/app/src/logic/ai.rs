//! Checks and defaults of the AI settings form.

use codearena_core::ai::settings::{AiConfig, Provider};

pub const OPENAI_URL: &str = "https://api.openai.com/v1";

/// True only for a plain successful test (not the "model not listed" warning).
pub fn is_plain_success(text: &str) -> bool {
    text.starts_with("Conexión correcta")
}

/// Settings to show when the user switches provider: its defaults.
pub fn settings_for(provider: Provider) -> AiConfig {
    match provider {
        Provider::Anthropic => AiConfig::default(),
        Provider::Openai => AiConfig {
            provider,
            model: String::new(),
            base_url: OPENAI_URL.into(),
            temperature: None,
        },
    }
}

/// The OpenAI-compatible provider has no default model, so it is required.
pub fn model_error(model: &str) -> Option<&'static str> {
    model.trim().is_empty().then_some("Indica el modelo.")
}

/// Parses the temperature field: empty means the provider default.
pub fn parse_temperature(text: &str) -> Result<Option<f32>, &'static str> {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<f32>() {
        Ok(number) if number.is_finite() => Ok(Some(number)),
        _ => Err("La temperatura debe ser un número."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_each_provider_defaults() {
        assert_eq!(
            settings_for(Provider::Anthropic),
            AiConfig {
                provider: Provider::Anthropic,
                model: "claude-opus-5-5".into(),
                base_url: "https://api.anthropic.com".into(),
                temperature: None,
            }
        );
        let openai = settings_for(Provider::Openai);
        assert_eq!(openai.model, "");
        assert_eq!(openai.base_url, "https://api.openai.com/v1");
    }

    #[test]
    fn requires_a_model() {
        assert_eq!(model_error("  "), Some("Indica el modelo."));
        assert_eq!(model_error("llama3"), None);
    }

    #[test]
    fn parses_temperature() {
        assert_eq!(parse_temperature(""), Ok(None));
        assert_eq!(parse_temperature("0,7"), Ok(Some(0.7)));
        assert!(parse_temperature("abc").is_err());
        assert!(parse_temperature("inf").is_err());
    }

    #[test]
    fn only_accepts_the_plain_success_message() {
        assert!(is_plain_success("Conexión correcta. Modelo x disponible."));
        assert!(!is_plain_success(
            "Conectado, pero el servidor no lista el modelo «x»."
        ));
    }
}
