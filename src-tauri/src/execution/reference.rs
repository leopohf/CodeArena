//! Running the AI's reference solution over generated inputs: the values it
//! returns become the cases' `expected` (the AI never writes them).

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::inputs_json;
use super::runner::{run_harness, Harness, NotRun, Role};
use super::tools::ToolOverrides;
use crate::error::{AppError, AppResult};
use crate::exercises::model::FunctionSpec;
use crate::exercises::templates::Language;
use crate::exercises::types::DataType;

/// What the reference did with one input.
#[derive(Debug, Clone, PartialEq)]
pub enum ReferenceOutcome {
    Value(Value),
    /// Why the input is dropped (Spanish, ready to show).
    Discarded(String),
}

/// Runs `code` (class `Reference` / module `reference.ts`) once over all
/// `inputs` with the harness watchdog. A compile or load error is an `Err`
/// with the compiler / loader output; per-input problems are `Discarded`.
pub fn evaluate(
    function: &FunctionSpec,
    time_limit_ms: u64,
    language: Language,
    code: &str,
    inputs: &[Vec<Value>],
    overrides: &ToolOverrides,
    cancel: &AtomicBool,
) -> AppResult<Vec<ReferenceOutcome>> {
    let returns: DataType = function.returns.parse().map_err(AppError::Validation)?;
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let mut outcomes: Vec<Option<ReferenceOutcome>> = vec![None; inputs.len()];
    // A stuck input gets the process killed, so the rest runs again after it:
    // at most one extra run per stuck input.
    let mut start = 0;
    while start < inputs.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let rest = &inputs[start..];
        let (lines, process) = match run_harness(
            function,
            language,
            Role::Reference,
            code,
            &inputs_json(rest),
            rest.len(),
            time_limit_ms,
            overrides,
            cancel,
        )? {
            Harness::Ran { lines, process } => (lines, process),
            Harness::NotRun(NotRun::CompileTimeout) => {
                return Err(AppError::Validation(
                    "La compilación de la solución de referencia tardó demasiado.".to_string(),
                ))
            }
            Harness::NotRun(NotRun::Compile(output)) => {
                return Err(AppError::Validation(format!(
                    "La solución de referencia no compila:\n{}",
                    output.trim()
                )))
            }
            Harness::NotRun(NotRun::Load(message)) => {
                return Err(AppError::Validation(format!(
                    "La solución de referencia no carga:\n{message}"
                )))
            }
        };

        // The harness reports the raw value (or error) of each input it finished.
        let mut reports: Vec<Option<Value>> = vec![None; rest.len()];
        for line in lines.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let index = v.get("case").and_then(Value::as_u64).map(|i| i as usize);
            if let Some(slot) = index.and_then(|i| reports.get_mut(i)) {
                *slot = Some(v);
            }
        }
        let mut stuck = None;
        for (i, report) in reports.into_iter().enumerate() {
            let number = start + i + 1;
            outcomes[start + i] = Some(match report {
                Some(report) => outcome(number, &report, &returns, time_limit_ms),
                None if process.timed_out => {
                    // Only the first missing input was running; the later ones
                    // never started and are retried.
                    if stuck.is_none() {
                        stuck = Some(start + i);
                        ReferenceOutcome::Discarded(format!("Entrada {number}: tiempo excedido"))
                    } else {
                        outcomes[start + i] = None;
                        continue;
                    }
                }
                None => ReferenceOutcome::Discarded(format!(
                    "Entrada {number}: el programa terminó inesperadamente"
                )),
            });
        }
        match stuck {
            Some(k) => start = k + 1,
            None => break,
        }
    }
    Ok(outcomes.into_iter().flatten().collect())
}

fn outcome(number: usize, report: &Value, returns: &DataType, limit_ms: u64) -> ReferenceOutcome {
    let timeout = || ReferenceOutcome::Discarded(format!("Entrada {number}: tiempo excedido"));
    if let Some(error) = report.get("error").and_then(Value::as_str) {
        return ReferenceOutcome::Discarded(format!(
            "Entrada {number}: la solución de referencia lanzó un error: {error}"
        ));
    }
    if report
        .get("ms")
        .and_then(Value::as_f64)
        .is_some_and(|ms| ms > limit_ms as f64)
    {
        return timeout();
    }
    match report.get("value") {
        Some(value) if returns.check(value, "").is_ok() => ReferenceOutcome::Value(value.clone()),
        _ => ReferenceOutcome::Discarded(format!(
            "Entrada {number}: la referencia devolvió un valor que no es {returns}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::model::Parameter;
    use serde_json::json;
    use std::sync::{Mutex, MutexGuard};

    fn toolchain() -> Option<MutexGuard<'static, ()>> {
        static TOOLCHAIN: Mutex<()> = Mutex::new(());
        let ok = ["javac", "java", "node"]
            .iter()
            .all(|t| crate::execution::tool_for_tests(t).is_some());
        assert!(
            ok || std::env::var_os("CI").is_none(),
            "javac/java/node must be on PATH on CI"
        );
        if !ok {
            eprintln!("javac/java/node not found, skipping");
        }
        ok.then(|| TOOLCHAIN.lock().unwrap_or_else(|p| p.into_inner()))
    }

    fn spec(returns: &str) -> FunctionSpec {
        FunctionSpec {
            name: "f".into(),
            parameters: vec![Parameter {
                name: "n".into(),
                type_name: "int".into(),
            }],
            returns: returns.into(),
        }
    }

    fn inputs() -> Vec<Vec<Value>> {
        vec![vec![json!(1)], vec![json!(2)], vec![json!(3)]]
    }

    fn ts(returns: &str, body: &str, limit: u64) -> AppResult<Vec<ReferenceOutcome>> {
        let code = format!("export function f(n: number): number {{\n{body}\n}}\n");
        evaluate(
            &spec(returns),
            limit,
            Language::Typescript,
            &code,
            &inputs(),
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
    }

    #[test]
    fn reference_values_become_expected() {
        let Some(_t) = toolchain() else { return };
        let out = ts("int", "return n * 10;", 1000).unwrap();
        assert_eq!(out, [10, 20, 30].map(|n| ReferenceOutcome::Value(json!(n))));
    }

    #[test]
    fn throwing_input_is_discarded() {
        let Some(_t) = toolchain() else { return };
        let out = ts(
            "int",
            "if (n === 3) throw new Error('mal'); return n;",
            1000,
        )
        .unwrap();
        assert_eq!(out[0], ReferenceOutcome::Value(json!(1)));
        assert_eq!(
            out[2],
            ReferenceOutcome::Discarded(
                "Entrada 3: la solución de referencia lanzó un error: Error: mal".into()
            )
        );
    }

    #[test]
    fn looping_input_is_discarded_and_others_kept() {
        let Some(_t) = toolchain() else { return };
        let out = ts("int", "while (n === 2) {} return n;", 300).unwrap();
        assert_eq!(out[0], ReferenceOutcome::Value(json!(1)));
        assert_eq!(
            out[1],
            ReferenceOutcome::Discarded("Entrada 2: tiempo excedido".into())
        );
        assert_eq!(out[2], ReferenceOutcome::Value(json!(3)));
    }

    #[test]
    fn first_input_looping_keeps_the_rest() {
        let Some(_t) = toolchain() else { return };
        let out = ts("int", "while (n === 1) {} return n;", 300).unwrap();
        assert_eq!(
            out[0],
            ReferenceOutcome::Discarded("Entrada 1: tiempo excedido".into())
        );
        assert_eq!(out[1], ReferenceOutcome::Value(json!(2)));
        assert_eq!(out[2], ReferenceOutcome::Value(json!(3)));
    }

    #[test]
    fn process_exit_is_reported_as_unexpected_end() {
        let Some(_t) = toolchain() else { return };
        let out = ts("int", "if (n === 2) process.exit(0); return n;", 1000).unwrap();
        assert_eq!(out[0], ReferenceOutcome::Value(json!(1)));
        assert_eq!(
            out[1],
            ReferenceOutcome::Discarded("Entrada 2: el programa terminó inesperadamente".into())
        );
    }

    #[test]
    fn cancelled_before_the_call_is_cancelled() {
        let Some(_t) = toolchain() else { return };
        let cancel = AtomicBool::new(true);
        let r = evaluate(
            &spec("int"),
            1000,
            Language::Typescript,
            "export function f(n: number): number { return n; }\n",
            &inputs(),
            &ToolOverrides::default(),
            &cancel,
        );
        assert!(matches!(r, Err(AppError::Cancelled)), "{r:?}");
    }

    #[test]
    fn wrong_return_type_is_discarded() {
        let Some(_t) = toolchain() else { return };
        let out = ts("int[]", "return n === 2 ? 5 : [n];", 1000).unwrap();
        assert_eq!(out[0], ReferenceOutcome::Value(json!([1])));
        assert_eq!(
            out[1],
            ReferenceOutcome::Discarded(
                "Entrada 2: la referencia devolvió un valor que no es int[]".into()
            )
        );
    }

    #[test]
    fn java_reference_class_is_used() {
        let Some(_t) = toolchain() else { return };
        let code =
            "public class Reference {\n    public static int f(int n) { return n + 100; }\n}\n";
        let out = evaluate(
            &spec("int"),
            1000,
            Language::Java,
            code,
            &inputs(),
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(
            out,
            [101, 102, 103].map(|n| ReferenceOutcome::Value(json!(n)))
        );
    }

    #[test]
    fn reference_compile_error_is_reported() {
        let Some(_t) = toolchain() else { return };
        let code = "public class Reference {\n    public static int f(int n) { return n + }\n}\n";
        let err = evaluate(
            &spec("int"),
            1000,
            Language::Java,
            code,
            &inputs(),
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.starts_with("La solución de referencia no compila:\n"),
            "{msg}"
        );
        assert!(msg.contains("Reference.java:2"), "{msg}");
    }
}
