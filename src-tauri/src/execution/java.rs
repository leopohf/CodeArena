//! Java test harness: test cases as Java literals plus a JSON serializer.

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::exercises::model::{FunctionSpec, TestCase};
use crate::exercises::templates::java_type;
use crate::exercises::types::DataType;

/// File name of the generated runner, next to `Solution.java`.
pub const RUNNER_FILE: &str = "CodeArenaRunner.java";

/// `v` written as a Java expression of type `t`.
///
/// Strings never use `\u` escapes: javac decodes them before lexing, so a
/// `\u000a` would end the string literal. Control characters use octal escapes.
pub fn java_literal(v: &Value, t: &DataType) -> AppResult<String> {
    let invalid = || AppError::Validation(format!("valor no válido para {}", java_type(t)));
    match t {
        DataType::Int => v
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .map(|n| n.to_string())
            .ok_or_else(invalid),
        DataType::Long => v.as_i64().map(|n| format!("{n}L")).ok_or_else(invalid),
        DataType::Double => v
            .as_f64()
            .filter(|d| d.is_finite())
            .map(|d| format!("{d:?}"))
            .ok_or_else(invalid),
        DataType::Boolean => v.as_bool().map(|b| b.to_string()).ok_or_else(invalid),
        DataType::String => v.as_str().map(string_literal).ok_or_else(invalid),
        DataType::List(inner) => {
            let elements = v.as_array().ok_or_else(invalid)?;
            let items = elements
                .iter()
                .map(|e| java_literal(e, inner))
                .collect::<AppResult<Vec<_>>>()?;
            Ok(format!("new {}{{{}}}", java_type(t), items.join(", ")))
        }
    }
}

fn string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\{:03o}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Source of `CodeArenaRunner.java`: calls `Solution.<name>` once per case and
/// appends one results-protocol line per case to the file in `args[0]`.
/// One method per case keeps each under the JVM's 64 KB method size limit.
pub fn runner_source(f: &FunctionSpec, cases: &[TestCase]) -> AppResult<String> {
    let types = f
        .parameters
        .iter()
        .map(|p| {
            p.type_name
                .parse::<DataType>()
                .map_err(AppError::Validation)
        })
        .collect::<AppResult<Vec<_>>>()?;
    let mut methods = String::new();
    let mut dispatch = String::new();
    for (i, case) in cases.iter().enumerate() {
        if case.input.len() != types.len() {
            return Err(AppError::Validation(format!(
                "el caso {} tiene {} argumentos y la función espera {}",
                i + 1,
                case.input.len(),
                types.len()
            )));
        }
        let args = case
            .input
            .iter()
            .zip(&types)
            .map(|(v, t)| java_literal(v, t))
            .collect::<AppResult<Vec<_>>>()?;
        methods.push_str(&format!(
            "    static Object case{i}() throws Throwable {{\n        return Solution.{}({});\n    }}\n\n",
            f.name,
            args.join(", ")
        ));
        dispatch.push_str(&format!("            case {i}: return case{i}();\n"));
    }
    Ok(RUNNER_TEMPLATE
        .replace("/*CASES*/\n", &methods)
        .replace("/*DISPATCH*/\n", &dispatch)
        .replace("/*COUNT*/", &cases.len().to_string()))
}

const RUNNER_TEMPLATE: &str = r##"import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;

public class CodeArenaRunner {
/*CASES*/
    static Object run(int i) throws Throwable {
        switch (i) {
/*DISPATCH*/
            default: throw new IllegalStateException("no case " + i);
        }
    }

    public static void main(String[] args) throws Exception {
        try (Writer out = new OutputStreamWriter(new FileOutputStream(args[0], true), StandardCharsets.UTF_8)) {
            for (int i = 0; i < /*COUNT*/; i++) {
                String line;
                long start = System.nanoTime();
                try {
                    Object value = run(i);
                    double ms = (System.nanoTime() - start) / 1e6;
                    line = "{\"case\":" + i + ",\"value\":" + json(value) + ",\"ms\":" + ms + "}";
                } catch (Throwable t) {
                    double ms = (System.nanoTime() - start) / 1e6;
                    line = "{\"case\":" + i + ",\"error\":" + quote(describe(t)) + ",\"ms\":" + ms + "}";
                }
                out.write(line);
                out.write("\n");
                out.flush();
            }
        }
    }

    static String describe(Throwable t) {
        String name = t.getClass().getSimpleName();
        String message = t.getMessage();
        return message == null ? name : name + ": " + message;
    }

    static String json(Object o) {
        if (o == null) return "null";
        if (o instanceof String) return quote((String) o);
        if (o instanceof Double) {
            double d = (Double) o;
            return Double.isFinite(d) ? Double.toString(d) : "null";
        }
        if (o instanceof Integer || o instanceof Long || o instanceof Boolean) return o.toString();
        StringBuilder b = new StringBuilder("[");
        if (o instanceof int[]) {
            int[] a = (int[]) o;
            for (int i = 0; i < a.length; i++) b.append(i == 0 ? "" : ",").append(a[i]);
        } else if (o instanceof long[]) {
            long[] a = (long[]) o;
            for (int i = 0; i < a.length; i++) b.append(i == 0 ? "" : ",").append(a[i]);
        } else if (o instanceof double[]) {
            double[] a = (double[]) o;
            for (int i = 0; i < a.length; i++) b.append(i == 0 ? "" : ",").append(json(a[i]));
        } else if (o instanceof boolean[]) {
            boolean[] a = (boolean[]) o;
            for (int i = 0; i < a.length; i++) b.append(i == 0 ? "" : ",").append(a[i]);
        } else if (o instanceof Object[]) {
            Object[] a = (Object[]) o;
            for (int i = 0; i < a.length; i++) b.append(i == 0 ? "" : ",").append(json(a[i]));
        } else {
            throw new IllegalArgumentException("tipo de retorno no soportado: " + o.getClass().getName());
        }
        return b.append("]").toString();
    }

    static String quote(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': b.append("\\\""); break;
                case '\\': b.append("\\\\"); break;
                case '\n': b.append("\\n"); break;
                case '\r': b.append("\\r"); break;
                case '\t': b.append("\\t"); break;
                default:
                    if (c < 0x20) b.append(String.format("\\u%04x", (int) c));
                    else b.append(c);
            }
        }
        return b.append("\"").toString();
    }
}
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::model::Parameter;
    use serde_json::json;

    fn t(text: &str) -> DataType {
        text.parse().unwrap()
    }

    fn lit(v: Value, ty: &str) -> String {
        java_literal(&v, &t(ty)).unwrap()
    }

    fn spec(name: &str, params: &[(&str, &str)], returns: &str) -> FunctionSpec {
        FunctionSpec {
            name: name.into(),
            parameters: params
                .iter()
                .map(|(n, ty)| Parameter {
                    name: (*n).into(),
                    type_name: (*ty).into(),
                })
                .collect(),
            returns: returns.into(),
        }
    }

    fn case(input: Vec<Value>, expected: Value) -> TestCase {
        TestCase {
            input,
            expected,
            visible: true,
        }
    }

    #[test]
    fn java_scalar_literals() {
        assert_eq!(lit(json!(5), "int"), "5");
        assert_eq!(lit(json!(-2147483648i64), "int"), "-2147483648");
        assert_eq!(lit(json!(5), "long"), "5L");
        assert_eq!(lit(json!(3), "double"), "3.0");
        assert_eq!(lit(json!(2.5), "double"), "2.5");
        assert_eq!(lit(json!(1e-7), "double"), "1e-7");
        assert_eq!(lit(json!(true), "boolean"), "true");
        assert_eq!(lit(json!(false), "boolean"), "false");
        assert_eq!(lit(json!("hola"), "string"), "\"hola\"");
    }

    #[test]
    fn java_string_literals_escape_everything() {
        assert_eq!(
            lit(json!("a\"b\\c\nd\te\u{1}ñ"), "string"),
            r#""a\"b\\c\nd\te\001ñ""#
        );
        assert_eq!(lit(json!("x\ry\u{1f}"), "string"), r#""x\ry\037""#);
        // A literal backslash-u must not become a Unicode escape for javac.
        let source = lit(json!("\\u000a"), "string");
        assert_eq!(source, r#""\\u000a""#);
    }

    #[test]
    fn java_array_literals() {
        assert_eq!(lit(json!([1, 2]), "int[]"), "new int[]{1, 2}");
        assert_eq!(lit(json!([]), "int[]"), "new int[]{}");
        assert_eq!(lit(json!([1, 2]), "long[]"), "new long[]{1L, 2L}");
        assert_eq!(lit(json!([1, 0.5]), "double[]"), "new double[]{1.0, 0.5}");
        assert_eq!(lit(json!(["a"]), "string[]"), "new String[]{\"a\"}");
        assert_eq!(
            lit(json!([[1], []]), "int[][]"),
            "new int[][]{new int[]{1}, new int[]{}}"
        );
        assert_eq!(lit(json!([]), "boolean[][]"), "new boolean[][]{}");
    }

    #[test]
    fn java_literal_rejects_type_mismatch() {
        let cases = [
            (json!("1"), "int"),
            (json!(1.5), "int"),
            (json!(3_000_000_000i64), "int"),
            (json!(1), "string"),
            (json!(null), "int[]"),
            (json!([1, "a"]), "int[]"),
            (json!([1]), "int[][]"),
            (json!(1), "boolean"),
            (json!("x"), "double"),
        ];
        for (v, ty) in cases {
            let result = java_literal(&v, &t(ty));
            assert!(
                matches!(result, Err(AppError::Validation(_))),
                "{v} as {ty} gave {result:?}"
            );
        }
    }

    #[test]
    fn runner_has_one_method_per_case() {
        let f = spec("add", &[("a", "int"), ("b", "long")], "long");
        let cases = vec![
            case(vec![json!(1), json!(2)], json!(3)),
            case(vec![json!(-4), json!(5)], json!(1)),
        ];
        let source = runner_source(&f, &cases).unwrap();
        assert!(source.contains("public class CodeArenaRunner"));
        assert!(source.contains("static Object case0() throws Throwable"));
        assert!(source.contains("return Solution.add(1, 2L);"));
        assert!(source.contains("static Object case1() throws Throwable"));
        assert!(source.contains("return Solution.add(-4, 5L);"));
        assert!(!source.contains("case2()"));
        assert!(source.contains("public static void main(String[] args)"));
    }

    #[test]
    fn runner_rejects_wrong_argument_count() {
        let f = spec("add", &[("a", "int"), ("b", "int")], "int");
        let result = runner_source(&f, &[case(vec![json!(1)], json!(1))]);
        assert!(matches!(result, Err(AppError::Validation(_))));
    }

    #[test]
    fn runner_compiles_and_reports_cases() {
        let (Some(javac), Some(java)) = (
            crate::execution::tool_for_tests("javac"),
            crate::execution::tool_for_tests("java"),
        ) else {
            eprintln!("note: javac/java not in PATH; skipping runner_compiles_and_reports_cases");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let solution = r#"public class Solution {
    public static int[] echo(int[] xs, String s, int d) {
        if (d == 0) {
            int z = xs.length / d;
        }
        if (d == 2) {
            throw new IllegalStateException("sin mensaje útil");
        }
        System.out.println("salida del estudiante");
        return xs;
    }
}
"#;
        std::fs::write(dir.path().join("Solution.java"), solution).unwrap();

        // A String-returning method is exercised through a second function.
        let f = spec(
            "echo",
            &[("xs", "int[]"), ("s", "string"), ("d", "int")],
            "int[]",
        );
        let cases = vec![
            case(vec![json!([1, 2]), json!("x"), json!(1)], json!([1, 2])),
            case(vec![json!([]), json!("y"), json!(0)], json!([])),
            case(vec![json!([3]), json!("z"), json!(2)], json!([3])),
        ];
        let runner = runner_source(&f, &cases).unwrap();
        std::fs::write(dir.path().join(RUNNER_FILE), runner).unwrap();

        // Second harness for a String return value with quotes and ñ.
        let text_dir = tempfile::tempdir().unwrap();
        std::fs::write(
            text_dir.path().join("Solution.java"),
            "public class Solution {\n    public static String twice(String s) {\n        return s + s;\n    }\n}\n",
        )
        .unwrap();
        let g = spec("twice", &[("s", "string")], "string");
        let text_cases = vec![case(vec![json!("a\"ñ\n\\\u{1}")], json!(""))];
        std::fs::write(
            text_dir.path().join(RUNNER_FILE),
            runner_source(&g, &text_cases).unwrap(),
        )
        .unwrap();

        let run = |dir: &std::path::Path| -> Vec<Value> {
            let classes = dir.join("classes");
            let status = std::process::Command::new(&javac)
                .args(["-encoding", "UTF-8", "-d"])
                .arg(&classes)
                .arg(dir.join("Solution.java"))
                .arg(dir.join(RUNNER_FILE))
                .status()
                .unwrap();
            assert!(status.success(), "javac failed");
            let results = dir.join("results.jsonl");
            let output = std::process::Command::new(&java)
                .arg("-Dfile.encoding=UTF-8")
                .arg("-cp")
                .arg(&classes)
                .arg("CodeArenaRunner")
                .arg(&results)
                .output()
                .unwrap();
            assert!(output.status.success(), "java failed: {output:?}");
            std::fs::read_to_string(&results)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        };

        let lines = run(dir.path());
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0]["case"], json!(0));
        assert_eq!(lines[0]["value"], json!([1, 2]));
        assert!(lines[0]["ms"].as_f64().unwrap() >= 0.0);
        assert_eq!(lines[1]["case"], json!(1));
        assert_eq!(lines[1]["error"], json!("ArithmeticException: / by zero"));
        assert!(lines[1].get("value").is_none());
        assert!(lines[1]["ms"].is_number());
        assert_eq!(lines[2]["case"], json!(2));
        assert_eq!(
            lines[2]["error"],
            json!("IllegalStateException: sin mensaje útil")
        );

        let text_lines = run(text_dir.path());
        assert_eq!(text_lines.len(), 1);
        assert_eq!(text_lines[0]["value"], json!("a\"ñ\n\\\u{1}a\"ñ\n\\\u{1}"));
    }
}
