//! Texts about the JDK and Node.js status.

use codearena_core::environment::detect::{EnvironmentStatus, ToolState, ToolStatus};

fn problem(tool: &ToolStatus, missing: &str, name: &str, language: &str) -> Option<String> {
    let what = match tool.state {
        ToolState::Ok => return None,
        ToolState::Missing => missing.to_string(),
        ToolState::Outdated => format!(
            "{name} {} es antiguo (se necesita {} o superior)",
            tool.version.as_deref().unwrap_or_default(),
            tool.required
        ),
    };
    Some(format!(
        "{what}: no podrás ejecutar soluciones en {language}."
    ))
}

/// One sentence per tool that is not ready; `None` when both are.
pub fn banner_message(status: &EnvironmentStatus) -> Option<String> {
    let problems: Vec<String> = [
        problem(&status.java, "Falta un JDK", "Java", "Java"),
        problem(&status.node, "Falta Node.js", "Node.js", "TypeScript"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!problems.is_empty()).then(|| problems.join(" "))
}

pub fn state_label(state: ToolState) -> &'static str {
    match state {
        ToolState::Ok => "Listo",
        ToolState::Outdated => "Versión antigua",
        ToolState::Missing => "No encontrado",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(required: &str, version: &str) -> ToolStatus {
        ToolStatus {
            state: ToolState::Ok,
            path: Some("/bin/x".into()),
            version: Some(version.into()),
            required: required.into(),
            message: "Listo".into(),
        }
    }

    fn missing(required: &str) -> ToolStatus {
        ToolStatus {
            state: ToolState::Missing,
            path: None,
            version: None,
            required: required.into(),
            message: "No se encontró".into(),
        }
    }

    #[test]
    fn banner_is_null_when_ready() {
        let status = EnvironmentStatus {
            java: ok("17", "21"),
            node: ok("22.18", "24.1.0"),
        };
        assert_eq!(banner_message(&status), None);
    }

    #[test]
    fn banner_names_both_languages_when_both_missing() {
        let text = banner_message(&EnvironmentStatus {
            java: missing("17"),
            node: missing("22.18"),
        })
        .unwrap();
        for word in ["Java", "TypeScript", "JDK", "Node.js"] {
            assert!(text.contains(word), "{text}");
        }
    }

    #[test]
    fn banner_mentions_old_node_version() {
        let text = banner_message(&EnvironmentStatus {
            java: ok("17", "21"),
            node: ToolStatus {
                state: ToolState::Outdated,
                ..ok("22.18", "20.11.0")
            },
        })
        .unwrap();
        for word in ["20.11.0", "22.18", "TypeScript"] {
            assert!(text.contains(word), "{text}");
        }
        assert!(!text.contains("Java"), "{text}");
    }
}
