//! Turning the AI's answer and the reference run into drafts for review.
//! Nothing here touches the exercises folder.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::cancel::CancelToken;
use super::document::{
    parse_generated_cases, parse_generated_exercise, parse_inputs, GeneratedExercise,
};
use super::prompts::{cases_prompt, exercise_prompt};
use super::provider::stream;
use super::settings::{AiConfig, Provider};
use crate::blocking::run_blocking;
use crate::error::{AppError, AppResult};
use crate::execution::reference::{evaluate, ReferenceOutcome};
use crate::execution::tools::{check_node, resolve, Tool, ToolOverrides};
use crate::exercises::model::{
    Difficulty, ExerciseFile, FunctionSpec, TestCase, DEFAULT_TIME_LIMIT_MS,
};
use crate::exercises::templates::Language;
use crate::exercises::validation::validate;

/// Most cases one request may ask for.
pub const MAX_CASES: u8 = 20;
/// Most inputs the new-exercise flow runs against the reference.
pub const MAX_INPUTS: usize = 20;

/// Cases shown to the student in a new exercise (the rest are hidden).
pub const VISIBLE_CASES: usize = 3;

/// A reference solution in one language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferenceCode {
    pub language: Language,
    pub code: String,
}

/// A generated exercise waiting for the user's review.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExerciseDraft {
    /// The future `exercise.yaml`, with its cases filled in.
    pub exercise: ExerciseFile,
    pub reference: ReferenceCode,
    /// Why each dropped input was dropped (Spanish, one per input).
    pub discarded: Vec<String>,
}

/// New cases for an existing exercise, waiting for the user's review.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CasesDraft {
    pub cases: Vec<TestCase>,
    /// Only when the exercise had no reference and the AI wrote one.
    #[serde(default)]
    pub reference: Option<ReferenceCode>,
    pub discarded: Vec<String>,
}

/// What a generation is doing, streamed to the frontend.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenerationEvent {
    Text { text: String },
    Stage { stage: Stage },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Requesting,
    Validating,
    RunningReference,
}

/// The arguments of the first `MAX_INPUTS` usable inputs.
fn capped_inputs(usable: Vec<(usize, Vec<Value>)>) -> Vec<Vec<Value>> {
    usable
        .into_iter()
        .take(MAX_INPUTS)
        .map(|(_, args)| args)
        .collect()
}

/// The inputs worth running, each with its 1-based number in the AI's list,
/// plus why the others were dropped: invalid for the signature, equal to an
/// earlier one, or already in `existing`.
pub fn usable_inputs(
    raw: &[String],
    f: &FunctionSpec,
    existing: &[Vec<Value>],
) -> (Vec<(usize, Vec<Value>)>, Vec<String>) {
    let (_, mut discarded) = parse_inputs(raw, f);
    let mut usable: Vec<(usize, Vec<Value>)> = Vec::new();
    for (i, text) in raw.iter().enumerate() {
        let number = i + 1;
        let Some(args) = parse_inputs(std::slice::from_ref(text), f).0.pop() else {
            continue;
        };
        if existing.contains(&args) {
            discarded.push(format!("Entrada {number}: ya está en el ejercicio"));
        } else if usable.iter().any(|(_, a)| *a == args) {
            discarded.push(format!("Entrada {number}: repetida"));
        } else {
            usable.push((number, args));
        }
    }
    (usable, discarded)
}

/// Pairs each usable input with the reference's outcome. The reference run
/// numbers inputs by their position among the usable ones; the messages are
/// renumbered to the AI's list so they match the parse errors.
fn pair_outcomes(
    usable: Vec<(usize, Vec<Value>)>,
    outcomes: Vec<ReferenceOutcome>,
    discarded: &mut Vec<String>,
) -> AppResult<Vec<(Vec<Value>, Value)>> {
    if usable.len() != outcomes.len() {
        return Err(AppError::Validation(
            "La solución de referencia no devolvió un resultado por entrada.".to_string(),
        ));
    }
    let mut solved = Vec::new();
    for ((number, input), outcome) in usable.into_iter().zip(outcomes) {
        match outcome {
            ReferenceOutcome::Value(v) => solved.push((input, v)),
            ReferenceOutcome::Discarded(reason) => {
                let reason = reason.split_once(": ").map_or(reason.as_str(), |(_, r)| r);
                discarded.push(format!("Entrada {number}: {reason}"));
            }
        }
    }
    Ok(solved)
}

fn validation_error(errors: &[String]) -> AppError {
    AppError::Validation(format!(
        "El ejercicio generado no es válido: {}",
        errors.join("; ")
    ))
}

/// The new exercise from the AI's document and the reference's results
/// (`outcomes` follow the order of [`usable_inputs`] with no existing cases).
pub fn build_draft(
    g: GeneratedExercise,
    outcomes: Vec<ReferenceOutcome>,
    parse_discarded: Vec<String>,
    reference_language: Language,
) -> AppResult<ExerciseDraft> {
    let (usable, _) = usable_inputs(&g.inputs, &g.function, &[]);
    let mut discarded = parse_discarded;
    let solved = pair_outcomes(usable, outcomes, &mut discarded)?;
    if solved.len() < VISIBLE_CASES {
        let mut message = format!(
            "La solución de referencia solo resolvió {} entradas; vuelve a intentarlo.",
            solved.len()
        );
        if !discarded.is_empty() {
            let reasons: Vec<&str> = discarded.iter().take(3).map(String::as_str).collect();
            message.push_str(&format!(" Motivos: {}", reasons.join("; ")));
        }
        return Err(AppError::Validation(message));
    }
    let cases = solved
        .into_iter()
        .enumerate()
        .map(|(i, (input, expected))| TestCase {
            input,
            expected,
            visible: i < VISIBLE_CASES,
        })
        .collect();
    let exercise = ExerciseFile {
        version: 1,
        title: g.title,
        topic: g.topic,
        difficulty: g.difficulty,
        statement: g.statement,
        function: g.function,
        time_limit_ms: Some(DEFAULT_TIME_LIMIT_MS),
        max_minutes: None,
        templates: Some(g.templates),
        cases,
    };
    let errors = validate(&exercise);
    if !errors.is_empty() {
        return Err(validation_error(&errors));
    }
    Ok(ExerciseDraft {
        exercise,
        reference: ReferenceCode {
            language: reference_language,
            code: g.reference,
        },
        discarded,
    })
}

/// New cases for `e` from the reference's results (`usable` and `outcomes`
/// as given by [`usable_inputs`] and the reference run). They are hidden,
/// except the ones needed to reach three visible cases.
pub fn build_cases_draft(
    e: &ExerciseFile,
    usable: Vec<(usize, Vec<Value>)>,
    outcomes: Vec<ReferenceOutcome>,
    discarded: Vec<String>,
    reference: Option<ReferenceCode>,
) -> AppResult<CasesDraft> {
    let mut discarded = discarded;
    let solved = pair_outcomes(usable, outcomes, &mut discarded)?;
    if solved.is_empty() {
        return Err(AppError::Validation(
            "La solución de referencia no resolvió ninguna entrada nueva; vuelve a intentarlo."
                .to_string(),
        ));
    }
    let visible_missing =
        VISIBLE_CASES.saturating_sub(e.cases.iter().filter(|c| c.visible).count());
    let cases = solved
        .into_iter()
        .enumerate()
        .map(|(i, (input, expected))| TestCase {
            input,
            expected,
            visible: i < visible_missing,
        })
        .collect();
    Ok(CasesDraft {
        cases,
        reference,
        discarded,
    })
}

/// What the student asks for in the new-exercise form.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerateRequest {
    pub topic: String,
    pub difficulty: Difficulty,
    #[serde(default)]
    pub description: String,
}

/// A flag for the (blocking) reference run that follows a generation's
/// cancel token. The watcher stops when this is dropped.
pub struct CancelFlag {
    flag: Arc<AtomicBool>,
    watcher: tauri::async_runtime::JoinHandle<()>,
}

impl CancelFlag {
    pub fn new(token: &CancelToken) -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        let (token, set) = (token.clone(), flag.clone());
        let watcher = tauri::async_runtime::spawn(async move {
            token.cancelled().await;
            set.store(true, Ordering::Relaxed);
        });
        CancelFlag { flag, watcher }
    }

    pub fn flag(&self) -> Arc<AtomicBool> {
        self.flag.clone()
    }
}

impl Drop for CancelFlag {
    fn drop(&mut self) {
        self.watcher.abort();
    }
}

/// The reference is written in TypeScript when Node can run it, else in Java.
pub fn reference_language(overrides: &ToolOverrides) -> AppResult<Language> {
    if resolve(Tool::Node, overrides)
        .and_then(|node| check_node(&node))
        .is_ok()
    {
        return Ok(Language::Typescript);
    }
    if resolve(Tool::Javac, overrides).is_ok() && resolve(Tool::Java, overrides).is_ok() {
        return Ok(Language::Java);
    }
    Err(AppError::Validation(
        "Para generar con IA hace falta Node.js 22.18 o superior (TypeScript) o un JDK 17 o superior (Java). Revisa Ajustes › Entorno."
            .to_string(),
    ))
}

/// Anthropic always needs a key; OpenAI-compatible servers may not.
pub fn require_key(ai: &AiConfig, key: &Option<String>) -> AppResult<()> {
    if ai.provider == Provider::Anthropic && key.is_none() {
        return Err(AppError::Validation(
            "Configura tu API key en Ajustes › IA.".to_string(),
        ));
    }
    Ok(())
}

/// Runs the reference off the async runtime; a cancel stops it.
async fn run_reference(
    function: FunctionSpec,
    time_limit_ms: u64,
    language: Language,
    code: String,
    inputs: Vec<Vec<Value>>,
    overrides: ToolOverrides,
    token: &CancelToken,
) -> AppResult<Vec<ReferenceOutcome>> {
    let cancel = CancelFlag::new(token);
    let flag = cancel.flag();
    let outcomes = run_blocking(move || {
        evaluate(
            &function,
            time_limit_ms,
            language,
            &code,
            &inputs,
            &overrides,
            &flag,
        )
    })
    .await?;
    if cancel.flag().load(Ordering::Relaxed) {
        return Err(AppError::Cancelled);
    }
    Ok(outcomes)
}

/// The whole new-exercise flow: prompt, stream, parse, run the reference,
/// build the draft. `emit` receives the stages and the streamed text.
pub async fn generate_exercise(
    ai: &AiConfig,
    key: Option<String>,
    request: &GenerateRequest,
    overrides: ToolOverrides,
    token: &CancelToken,
    emit: impl Fn(GenerationEvent),
) -> AppResult<ExerciseDraft> {
    require_key(ai, &key)?;
    let lookup = overrides.clone();
    let language = run_blocking(move || reference_language(&lookup)).await?;
    let prompt = exercise_prompt(
        request.topic.trim(),
        request.difficulty,
        request.description.trim(),
        language,
    )?;
    emit(GenerationEvent::Stage {
        stage: Stage::Requesting,
    });
    let text = stream(ai, key, &prompt, token, |t| {
        emit(GenerationEvent::Text {
            text: t.to_string(),
        })
    })
    .await?;

    emit(GenerationEvent::Stage {
        stage: Stage::Validating,
    });
    let g = parse_generated_exercise(&text)?;
    let (usable, discarded) = usable_inputs(&g.inputs, &g.function, &[]);
    let inputs = capped_inputs(usable);

    emit(GenerationEvent::Stage {
        stage: Stage::RunningReference,
    });
    let outcomes = run_reference(
        g.function.clone(),
        DEFAULT_TIME_LIMIT_MS,
        language,
        g.reference.clone(),
        inputs,
        overrides,
        token,
    )
    .await?;
    build_draft(g, outcomes, discarded, language)
}

/// The generate-cases flow for exercise `e`. `reference` is the one saved in
/// its folder; without one the AI writes it and the draft carries it.
#[allow(clippy::too_many_arguments)]
pub async fn generate_cases(
    ai: &AiConfig,
    key: Option<String>,
    e: &ExerciseFile,
    reference: Option<ReferenceCode>,
    count: u8,
    overrides: ToolOverrides,
    token: &CancelToken,
    emit: impl Fn(GenerationEvent),
) -> AppResult<CasesDraft> {
    if !(1..=MAX_CASES).contains(&count) {
        return Err(AppError::Validation(format!(
            "Pide entre 1 y {MAX_CASES} casos."
        )));
    }
    require_key(ai, &key)?;
    let language = match &reference {
        Some(r) => r.language,
        None => {
            let lookup = overrides.clone();
            run_blocking(move || reference_language(&lookup)).await?
        }
    };
    let existing: Vec<Vec<Value>> = e.cases.iter().map(|c| c.input.clone()).collect();
    let existing_text: Vec<String> = existing
        .iter()
        .map(|i| Value::Array(i.clone()).to_string())
        .collect();
    let need_reference = reference.is_none().then_some(language);
    let prompt = cases_prompt(e, &existing_text, count, need_reference);
    emit(GenerationEvent::Stage {
        stage: Stage::Requesting,
    });
    let text = stream(ai, key, &prompt, token, |t| {
        emit(GenerationEvent::Text {
            text: t.to_string(),
        })
    })
    .await?;

    emit(GenerationEvent::Stage {
        stage: Stage::Validating,
    });
    let doc = parse_generated_cases(&text)?;
    let (code, new_reference) = match reference {
        Some(r) => (r.code, None),
        None => match doc.reference.filter(|r| !r.trim().is_empty()) {
            Some(code) => (code.clone(), Some(ReferenceCode { language, code })),
            None => {
                return Err(AppError::Validation(
                    "La IA no devolvió una solución de referencia; vuelve a intentarlo."
                        .to_string(),
                ))
            }
        },
    };
    let (mut usable, discarded) = usable_inputs(&doc.inputs, &e.function, &existing);
    usable.truncate(usize::from(count));
    let inputs: Vec<Vec<Value>> = usable.iter().map(|(_, args)| args.clone()).collect();

    emit(GenerationEvent::Stage {
        stage: Stage::RunningReference,
    });
    let outcomes = run_reference(
        e.function.clone(),
        e.time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS),
        language,
        code,
        inputs,
        overrides,
        token,
    )
    .await?;
    build_cases_draft(e, usable, outcomes, discarded, new_reference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::document::parse_generated_exercise;
    use serde_json::json;

    fn generated(inputs: &[&str]) -> GeneratedExercise {
        let doc = json!({
            "title": "Doble", "topic": "Aritmética", "difficulty": "easy",
            "statement": "Devuelve el doble de `n`.",
            "function": { "name": "doble", "parameters": [{ "name": "n", "type": "int" }], "returns": "int" },
            "templates": { "java": "j", "typescript": "t" },
            "inputs": inputs,
            "reference": "export function doble(n: number): number { return 2 * n; }"
        });
        parse_generated_exercise(&doc.to_string()).unwrap()
    }

    fn values(ns: &[i64]) -> Vec<ReferenceOutcome> {
        ns.iter()
            .map(|n| ReferenceOutcome::Value(json!(n)))
            .collect()
    }

    #[test]
    fn draft_needs_three_values() {
        let g = generated(&["[1]", "[2]", "[3]", "x"]);
        let outcomes = vec![
            ReferenceOutcome::Value(json!(2)),
            ReferenceOutcome::Discarded("Entrada 2: tiempo excedido".into()),
            ReferenceOutcome::Value(json!(6)),
        ];
        let parse = vec!["Entrada 1: no es un JSON válido".to_string()];
        let err = build_draft(g, outcomes, parse, Language::Typescript).unwrap_err();
        assert_eq!(
            err.to_string(),
            "La solución de referencia solo resolvió 2 entradas; vuelve a intentarlo. \
             Motivos: Entrada 1: no es un JSON válido; Entrada 2: tiempo excedido"
        );
    }

    #[test]
    fn first_three_cases_are_visible() {
        // Input 2 is invalid, so the reference saw 4 inputs; its 2nd (the
        // AI's 3rd) timed out.
        let g = generated(&["[1]", "[\"a\"]", "[3]", "[4]", "[5]"]);
        let (usable, parse_discarded) = usable_inputs(&g.inputs, &g.function, &[]);
        assert_eq!(usable.len(), 4);
        let mut outcomes = values(&[2, 0, 8, 10]);
        outcomes[1] = ReferenceOutcome::Discarded("Entrada 2: tiempo excedido".into());
        let d = build_draft(g, outcomes, parse_discarded, Language::Typescript).unwrap();
        let visible: Vec<bool> = d.exercise.cases.iter().map(|c| c.visible).collect();
        assert_eq!(visible, [true, true, true]);
        assert_eq!(d.exercise.cases[1].input, vec![json!(4)]);
        assert_eq!(d.exercise.cases[1].expected, json!(8));
        assert_eq!(d.exercise.version, 1);
        assert_eq!(d.exercise.time_limit_ms, Some(DEFAULT_TIME_LIMIT_MS));
        assert_eq!(d.discarded.len(), 2);
        assert!(
            d.discarded[0].starts_with("Entrada 2: "),
            "{:?}",
            d.discarded
        );
        assert_eq!(d.discarded[1], "Entrada 3: tiempo excedido");
        assert_eq!(d.reference.language, Language::Typescript);

        let g = generated(&["[1]", "[2]", "[3]", "[4]", "[5]"]);
        let d = build_draft(g, values(&[2, 4, 6, 8, 10]), vec![], Language::Java).unwrap();
        let visible: Vec<bool> = d.exercise.cases.iter().map(|c| c.visible).collect();
        assert_eq!(visible, [true, true, true, false, false]);
    }

    #[test]
    fn invalid_generated_exercise_is_one_spanish_message() {
        let mut g = generated(&["[1]", "[2]", "[3]"]);
        g.function.name = "class".into();
        g.title = " ".into();
        let err = build_draft(g, values(&[2, 4, 6]), vec![], Language::Java)
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("El ejercicio generado no es válido: "),
            "{err}"
        );
        assert!(err.contains("title: no puede estar vacío"), "{err}");
        assert!(
            err.contains("function.name: «class» es una palabra reservada"),
            "{err}"
        );
    }

    #[test]
    fn new_exercise_inputs_are_capped() {
        let usable: Vec<(usize, Vec<Value>)> = (0..30).map(|i| (i + 1, vec![json!(i)])).collect();
        let inputs = capped_inputs(usable);
        assert_eq!(inputs.len(), MAX_INPUTS);
        assert_eq!(inputs[MAX_INPUTS - 1], vec![json!(MAX_INPUTS - 1)]);
    }

    #[test]
    fn usable_inputs_drop_repeated_and_existing() {
        let g = generated(&["[1]", "[2]", "[1]", "[3]"]);
        let (usable, discarded) = usable_inputs(&g.inputs, &g.function, &[vec![json!(3)]]);
        assert_eq!(usable, vec![(1, vec![json!(1)]), (2, vec![json!(2)])]);
        assert_eq!(
            discarded,
            ["Entrada 3: repetida", "Entrada 4: ya está en el ejercicio"]
        );
    }

    #[test]
    fn cases_draft_tops_up_visible_cases() {
        let g = generated(&["[1]", "[2]", "[3]"]);
        let d = build_draft(g, values(&[2, 4, 6]), vec![], Language::Java).unwrap();
        let mut exercise = d.exercise;
        exercise.cases[2].visible = false;
        let usable = vec![(1, vec![json!(7)]), (2, vec![json!(8)])];
        let c = build_cases_draft(&exercise, usable, values(&[14, 16]), vec![], None).unwrap();
        assert_eq!(
            c.cases.iter().map(|c| c.visible).collect::<Vec<_>>(),
            [true, false]
        );
        let err = build_cases_draft(
            &exercise,
            vec![(1, vec![json!(7)])],
            vec![ReferenceOutcome::Discarded("Entrada 1: x".into())],
            vec![],
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("ninguna entrada nueva"), "{err}");
    }

    #[test]
    fn cancel_token_sets_the_reference_flag() {
        tauri::async_runtime::block_on(async {
            let token = CancelToken::default();
            let cancel = CancelFlag::new(&token);
            let flag = cancel.flag();
            assert!(!flag.load(Ordering::Relaxed));
            token.cancel();
            for _ in 0..50 {
                if flag.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            assert!(flag.load(Ordering::Relaxed));
        });
    }

    #[test]
    fn missing_anthropic_key_is_explained_and_cases_are_bounded() {
        let ai = AiConfig::default();
        let err = require_key(&ai, &None).unwrap_err();
        assert_eq!(err.to_string(), "Configura tu API key en Ajustes › IA.");
        let openai = AiConfig {
            provider: Provider::Openai,
            ..AiConfig::default()
        };
        assert!(require_key(&openai, &None).is_ok());

        let g = generated(&["[1]", "[2]", "[3]"]);
        let e = build_draft(g, values(&[2, 4, 6]), vec![], Language::Java)
            .unwrap()
            .exercise;
        for count in [0, MAX_CASES + 1] {
            let r = tauri::async_runtime::block_on(generate_cases(
                &openai,
                None,
                &e,
                None,
                count,
                ToolOverrides::default(),
                &CancelToken::default(),
                |_| {},
            ));
            assert_eq!(r.unwrap_err().to_string(), "Pide entre 1 y 20 casos.");
        }
    }

    /// An OpenAI-compatible mock that streams `doc` in two pieces.
    fn openai_answer(doc: &str) -> Vec<String> {
        use crate::ai::provider::tests::{chunk, sse_head};
        let (a, b) = doc.split_at(doc.len() / 2);
        let delta = |t: &str| {
            chunk(&format!(
                "data: {}\n\n",
                json!({ "choices": [{ "delta": { "content": t } }] })
            ))
        };
        vec![
            sse_head(),
            delta(a),
            delta(b),
            chunk("data: [DONE]\n\n"),
            "0\r\n\r\n".into(),
        ]
    }

    #[tokio::test]
    async fn generation_streams_runs_the_reference_and_drafts() {
        let Ok(language) = reference_language(&ToolOverrides::default()) else {
            assert!(std::env::var_os("CI").is_none(), "CI needs node or a JDK");
            eprintln!("no toolchain, skipping");
            return;
        };
        let reference = match language {
            Language::Typescript => "export function doble(n: number): number { if (n === 4) throw new Error('no'); return 2 * n; }",
            Language::Java => "public class Reference { public static int doble(int n) { if (n == 4) throw new RuntimeException(\"no\"); return 2 * n; } }",
        };
        let doc = json!({
            "title": "Doble", "topic": "Aritmética", "difficulty": "easy",
            "statement": "Devuelve el doble de `n`.",
            "function": { "name": "doble", "parameters": [{ "name": "n", "type": "int" }], "returns": "int" },
            "templates": { "java": "j", "typescript": "t" },
            "inputs": ["[1]", "[2]", "[\"x\"]", "[4]", "[5]"],
            "reference": reference
        });
        let (url, _req) =
            crate::ai::provider::tests::serve(openai_answer(&doc.to_string()), false).await;
        let ai = AiConfig {
            provider: Provider::Openai,
            model: "m".into(),
            base_url: url,
            temperature: None,
        };
        let request = GenerateRequest {
            topic: "Aritmética".into(),
            difficulty: Difficulty::Easy,
            description: String::new(),
        };
        let events = std::sync::Mutex::new(Vec::new());
        let draft = generate_exercise(
            &ai,
            None,
            &request,
            ToolOverrides::default(),
            &CancelToken::default(),
            |e| events.lock().unwrap().push(e),
        )
        .await
        .unwrap();
        let expected: Vec<Value> = draft
            .exercise
            .cases
            .iter()
            .map(|c| c.expected.clone())
            .collect();
        assert_eq!(expected, [json!(2), json!(4), json!(10)]);
        assert_eq!(draft.discarded.len(), 2, "{:?}", draft.discarded);
        assert!(
            draft.discarded[1].starts_with("Entrada 4: "),
            "{:?}",
            draft.discarded
        );
        assert_eq!(draft.reference.language, language);
        let events = events.into_inner().unwrap();
        let stages: Vec<&GenerationEvent> = events
            .iter()
            .filter(|e| matches!(e, GenerationEvent::Stage { .. }))
            .collect();
        assert_eq!(stages.len(), 3);
        let text: String = events
            .iter()
            .filter_map(|e| match e {
                GenerationEvent::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, doc.to_string());
    }

    #[tokio::test]
    async fn cancel_stops_a_stuck_reference() {
        if reference_language(&ToolOverrides::default()).ok() != Some(Language::Typescript) {
            eprintln!("node not usable, skipping");
            return;
        }
        let g = generated(&["[1]"]);
        let token = CancelToken::default();
        let later = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            later.cancel();
        });
        let start = std::time::Instant::now();
        let r = run_reference(
            g.function,
            10_000,
            Language::Typescript,
            "export function doble(n: number): number { while (true) {} }".into(),
            vec![vec![json!(1)]],
            ToolOverrides::default(),
            &token,
        )
        .await;
        assert!(matches!(r, Err(AppError::Cancelled)), "{r:?}");
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn request_reads_the_frontend_shape() {
        let r: GenerateRequest =
            serde_json::from_value(json!({ "topic": "Pilas", "difficulty": "hard" })).unwrap();
        assert_eq!((r.topic.as_str(), r.description.as_str()), ("Pilas", ""));
        assert_eq!(r.difficulty, Difficulty::Hard);
    }

    #[test]
    fn shapes_sent_to_the_frontend() {
        let ev = GenerationEvent::Stage {
            stage: Stage::RunningReference,
        };
        assert_eq!(
            serde_json::to_value(ev).unwrap(),
            json!({ "kind": "stage", "stage": "running_reference" })
        );
        let ev = GenerationEvent::Text { text: "ab".into() };
        assert_eq!(
            serde_json::to_value(ev).unwrap(),
            json!({ "kind": "text", "text": "ab" })
        );
        let c = CasesDraft {
            cases: vec![],
            reference: Some(ReferenceCode {
                language: Language::Typescript,
                code: "x".into(),
            }),
            discarded: vec![],
        };
        assert_eq!(
            serde_json::to_value(&c).unwrap(),
            json!({ "cases": [], "reference": { "language": "typescript", "code": "x" }, "discarded": [] })
        );
    }
}
