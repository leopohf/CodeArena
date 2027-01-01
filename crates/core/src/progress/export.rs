//! The exported progress document (JSON or YAML, English keys).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::store::{Progress, Submission};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Json,
    Yaml,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Yaml => "yaml",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub submissions: usize,
    pub exercises_attempted: usize,
    pub exercises_solved: usize,
    /// Mean of each attempted exercise's best score, rounded.
    pub average_best_score: u32,
}

#[derive(Debug, Serialize)]
pub struct ExportDocument {
    pub version: u32,
    pub exported_at: String,
    pub summary: Summary,
    pub submissions: Vec<Submission>,
}

pub fn export_document(progress: &Progress, exported_at: &str) -> ExportDocument {
    let mut best: HashMap<&str, u32> = HashMap::new();
    for s in &progress.submissions {
        let entry = best.entry(s.exercise.as_str()).or_insert(0);
        *entry = (*entry).max(s.score);
    }
    let attempted = best.len();
    let average = if attempted == 0 {
        0
    } else {
        (best.values().map(|&b| f64::from(b)).sum::<f64>() / attempted as f64).round() as u32
    };
    ExportDocument {
        version: progress.version,
        exported_at: exported_at.to_string(),
        summary: Summary {
            submissions: progress.submissions.len(),
            exercises_attempted: attempted,
            exercises_solved: best.values().filter(|&&b| b == 100).count(),
            average_best_score: average,
        },
        submissions: progress.submissions.clone(),
    }
}

pub fn render(doc: &ExportDocument, format: ExportFormat) -> AppResult<String> {
    let failed = |e: String| AppError::Config(format!("no se pudo exportar el progreso: {e}"));
    match format {
        ExportFormat::Json => serde_json::to_string_pretty(doc).map_err(|e| failed(e.to_string())),
        ExportFormat::Yaml => serde_saphyr::to_string(doc).map_err(|e| failed(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::templates::Language;
    use crate::progress::store::Submission;

    fn sub(exercise: &str, score: u32) -> Submission {
        Submission {
            exercise: exercise.into(),
            title: exercise.to_uppercase(),
            date: "2026-11-19T17:55:03Z".into(),
            language: Language::Typescript,
            passed: 1,
            total: 2,
            score,
            duration_ms: 7,
        }
    }

    fn progress(subs: Vec<Submission>) -> Progress {
        Progress {
            version: 1,
            submissions: subs,
        }
    }

    #[test]
    fn summary_counts_attempted_and_solved_once_per_exercise() {
        let doc = export_document(
            &progress(vec![
                sub("a", 50),
                sub("a", 100),
                sub("b", 0),
                sub("a", 100),
            ]),
            "t",
        );
        assert_eq!(doc.summary.submissions, 4);
        assert_eq!(doc.summary.exercises_attempted, 2);
        assert_eq!(doc.summary.exercises_solved, 1);
    }

    #[test]
    fn average_uses_best_score_per_exercise() {
        let doc = export_document(
            &progress(vec![sub("a", 50), sub("a", 100), sub("b", 25)]),
            "t",
        );
        assert_eq!(doc.summary.average_best_score, 63); // (100 + 25) / 2 = 62.5
        assert_eq!(
            export_document(&progress(vec![]), "t")
                .summary
                .average_best_score,
            0
        );
    }

    #[test]
    fn render_json_and_yaml_have_english_keys() {
        let doc = export_document(&progress(vec![sub("a", 50)]), "2026-11-19T17:55:03Z");
        let json = render(&doc, ExportFormat::Json).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["exported_at"], "2026-11-19T17:55:03Z");
        assert_eq!(v["submissions"][0]["duration_ms"], 7);
        assert_eq!(v["summary"]["exercises_attempted"], 1);
        let yaml = render(&doc, ExportFormat::Yaml).unwrap();
        assert!(
            yaml.contains("exported_at:") && yaml.contains("duration_ms: 7"),
            "{yaml}"
        );
        assert!(yaml.contains("language: typescript"), "{yaml}");
    }
}
