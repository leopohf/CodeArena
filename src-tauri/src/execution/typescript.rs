//! TypeScript test harness run with Node's native type stripping.

pub const RUNNER_FILE: &str = "runner.mts";
pub const PACKAGE_FILE: &str = "package.json";
/// Marks the temp folder as an ES module package so `.ts` files load as modules.
pub const PACKAGE_JSON: &str = r#"{"type":"module"}"#;

/// ES module that runs every case against `solution.ts` and appends one JSON
/// line per case (or a single `load_error` line) to the results file.
#[cfg(test)] // production code uses runner_source_for
pub fn runner_source(function_name: &str) -> String {
    runner_source_for(function_name, "solution.ts")
}

/// [`runner_source`] importing `./<module_file>` instead of the solution.
pub fn runner_source_for(function_name: &str, module_file: &str) -> String {
    // `Value`'s Display is infallible JSON: the name comes out quoted and escaped.
    let name = serde_json::Value::from(function_name).to_string();
    RUNNER_TEMPLATE
        .replace("__NAME__", &name)
        .replace("__MODULE__", module_file)
}

const RUNNER_TEMPLATE: &str = r#"import { readFileSync, appendFileSync } from 'node:fs';

const NAME = __NAME__;
const results = process.argv[2];
const write = (obj) => appendFileSync(results, JSON.stringify(obj) + '\n');

const cases = JSON.parse(readFileSync(new URL('./cases.json', import.meta.url), 'utf8'));

let mod;
try {
  mod = await import('./__MODULE__');
} catch (e) {
  const message = e && e.message !== undefined ? String(e.message) : String(e);
  const stack = e && typeof e.stack === 'string' ? e.stack.split('\n') : [];
  const frame = stack.find((l) => l.trim().startsWith('at '));
  write({ load_error: frame ? message + '\n' + frame.trim() : message });
  process.exit(0);
}

if (typeof mod[NAME] !== 'function') {
  write({ load_error: '__MODULE__ no exporta la función ' + NAME });
  process.exit(0);
}

const fn = mod[NAME];
for (let i = 0; i < cases.length; i++) {
  const start = performance.now();
  try {
    const v = fn(...cases[i]);
    const ms = performance.now() - start;
    write({ case: i, value: v === undefined ? null : v, ms });
  } catch (e) {
    const ms = performance.now() - start;
    const name = e && e.name ? e.name : 'Error';
    const message = e && e.message !== undefined ? e.message : String(e);
    write({ case: i, error: name + ': ' + message, ms });
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::{cases_json, CASES_FILE};
    use crate::exercises::model::TestCase;
    use serde_json::json;
    use std::process::Command;

    fn case(input: Vec<serde_json::Value>) -> TestCase {
        TestCase {
            input,
            expected: json!(null),
            visible: true,
        }
    }

    #[test]
    fn runner_embeds_function_name_as_json() {
        let src = runner_source("sumaDos");
        assert!(src.contains("\"sumaDos\""));
        assert!(src.contains("./cases.json"));
        assert!(src.contains("./solution.ts"));
    }

    #[test]
    fn cases_json_is_the_list_of_inputs() {
        let cases = vec![case(vec![json!(1), json!("a")]), case(vec![json!([1, 2])])];
        assert_eq!(cases_json(&cases), r#"[[1,"a"],[[1,2]]]"#);
    }

    fn run_node(node: &std::path::Path, solution: &str, cases: &str) -> Vec<serde_json::Value> {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        std::fs::write(p.join("solution.ts"), solution).unwrap();
        std::fs::write(p.join(RUNNER_FILE), runner_source("f")).unwrap();
        std::fs::write(p.join(CASES_FILE), cases).unwrap();
        std::fs::write(p.join(PACKAGE_FILE), PACKAGE_JSON).unwrap();
        let results = p.join("results.jsonl");
        Command::new(node)
            .args(["--disable-warning=ExperimentalWarning", RUNNER_FILE])
            .arg(&results)
            .current_dir(p)
            .output()
            .unwrap();
        std::fs::read_to_string(&results)
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn runner_reports_values_errors_and_load_errors() {
        let Some(node) = crate::execution::tool_for_tests("node") else {
            eprintln!("node not found, skipping");
            return;
        };
        let ok = "export function f(n: number): number { if (n < 0) throw new RangeError('negativo'); return n * 2; }\n";
        let lines = run_node(&node, ok, "[[2],[-1]]");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["case"], 0);
        assert_eq!(lines[0]["value"], 4);
        assert!(lines[0]["ms"].is_number());
        assert_eq!(lines[1]["case"], 1);
        assert_eq!(lines[1]["error"], "RangeError: negativo");

        let lines = run_node(&node, "export function f( {\n", "[[1]]");
        assert_eq!(lines.len(), 1);
        assert!(lines[0]["load_error"].is_string());

        let lines = run_node(
            &node,
            "export function g(): number { return 1; }\n",
            "[[1]]",
        );
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0]["load_error"],
            "solution.ts no exporta la función f"
        );
    }
}
