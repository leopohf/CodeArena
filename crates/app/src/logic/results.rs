//! Texts about a run.

use codearena_core::execution::report::{CaseStatus, RunReport};
use codearena_core::exercises::templates::Language;

pub fn status_label(status: CaseStatus) -> &'static str {
    match status {
        CaseStatus::Passed => "Superado",
        CaseStatus::Failed => "Fallido",
        CaseStatus::Error => "Error",
        CaseStatus::Timeout => "Tiempo excedido",
        CaseStatus::NotRun => "No ejecutado",
    }
}

/// "< 1 ms", "34 ms" or "1,2 s" (Spanish decimal comma).
pub fn format_ms(ms: u64) -> String {
    match ms {
        0 => "< 1 ms".into(),
        1..=999 => format!("{ms} ms"),
        _ => format!("{:.1} s", ms as f64 / 1000.).replace('.', ","),
    }
}

/// "7 de 8 casos superados · 34 ms" (singular when there is one case).
pub fn summary(r: &RunReport) -> String {
    let cases = if r.total == 1 {
        "caso superado"
    } else {
        "casos superados"
    };
    let (passed, total) = (r.passed, r.total);
    format!("{passed} de {total} {cases} · {}", format_ms(r.duration_ms))
}

/// Title when nothing ran. Java failed to compile; TypeScript is not compiled
/// (Node strips the types), so the module failed to load: a syntax error or
/// something thrown at the top level.
pub fn error_title(language: Language) -> &'static str {
    match language {
        Language::Java => "No compila",
        Language::Typescript => "No se pudo cargar tu solución",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codearena_core::execution::report::{Outcome, RunMode};

    fn report(passed: usize, total: usize, duration_ms: u64) -> RunReport {
        RunReport {
            mode: RunMode::Run,
            language: Language::Java,
            outcome: Outcome::Completed,
            compile_output: None,
            cases: Vec::new(),
            passed,
            total,
            score: None,
            duration_ms,
            output: String::new(),
            output_truncated: false,
            revealed: false,
            progress_error: None,
        }
    }

    #[test]
    fn summary_pluralises_and_formats_time() {
        for (report, text) in [
            (report(7, 8, 34), "7 de 8 casos superados · 34 ms"),
            (report(1, 1, 1200), "1 de 1 caso superado · 1,2 s"),
            (report(0, 1, 0), "0 de 1 caso superado · < 1 ms"),
            (report(0, 3, 5), "0 de 3 casos superados · 5 ms"),
        ] {
            assert_eq!(summary(&report), text);
        }
    }

    #[test]
    fn format_ms_ranges() {
        for (ms, text) in [
            (0, "< 1 ms"),
            (1, "1 ms"),
            (999, "999 ms"),
            (1000, "1,0 s"),
            (1234, "1,2 s"),
            (12_500, "12,5 s"),
        ] {
            assert_eq!(format_ms(ms), text);
        }
    }

    #[test]
    fn java_does_not_compile_typescript_does_not_load() {
        assert_eq!(error_title(Language::Java), "No compila");
        let typescript = error_title(Language::Typescript);
        assert_eq!(typescript, "No se pudo cargar tu solución");
    }
}
