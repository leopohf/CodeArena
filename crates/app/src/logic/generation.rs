//! Generating exercises and cases with AI.

use codearena_core::ai::api::KeyStatus;
use codearena_core::ai::generate::Stage;
use codearena_core::ai::settings::{AiConfig, Provider};
use codearena_core::exercises::model::TestCase;
use serde_json::Value;

pub fn stage_label(stage: Stage) -> &'static str {
    match stage {
        Stage::Requesting => "Pidiendo el ejercicio a la IA…",
        Stage::Validating => "Validando…",
        Stage::RunningReference => "Ejecutando la solución de referencia…",
    }
}

/// Anthropic needs a key. The OpenAI-compatible provider may run without one
/// (a local server), so it counts as configured once it has a model.
pub fn ai_configured(ai: &AiConfig, keys: &KeyStatus) -> bool {
    match ai.provider {
        Provider::Anthropic => keys.anthropic,
        Provider::Openai => !ai.model.trim().is_empty(),
    }
}

/// The arguments of a case, as the cases table shows them.
pub fn show_input(case: &TestCase) -> String {
    let values: Vec<_> = case.input.iter().map(Value::to_string).collect();
    values.join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn labels_every_stage() {
        assert!(stage_label(Stage::Requesting).contains("IA"));
        assert_eq!(stage_label(Stage::Validating), "Validando…");
        assert!(stage_label(Stage::RunningReference).contains("referencia"));
    }

    #[test]
    fn only_anthropic_needs_a_key() {
        let keys = |anthropic| KeyStatus {
            anthropic,
            openai: false,
        };
        let mut ai = AiConfig::default();
        assert!(!ai_configured(&ai, &keys(false)));
        assert!(ai_configured(&ai, &keys(true)));
        ai.provider = Provider::Openai;
        assert!(ai_configured(&ai, &keys(false)));
        ai.model = " ".into();
        assert!(!ai_configured(&ai, &keys(true)));
    }

    #[test]
    fn shows_the_arguments_as_compact_json() {
        let case = TestCase {
            input: vec![json!([5, 5]), json!("a")],
            expected: json!(null),
            visible: true,
        };
        assert_eq!(show_input(&case), "[5,5], \"a\"");
    }
}
