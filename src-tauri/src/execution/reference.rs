//! Running the AI's reference solution over generated inputs: the values it
//! returns become the cases' `expected` (the AI never writes them).

use std::sync::atomic::AtomicBool;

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
#[allow(dead_code)] // called by the generation flow (Task 6)
pub fn evaluate(
    function: &FunctionSpec,
    time_limit_ms: u64,
    language: Language,
    code: &str,
    inputs: &[Vec<Value>],
    overrides: &ToolOverrides,
) -> AppResult<Vec<ReferenceOutcome>> {
    let returns: DataType = function.returns.parse().map_err(AppError::Validation)?;
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let lines = match run_harness(
        function,
        language,
        Role::Reference,
        code,
        &inputs_json(inputs),
        inputs.len(),
        time_limit_ms,
        overrides,
        &AtomicBool::new(false),
    )? {
        Harness::Ran { lines, .. } => lines,
        Harness::NotRun(NotRun::CompileTimeout) => {
            return Err(AppError::Validation(
                "La compilación de la solución de referencia tardó demasiado.".to_string(),
            ))
        }
        Harness::NotRun(NotRun::Compile(output)) => {
            return Err(AppError::Validation(output.trim().to_string()))
        }
        Harness::NotRun(NotRun::Load(message)) => return Err(AppError::Validation(message)),
    };

    // The harness reports the raw value (or error) of each input it finished.
    let mut reports: Vec<Option<Value>> = vec![None; inputs.len()];
    for line in lines.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let index = v.get("case").and_then(Value::as_u64).map(|i| i as usize);
        if let Some(slot) = index.and_then(|i| reports.get_mut(i)) {
            *slot = Some(v);
        }
    }
    Ok(reports
        .into_iter()
        .enumerate()
        .map(|(i, report)| outcome(i + 1, report, &returns, time_limit_ms))
        .collect())
}

fn outcome(
    number: usize,
    report: Option<Value>,
    returns: &DataType,
    limit_ms: u64,
) -> ReferenceOutcome {
    let timeout = || ReferenceOutcome::Discarded(format!("Entrada {number}: tiempo excedido"));
    // Never finished: killed by the watchdog or the program ended early.
    let Some(report) = report else {
        return timeout();
    };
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
        // Inputs after the stuck one never ran: they are discarded too.
        assert_eq!(
            out[2],
            ReferenceOutcome::Discarded("Entrada 3: tiempo excedido".into())
        );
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
        )
        .unwrap_err();
        assert!(err.to_string().contains("Reference.java:2"), "{err}");
    }
}
