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

/// Why the draft cannot be created yet, or `None` when it can.
pub fn cannot_save(
    title: &str,
    topic: &str,
    statement: &str,
    cases: &[TestCase],
) -> Option<&'static str> {
    if title.trim().is_empty() {
        Some("Escribe un título.")
    } else if topic.trim().is_empty() {
        Some("Indica el tema.")
    } else if statement.trim().is_empty() {
        Some("Escribe el enunciado.")
    } else if cases.is_empty() {
        Some("Hace falta al menos un caso.")
    } else if !cases.iter().any(|case| case.visible) {
        Some("Al menos un caso debe ser visible.")
    } else {
        None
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

    fn case(visible: bool) -> TestCase {
        TestCase {
            input: vec![json!("()")],
            expected: json!(true),
            visible,
        }
    }

    #[test]
    fn saving_requires_a_visible_case() {
        let reason = |cases: &[TestCase]| cannot_save("Título", "Pilas", "Enunciado", cases);
        assert_eq!(reason(&[case(true)]), None);
        assert!(reason(&[]).unwrap().contains("caso"));
        assert!(reason(&[case(false)]).unwrap().contains("visible"));
    }

    #[test]
    fn saving_requires_title_topic_and_statement() {
        let cases = [case(true)];
        let reason = |title, topic, text| cannot_save(title, topic, text, &cases).unwrap();
        assert!(reason("  ", "a", "a").contains("título"));
        assert!(reason("a", "a", "").contains("enunciado"));
        assert!(reason("a", " ", "a").contains("tema"));
    }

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
