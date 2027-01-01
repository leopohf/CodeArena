//! Java test harness. `CodeArenaRunner` reads the cases from `cases.json`
//! (inputs are never compiled in: a large case would exceed the JVM's 64 KB
//! method limit), converts each argument to the declared Java type and calls
//! `Solution.<name>` once per case.

use crate::error::{AppError, AppResult};
use crate::exercises::model::FunctionSpec;
use crate::exercises::templates::java_type;
use crate::exercises::types::DataType;

pub const RUNNER_FILE: &str = "CodeArenaRunner.java";

/// Name of the generated converter from a parsed JSON value to `t`.
fn converter_name(t: &DataType) -> String {
    let mut current = t;
    let mut dims = 0;
    while let DataType::List(inner) = current {
        current = inner;
        dims += 1;
    }
    format!("as_{current}_{dims}")
}

/// Converter methods for `t` and every list level inside it, in dependency order.
fn converters(t: &DataType, out: &mut Vec<(String, String)>) {
    let name = converter_name(t);
    if out.iter().any(|(n, _)| *n == name) {
        return;
    }
    let java = java_type(t);
    let body = match t {
        DataType::Int => "return ((Number) o).intValue();".to_string(),
        DataType::Long => "return ((Number) o).longValue();".to_string(),
        DataType::Double => "return ((Number) o).doubleValue();".to_string(),
        DataType::Boolean => "return (Boolean) o;".to_string(),
        DataType::String => "return (String) o;".to_string(),
        DataType::List(inner) => {
            converters(inner, out);
            // `new int[n][]` for nested arrays: the size goes in the first brackets.
            let element = java_type(inner);
            let allocation = match element.split_once('[') {
                Some((base, rest)) => format!("new {base}[l.size()][{rest}"),
                None => format!("new {element}[l.size()]"),
            };
            format!(
                "List<?> l = (List<?>) o;\n        {java} r = {allocation};\n        for (int i = 0; i < r.length; i++) r[i] = {}(l.get(i));\n        return r;",
                converter_name(inner)
            )
        }
    };
    out.push((
        name.clone(),
        format!("    static {java} {name}(Object o) {{\n        {body}\n    }}\n"),
    ));
}

/// Source of `CodeArenaRunner.java`. It appends one results-protocol line per
/// case to the file in `args[0]`; the cases come from the file in `args[1]`.
#[cfg(test)] // production code uses runner_source_for
pub fn runner_source(f: &FunctionSpec) -> AppResult<String> {
    runner_source_for(f, "Solution")
}

/// [`runner_source`] calling `<class>.<name>` (`Solution` or `Reference`).
pub fn runner_source_for(f: &FunctionSpec, class: &str) -> AppResult<String> {
    let mut methods = Vec::new();
    let mut args = Vec::new();
    for (i, p) in f.parameters.iter().enumerate() {
        let t: DataType = p.type_name.parse().map_err(AppError::Validation)?;
        converters(&t, &mut methods);
        args.push(format!("{}(a.get({i}))", converter_name(&t)));
    }
    let methods: String = methods.into_iter().map(|(_, m)| m + "\n").collect();
    let call = format!(
        "    static Object call(List<?> a) throws Throwable {{\n        return {}.{}({});\n    }}\n",
        class,
        f.name,
        args.join(", ")
    );
    Ok(RUNNER_TEMPLATE.replace("/*CONVERTERS*/\n", &(methods + &call)))
}

const RUNNER_TEMPLATE: &str = r##"import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;

public class CodeArenaRunner {
/*CONVERTERS*/
    public static void main(String[] args) throws Exception {
        String text = new String(Files.readAllBytes(Paths.get(args[1])), StandardCharsets.UTF_8);
        List<?> cases = (List<?>) new Json(text).value();
        try (Writer out = new OutputStreamWriter(new FileOutputStream(args[0], true), StandardCharsets.UTF_8)) {
            for (int i = 0; i < cases.size(); i++) {
                List<?> input = (List<?>) cases.get(i);
                String line;
                long start = System.nanoTime();
                try {
                    Object value = call(input);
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

    /** Minimal JSON reader for the inputs written by CodeArena. */
    static final class Json {
        private final String s;
        private int i;

        Json(String s) { this.s = s; }

        Object value() {
            space();
            char c = s.charAt(i);
            if (c == '[') {
                i++;
                List<Object> list = new ArrayList<>();
                space();
                if (s.charAt(i) == ']') { i++; return list; }
                while (true) {
                    list.add(value());
                    space();
                    if (s.charAt(i++) == ']') return list;
                }
            }
            if (c == '"') return string();
            if (s.startsWith("true", i)) { i += 4; return Boolean.TRUE; }
            if (s.startsWith("false", i)) { i += 5; return Boolean.FALSE; }
            if (s.startsWith("null", i)) { i += 4; return null; }
            int start = i;
            while (i < s.length() && "+-0123456789.eE".indexOf(s.charAt(i)) >= 0) i++;
            String number = s.substring(start, i);
            boolean decimal = number.indexOf('.') >= 0 || number.indexOf('e') >= 0 || number.indexOf('E') >= 0;
            return decimal ? (Object) Double.valueOf(number) : (Object) Long.valueOf(number);
        }

        private void space() {
            while (i < s.length() && Character.isWhitespace(s.charAt(i))) i++;
        }

        private String string() {
            i++;
            StringBuilder b = new StringBuilder();
            while (true) {
                char c = s.charAt(i++);
                if (c == '"') return b.toString();
                if (c != '\\') { b.append(c); continue; }
                char e = s.charAt(i++);
                switch (e) {
                    case 'n': b.append('\n'); break;
                    case 'r': b.append('\r'); break;
                    case 't': b.append('\t'); break;
                    case 'b': b.append('\b'); break;
                    case 'f': b.append('\f'); break;
                    case 'u': b.append((char) Integer.parseInt(s.substring(i, i + 4), 16)); i += 4; break;
                    default: b.append(e);
                }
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
    use crate::execution::{cases_json, CASES_FILE};
    use crate::exercises::model::{Parameter, TestCase};
    use serde_json::{json, Value};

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
    fn runner_calls_the_function_through_typed_converters() {
        let f = spec(
            "add",
            &[("a", "int"), ("b", "long"), ("m", "string[][]")],
            "long",
        );
        let source = runner_source(&f).unwrap();
        assert!(source.contains(
            "return Solution.add(as_int_0(a.get(0)), as_long_0(a.get(1)), as_string_2(a.get(2)));"
        ));
        assert!(source.contains("static String[][] as_string_2(Object o)"));
        assert!(source.contains("String[][] r = new String[l.size()][];"));
        assert!(source.contains("static String[] as_string_1(Object o)"));
        assert!(source.contains("String[] r = new String[l.size()];"));
        // Each converter appears once even if several parameters need it.
        let g = spec("g", &[("a", "int[]"), ("b", "int[]")], "int");
        assert_eq!(
            runner_source(&g)
                .unwrap()
                .matches("static int[] as_int_1")
                .count(),
            1
        );
    }

    #[test]
    fn runner_source_has_no_unicode_escapes_for_javac() {
        // javac decodes \u before lexing; the template must never contain one
        // that is not itself escaped.
        let source = runner_source(&spec("f", &[], "int")).unwrap();
        for (i, _) in source.match_indices("\\u") {
            let backslashes = source[..=i]
                .chars()
                .rev()
                .take_while(|&c| c == '\\')
                .count();
            assert!(backslashes % 2 == 0, "raw \\u escape at byte {i}");
        }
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
        std::fs::write(dir.path().join(RUNNER_FILE), runner_source(&f).unwrap()).unwrap();
        std::fs::write(dir.path().join(CASES_FILE), cases_json(&cases)).unwrap();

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
            runner_source(&g).unwrap(),
        )
        .unwrap();
        std::fs::write(text_dir.path().join(CASES_FILE), cases_json(&text_cases)).unwrap();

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
                .arg(dir.join(CASES_FILE))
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
