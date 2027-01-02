//! Compiling and running a harness under time limits with capped output.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use std::fs;
use std::path::Path;

use super::compare::{score, values_match};
use super::report::{CaseResult, CaseStatus, Outcome, RunMode, RunReport};
use super::tools::{check_node, missing_message, resolve, Tool, ToolOverrides};
use super::{cases_json, java, typescript, CASES_FILE};
use crate::error::{AppError, AppResult};
use crate::exercises::detail::{exercise_dir, load};
use crate::exercises::loading::read_text;
use crate::exercises::model::{FunctionSpec, TestCase, DEFAULT_TIME_LIMIT_MS};
use crate::exercises::templates::{java_type, Language};
use crate::exercises::types::DataType;

/// Most of the student's output kept for the report (64 KiB).
pub const OUTPUT_CAP: usize = 64 * 1024;
/// How long to wait for the output readers once the process is gone.
const READER_GRACE: Duration = Duration::from_secs(1);

pub struct ProcessResult {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    /// stdout and stderr interleaved as they arrived, at most `OUTPUT_CAP` bytes.
    pub output: String,
    pub truncated: bool,
}

#[derive(Default)]
struct Captured {
    bytes: Vec<u8>,
    truncated: bool,
}

/// Drains a pipe into the shared buffer. Past the cap it keeps reading and
/// discarding, so the child never blocks on a full pipe.
fn drain(mut pipe: impl Read + Send + 'static, sink: Arc<Mutex<Captured>>, done: mpsc::Sender<()>) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        while let Ok(n) = pipe.read(&mut chunk) {
            if n == 0 {
                break;
            }
            let mut captured = sink.lock().unwrap_or_else(|p| p.into_inner());
            let room = OUTPUT_CAP.saturating_sub(captured.bytes.len());
            if n > room {
                captured.truncated = true;
            }
            captured.bytes.extend_from_slice(&chunk[..n.min(room)]);
        }
        let _ = done.send(());
    });
}

/// Watches a harness's results file: each new line means a case finished, so
/// a case that hangs is stopped after its own allowance instead of waiting
/// for the whole run's budget.
pub struct Watch<'a> {
    pub file: &'a Path,
    /// Extra time before the first case (JVM / Node start-up).
    pub startup: Duration,
    pub per_case: Duration,
}

/// Runs `command` until it exits or `timeout` passes; then the whole process
/// group is killed (the student's code may have started children).
pub fn run_process(command: Command, timeout: Duration) -> AppResult<ProcessResult> {
    run_watched(command, timeout, None)
}

/// [`run_process`] that also stops a process whose `watch` file stops growing.
pub fn run_watched(
    command: Command,
    timeout: Duration,
    watch: Option<Watch<'_>>,
) -> AppResult<ProcessResult> {
    run_cancellable(command, timeout, watch, &AtomicBool::new(false))
}

/// [`run_watched`] that kills the process group as soon as `cancel` is set
/// and returns [`AppError::Cancelled`].
pub fn run_cancellable(
    mut command: Command,
    timeout: Duration,
    watch: Option<Watch<'_>>,
    cancel: &AtomicBool,
) -> AppResult<ProcessResult> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    let sink = Arc::new(Mutex::new(Captured::default()));
    let (done_tx, done_rx) = mpsc::channel();
    let mut readers = 0;
    if let Some(out) = child.stdout.take() {
        drain(out, sink.clone(), done_tx.clone());
        readers += 1;
    }
    if let Some(err) = child.stderr.take() {
        drain(err, sink.clone(), done_tx.clone());
        readers += 1;
    }

    let deadline = Instant::now() + timeout;
    let mut stall_deadline = watch
        .as_ref()
        .map(|w| Instant::now() + w.startup + w.per_case);
    let mut watched_len = 0;
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if let Some(w) = &watch {
            let len = fs::metadata(w.file).map(|m| m.len()).unwrap_or(0);
            if len > watched_len {
                watched_len = len;
                stall_deadline = Some(Instant::now() + w.per_case);
            }
        }
        if cancel.load(Ordering::Relaxed) {
            kill_tree(&mut child);
            let _ = child.wait();
            return Err(AppError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline || stall_deadline.is_some_and(|d| now >= d) {
            timed_out = true;
            kill_tree(&mut child);
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(10));
    };

    // A surviving grandchild could keep a pipe open forever: wait a little,
    // then report what was captured.
    let grace = Instant::now() + READER_GRACE;
    for _ in 0..readers {
        let left = grace.saturating_duration_since(Instant::now());
        if done_rx.recv_timeout(left).is_err() {
            break;
        }
    }
    let captured = std::mem::take(&mut *sink.lock().unwrap_or_else(|p| p.into_inner()));
    Ok(ProcessResult {
        exit_code: if timed_out {
            None
        } else {
            status.and_then(|s| s.code())
        },
        timed_out,
        output: String::from_utf8_lossy(&captured.bytes).into_owned(),
        truncated: captured.truncated,
    })
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        if let Ok(pid) = i32::try_from(child.id()) {
            // SAFETY: plain syscall on the process group created in run_process.
            unsafe {
                libc::killpg(pid, libc::SIGKILL);
            }
        }
    }
    let _ = child.kill();
}

/// A value as shown to the student: JSON with a space after list commas.
fn shown(v: &Value) -> String {
    match v {
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(shown).collect();
            format!("[{}]", inner.join(", "))
        }
        other => other.to_string(),
    }
}

/// Turns the harness's protocol lines into one result per selected case.
/// `selected` pairs each case with its 0-based position in `exercise.yaml`;
/// the harness numbers cases by their position in `selected`. When the run
/// was `killed`, the first case without a line was running at the deadline.
pub fn case_results(
    selected: &[(usize, TestCase)],
    returns: &DataType,
    lines: &str,
    killed: bool,
    limit_ms: u64,
    mode: RunMode,
    reveal_hidden: bool,
) -> Vec<CaseResult> {
    let mut outcomes: Vec<Option<Value>> = vec![None; selected.len()];
    for line in lines.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let index = v.get("case").and_then(Value::as_u64).map(|i| i as usize);
        if let Some(slot) = index.and_then(|i| outcomes.get_mut(i)) {
            *slot = Some(v);
        }
    }
    let first_missing = outcomes.iter().position(Option::is_none);

    selected
        .iter()
        .zip(outcomes)
        .enumerate()
        .map(|(i, ((position, case), outcome))| {
            let hidden = mode == RunMode::Submit && !case.visible;
            // Hidden cases keep their details only when revealed (5 failures).
            let conceal = hidden && !reveal_hidden;
            let ms = outcome
                .as_ref()
                .and_then(|o| o.get("ms"))
                .and_then(Value::as_f64);
            let returned = outcome.as_ref().and_then(|o| o.get("value")).cloned();
            let error = outcome
                .as_ref()
                .and_then(|o| o.get("error"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let (status, message) = match (&returned, error) {
                (_, Some(error)) => (CaseStatus::Error, Some(error)),
                (Some(_), None) if ms.is_some_and(|ms| ms > limit_ms as f64) => (
                    CaseStatus::Timeout,
                    Some(format!("Superó el límite de {limit_ms} ms")),
                ),
                (Some(value), None) if values_match(&case.expected, value, returns) => {
                    (CaseStatus::Passed, None)
                }
                (Some(_), None) => (CaseStatus::Failed, None),
                (None, None) if killed && Some(i) == first_missing => (
                    CaseStatus::Timeout,
                    Some(format!("Superó el límite de {limit_ms} ms")),
                ),
                (None, None) => (CaseStatus::NotRun, None),
            };
            CaseResult {
                number: position + 1,
                hidden,
                input: (!conceal)
                    .then(|| case.input.iter().map(shown).collect::<Vec<_>>().join(", ")),
                expected: (!conceal).then(|| shown(&case.expected)),
                actual: if conceal {
                    None
                } else {
                    returned.as_ref().map(shown)
                },
                status,
                message,
                ms,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Running a solution
// ---------------------------------------------------------------------------

/// Java start-up and the Node loader need some time besides the cases. On
/// Windows a fresh process on newly written files starts much slower (the
/// antivirus scans them): 3 s there timed out correct solutions on CI.
const STARTUP_ALLOWANCE_MS: u64 = if cfg!(windows) { 10_000 } else { 3000 };
const COMPILE_TIMEOUT: Duration = Duration::from_secs(30);
/// Margin over a case's limit before its process is stopped; a case that
/// returns within it is still reported as `Timeout` by `case_results`.
const CASE_SLACK_MS: u64 = 250;
const RESULTS_FILE: &str = "results.jsonl";

/// macOS ships `/usr/bin/javac` stubs that only print this without a JDK.
pub fn is_missing_java_runtime(output: &str) -> bool {
    output.contains("Unable to locate a Java Runtime")
}

/// javac output restricted to errors in `Solution.java`. Errors located in
/// the generated runner mean the student's signature differs from the
/// exercise's, which is explained instead of shown.
/// Node runs TypeScript by erasing the types; syntax that needs compiling
/// (`enum`, `namespace`, parameter properties) is rejected.
fn with_typescript_hint(message: String) -> String {
    let unsupported = message.contains("not supported in strip-only mode")
        || message.contains("ERR_UNSUPPORTED_TYPESCRIPT_SYNTAX");
    if unsupported {
        format!(
            "Node ejecuta TypeScript sin compilarlo: `enum` y `namespace` no están permitidos; usa uniones de literales u objetos.\n\n{message}"
        )
    } else {
        message
    }
}

fn java_compile_output(output: &str, function: &FunctionSpec) -> String {
    let mut blocks: Vec<String> = Vec::new();
    for line in output.lines() {
        let starts_block = line.split_once(".java:").is_some_and(|(file, rest)| {
            !file.contains(' ') && rest.starts_with(|c: char| c.is_ascii_digit())
        });
        if starts_block || blocks.is_empty() {
            blocks.push(String::new());
        }
        if let Some(block) = blocks.last_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    // Only errors about calling Solution.<name> mean a different signature;
    // anything else in the runner is shown as javac printed it.
    let signature_error = |b: &&String| {
        [
            "cannot find symbol",
            "cannot be applied",
            "incompatible types",
        ]
        .iter()
        .any(|e| b.contains(e))
    };
    let mentions_runner = blocks
        .iter()
        .filter(|b| b.starts_with(java::RUNNER_FILE))
        .any(|b| signature_error(&b));
    let own: Vec<&String> = blocks
        .iter()
        .filter(|b| b.starts_with("Solution.java"))
        .collect();
    let mut text = String::new();
    if mentions_runner {
        let params: Vec<String> = function
            .parameters
            .iter()
            .filter_map(|p| {
                p.type_name
                    .parse::<DataType>()
                    .ok()
                    .map(|t| format!("{} {}", java_type(&t), p.name))
            })
            .collect();
        let returns = function
            .returns
            .parse::<DataType>()
            .map(|t| java_type(&t))
            .unwrap_or_default();
        text.push_str(&format!(
            "La firma no coincide. Se esperaba en la clase Solution: public static {returns} {}({})\n",
            function.name,
            params.join(", ")
        ));
    }
    if own.is_empty() && !mentions_runner {
        return output.trim_end().to_string();
    }
    for block in own {
        text.push('\n');
        text.push_str(block);
    }
    text.trim().to_string()
}

fn not_run_report(
    selected: &[(usize, TestCase)],
    returns: &DataType,
    mode: RunMode,
    lang: Language,
    compile_output: String,
    started: Instant,
) -> RunReport {
    let cases = case_results(selected, returns, "", false, 0, mode, false);
    RunReport {
        mode,
        language: lang,
        outcome: Outcome::CompileError,
        compile_output: Some(compile_output),
        total: cases.len(),
        passed: 0,
        score: (mode == RunMode::Submit).then_some(0),
        cases,
        duration_ms: started.elapsed().as_millis() as u64,
        output: String::new(),
        output_truncated: false,
        revealed: false,
        progress_error: None,
    }
}

/// Which program the harness exercises: the student's solution or the AI's
/// reference (same static method, different class / module).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Solution,
    Reference,
}

impl Role {
    fn file(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Role::Solution, _) => lang.solution_file(),
            (Role::Reference, Language::Java) => "Reference.java",
            (Role::Reference, Language::Typescript) => "reference.ts",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Role::Solution => "Solution",
            Role::Reference => "Reference",
        }
    }
}

/// Why the harness could not run the cases at all.
pub enum NotRun {
    CompileTimeout,
    /// Raw javac output.
    Compile(String),
    /// The module failed to load or lacks the function (raw message).
    Load(String),
}

pub enum Harness {
    NotRun(NotRun),
    Ran {
        /// The results file: one JSON line per finished case.
        lines: String,
        process: ProcessResult,
    },
}

/// Runs `inputs_json` (an array of argument lists, `count` entries) against
/// `code` in a fresh temp dir: writes the harness, compiles (Java) and runs
/// under the watchdog. Shared by solutions (`run`) and references (`evaluate`).
#[allow(clippy::too_many_arguments)]
pub fn run_harness(
    function: &FunctionSpec,
    lang: Language,
    role: Role,
    code: &str,
    inputs_json: &str,
    count: usize,
    limit_ms: u64,
    overrides: &ToolOverrides,
    cancel: &AtomicBool,
) -> AppResult<Harness> {
    let file = role.file(lang);
    let run_timeout =
        Duration::from_millis(limit_ms.saturating_mul(count as u64) + STARTUP_ALLOWANCE_MS);

    let work = tempfile::tempdir()?;
    let dir = work.path();
    let results = dir.join(RESULTS_FILE);
    fs::write(dir.join(file), code)?;
    fs::write(dir.join(CASES_FILE), inputs_json)?;

    let mut command = match lang {
        Language::Java => {
            let javac = resolve(Tool::Javac, overrides)?;
            let java_bin = resolve(Tool::Java, overrides)?;
            fs::write(
                dir.join(java::RUNNER_FILE),
                java::runner_source_for(function, role.class())?,
            )?;
            let mut compile = Command::new(javac);
            compile
                .args(["-encoding", "UTF-8", "-d", "."])
                .arg(file)
                .arg(java::RUNNER_FILE)
                .current_dir(dir);
            let compiled = run_process(compile, COMPILE_TIMEOUT)?;
            if is_missing_java_runtime(&compiled.output) {
                return Err(AppError::Validation(missing_message(Tool::Javac)));
            }
            if compiled.timed_out {
                return Ok(Harness::NotRun(NotRun::CompileTimeout));
            }
            if compiled.exit_code != Some(0) {
                return Ok(Harness::NotRun(NotRun::Compile(compiled.output)));
            }
            let mut command = Command::new(java_bin);
            command.args([
                "-Dfile.encoding=UTF-8",
                "-Dstdout.encoding=UTF-8",
                "-Dstderr.encoding=UTF-8",
                "-Xss8m",
                "-cp",
                ".",
                "CodeArenaRunner",
            ]);
            // The results file is appended below; the cases file goes after it.
            command
        }
        Language::Typescript => {
            let node = resolve(Tool::Node, overrides)?;
            check_node(&node)?;
            fs::write(
                dir.join(typescript::RUNNER_FILE),
                typescript::runner_source_for(&function.name, file),
            )?;
            fs::write(dir.join(typescript::PACKAGE_FILE), typescript::PACKAGE_JSON)?;
            let mut command = Command::new(node);
            command.args([
                "--disable-warning=ExperimentalWarning",
                typescript::RUNNER_FILE,
            ]);
            command
        }
    };
    command.arg(&results).current_dir(dir);
    if lang == Language::Java {
        command.arg(CASES_FILE);
    }
    let watch = Watch {
        file: &results,
        startup: Duration::from_millis(STARTUP_ALLOWANCE_MS),
        per_case: Duration::from_millis(limit_ms + CASE_SLACK_MS),
    };
    let process = run_cancellable(command, run_timeout, Some(watch), cancel)?;
    let lines = fs::read_to_string(&results).unwrap_or_default();

    let load_error = lines
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find_map(|v| {
            v.get("load_error")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    if let Some(message) = load_error {
        return Ok(Harness::NotRun(NotRun::Load(message)));
    }
    Ok(Harness::Ran { lines, process })
}

/// Compiles (Java) and runs the solution of exercise `id` against its cases.
/// With `reveal_hidden`, hidden cases of a submission include their details.
pub fn run(
    folder: &Path,
    id: &str,
    lang: Language,
    mode: RunMode,
    reveal_hidden: bool,
    overrides: &ToolOverrides,
    cancel: &AtomicBool,
) -> AppResult<RunReport> {
    let started = Instant::now();
    let exercise = load(folder, id)?;
    if exercise.cases.is_empty() {
        return Err(AppError::Validation(
            "Este ejercicio no tiene casos de prueba".to_string(),
        ));
    }
    let selected: Vec<(usize, TestCase)> = exercise
        .cases
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, c)| mode == RunMode::Submit || c.visible)
        .collect();
    if selected.is_empty() {
        return Err(AppError::Validation(
            "Este ejercicio no tiene casos visibles; usa Enviar".to_string(),
        ));
    }
    let file = lang.solution_file();
    let solution = exercise_dir(folder, id)?.join(file);
    if !solution.is_file() {
        return Err(AppError::Validation(format!(
            "Todavía no hay solución en {file}"
        )));
    }
    let code = read_text(&solution).map_err(|p| AppError::Validation(format!("{file}: {p}")))?;
    let returns: DataType = exercise
        .function
        .returns
        .parse()
        .map_err(AppError::Validation)?;
    let limit_ms = exercise.time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS);
    let cases: Vec<TestCase> = selected.iter().map(|(_, c)| c.clone()).collect();
    let (lines, process) = match run_harness(
        &exercise.function,
        lang,
        Role::Solution,
        &code,
        &cases_json(&cases),
        cases.len(),
        limit_ms,
        overrides,
        cancel,
    )? {
        Harness::Ran { lines, process } => (lines, process),
        Harness::NotRun(reason) => {
            let message = match reason {
                NotRun::CompileTimeout => "La compilación tardó demasiado.".to_string(),
                NotRun::Compile(output) => java_compile_output(&output, &exercise.function),
                NotRun::Load(message) => with_typescript_hint(message),
            };
            return Ok(not_run_report(
                &selected, &returns, mode, lang, message, started,
            ));
        }
    };

    let mut results = case_results(
        &selected,
        &returns,
        &lines,
        process.timed_out,
        limit_ms,
        mode,
        reveal_hidden,
    );
    // The program ended on its own before every case ran (out of memory,
    // System.exit, process.exit…): say so on the first case it never finished.
    if !process.timed_out {
        if let Some(case) = results.iter_mut().find(|c| c.status == CaseStatus::NotRun) {
            case.status = CaseStatus::Error;
            case.message = Some(match process.exit_code {
                Some(0) => "El programa terminó antes de completar los casos. ¿Llamas a System.exit o process.exit?".to_string(),
                Some(code) => format!("El programa terminó inesperadamente (código {code})"),
                None => "El programa terminó inesperadamente".to_string(),
            });
        }
    }
    let passed = results
        .iter()
        .filter(|c| c.status == CaseStatus::Passed)
        .count();
    let total = results.len();
    Ok(RunReport {
        mode,
        language: lang,
        outcome: if process.timed_out {
            Outcome::TimedOut
        } else {
            Outcome::Completed
        },
        compile_output: None,
        cases: results,
        passed,
        total,
        score: (mode == RunMode::Submit).then(|| score(passed, total)),
        duration_ms: started.elapsed().as_millis() as u64,
        output: process.output,
        output_truncated: process.truncated,
        revealed: reveal_hidden
            && mode == RunMode::Submit
            && selected.iter().any(|(_, c)| !c.visible),
        progress_error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[cfg(unix)]
    use std::time::Duration;

    #[cfg(unix)]
    fn sh(script: &str) -> Command {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", script]);
        c
    }

    #[cfg(unix)]
    #[test]
    fn process_output_is_captured_with_exit_status() {
        let r = run_process(
            sh("echo hola; echo error >&2; exit 3"),
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(!r.timed_out);
        assert_eq!(r.exit_code, Some(3));
        assert!(r.output.contains("hola") && r.output.contains("error"));
        assert!(!r.truncated);
    }

    #[cfg(unix)]
    #[test]
    fn slow_process_is_killed_at_the_deadline() {
        let start = std::time::Instant::now();
        let r = run_process(sh("sleep 30"), Duration::from_millis(300)).unwrap();
        assert!(r.timed_out);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn huge_output_is_capped_without_blocking_the_child() {
        // 5 MB on stdout: the child must not block on a full pipe.
        let r = run_process(
            sh("head -c 5000000 /dev/zero | tr '\\0' 'x'; echo fin >&2"),
            Duration::from_secs(10),
        )
        .unwrap();
        assert!(!r.timed_out);
        assert!(r.truncated);
        assert!(r.output.len() <= OUTPUT_CAP);
    }

    #[cfg(unix)]
    #[test]
    fn cancelled_run_stops_at_once() {
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let start = std::time::Instant::now();
        let r = run_cancellable(sh("sleep 30"), Duration::from_secs(60), None, &cancel);
        assert!(
            matches!(r, Err(AppError::Cancelled)),
            "{:?}",
            r.map(|p| p.output)
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
    }

    #[cfg(unix)]
    #[test]
    fn stalled_process_is_killed_after_its_own_allowance() {
        // One result line, then a hang: the watchdog must not wait for the
        // whole-run budget (60 s here).
        let dir = tempfile::tempdir().unwrap();
        let results = dir.path().join("r.jsonl");
        let script = format!("echo x >> '{}'; sleep 30", results.display());
        let start = std::time::Instant::now();
        let watch = Watch {
            file: &results,
            startup: Duration::from_millis(500),
            per_case: Duration::from_millis(300),
        };
        let r = run_watched(sh(&script), Duration::from_secs(60), Some(watch)).unwrap();
        assert!(r.timed_out);
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn values_are_shown_with_spaces() {
        assert_eq!(shown(&json!([[1, 2], [3]])), "[[1, 2], [3]]");
        assert_eq!(shown(&json!(["a", "b\"c"])), r#"["a", "b\"c"]"#);
        assert_eq!(shown(&json!(1.5)), "1.5");
        assert_eq!(shown(&json!([])), "[]");
    }

    #[test]
    fn compile_output_has_no_leading_blank_line() {
        let f = crate::exercises::model::FunctionSpec {
            name: "f".into(),
            parameters: vec![],
            returns: "int".into(),
        };
        let out =
            "Solution.java:3: error: ';' expected\n        return 1\n                ^\n1 error\n";
        let text = java_compile_output(out, &f);
        assert!(text.starts_with("Solution.java:3"), "{text:?}");
    }

    #[test]
    fn only_signature_errors_get_the_signature_hint() {
        let f = crate::exercises::model::FunctionSpec {
            name: "f".into(),
            parameters: vec![],
            returns: "int".into(),
        };
        let other = "CodeArenaRunner.java:12: error: code too large\n    static Object x() {\n                  ^\n1 error\n";
        assert_eq!(java_compile_output(other, &f), other.trim());
        let symbol = "CodeArenaRunner.java:20: error: cannot find symbol\n        return Solution.f();\n                       ^\n1 error\n";
        assert!(java_compile_output(symbol, &f).starts_with("La firma no coincide"));
    }

    fn cases() -> Vec<TestCase> {
        (0..3)
            .map(|i| TestCase {
                input: vec![json!(i)],
                expected: json!(i * 10),
                visible: i < 2,
            })
            .collect()
    }

    fn selected() -> Vec<(usize, TestCase)> {
        cases().into_iter().enumerate().collect()
    }

    #[test]
    fn parses_protocol_lines_into_case_results() {
        let lines = "{\"case\":0,\"value\":0,\"ms\":1.5}\n{\"case\":1,\"value\":7,\"ms\":2}\n{\"case\":2,\"error\":\"RuntimeException: x\",\"ms\":0.1}\n";
        let r = case_results(
            &selected(),
            &"int".parse().unwrap(),
            lines,
            false,
            2000,
            RunMode::Submit,
            false,
        );
        assert_eq!(r[0].status, CaseStatus::Passed);
        assert_eq!(r[0].input.as_deref(), Some("0"));
        assert_eq!(r[1].status, CaseStatus::Failed);
        assert_eq!(r[1].actual.as_deref(), Some("7"));
        assert_eq!(r[1].expected.as_deref(), Some("10"));
        assert_eq!(r[2].status, CaseStatus::Error);
        assert_eq!(r[2].message.as_deref(), Some("RuntimeException: x"));
        // Case 3 is hidden: nothing of it reaches the interface.
        assert!(
            r[2].hidden && r[2].input.is_none() && r[2].expected.is_none() && r[2].actual.is_none()
        );
        assert_eq!(r.iter().map(|c| c.number).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn after_a_kill_the_running_case_times_out_and_the_rest_are_not_run() {
        let lines = "{\"case\":0,\"value\":0,\"ms\":1}\n";
        let r = case_results(
            &selected(),
            &"int".parse().unwrap(),
            lines,
            true,
            300,
            RunMode::Submit,
            false,
        );
        assert_eq!(r[0].status, CaseStatus::Passed);
        assert_eq!(r[1].status, CaseStatus::Timeout);
        assert_eq!(r[1].message.as_deref(), Some("Superó el límite de 300 ms"));
        assert_eq!(r[2].status, CaseStatus::NotRun);
    }

    #[test]
    fn correct_but_slow_case_is_a_timeout() {
        let lines = "{\"case\":0,\"value\":0,\"ms\":2500}\n";
        let one = vec![(0, cases().remove(0))];
        let r = case_results(
            &one,
            &"int".parse().unwrap(),
            lines,
            false,
            2000,
            RunMode::Run,
            false,
        );
        assert_eq!(r[0].status, CaseStatus::Timeout);
    }

    #[test]
    fn hidden_cases_keep_details_in_run_mode_never_happens() {
        // Run mode only ever receives visible cases; hidden stays false there.
        let visible: Vec<_> = selected().into_iter().filter(|(_, c)| c.visible).collect();
        let r = case_results(
            &visible,
            &"int".parse().unwrap(),
            "",
            false,
            2000,
            RunMode::Run,
            false,
        );
        assert!(r.iter().all(|c| !c.hidden && c.input.is_some()));
        assert!(r.iter().all(|c| c.status == CaseStatus::NotRun));
    }
}

#[cfg(test)]
mod run_tests {
    use super::*;
    use crate::exercises::loading::EXERCISE_FILE;
    use crate::exercises::templates::Language;
    use std::fs;
    use std::path::Path;

    /// Exercise `f(n: int): int` returning `n * 2`, three cases (third hidden).
    const DOUBLE: &str = r#"version: 1
title: Doble
topic: Prueba
difficulty: easy
statement: x
function:
  name: f
  parameters:
    - { name: n, type: int }
  returns: int
time_limit_ms: 1000
cases:
  - { input: [1], expected: 2, visible: true }
  - { input: [2], expected: 4, visible: true }
  - { input: [3], expected: 6 }
"#;

    /// Real-toolchain tests run one at a time: in parallel on a small CI
    /// machine, JVM and Node start-ups exceed their time allowance. The
    /// returned guard keeps the others waiting; `None` means skip.
    fn tools_available() -> Option<std::sync::MutexGuard<'static, ()>> {
        static TOOLCHAIN: Mutex<()> = Mutex::new(());
        let ok = ["javac", "java", "node"]
            .iter()
            .all(|t| crate::execution::tool_for_tests(t).is_some());
        // On CI the toolchains are installed: a skip would hide every
        // execution test, so it fails instead.
        assert!(
            ok || std::env::var_os("CI").is_none(),
            "javac/java/node must be on PATH on CI"
        );
        if !ok {
            eprintln!("javac/java/node not found, skipping");
        }
        ok.then(|| TOOLCHAIN.lock().unwrap_or_else(|p| p.into_inner()))
    }

    fn exercise(yaml: &str, solutions: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("e");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(EXERCISE_FILE), yaml).unwrap();
        for (file, code) in solutions {
            fs::write(folder.join(file), code).unwrap();
        }
        dir
    }

    fn java_f(body: &str) -> String {
        format!("public class Solution {{\n    public static int f(int n) {{\n        {body}\n    }}\n}}\n")
    }

    fn ts_f(body: &str) -> String {
        format!("export function f(n: number): number {{\n  {body}\n}}\n")
    }

    fn submit(dir: &Path, lang: Language) -> RunReport {
        run(
            dir,
            "e",
            lang,
            RunMode::Submit,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap()
    }

    #[test]
    fn java_passing_solution_scores_100() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("Solution.java", &java_f("return n * 2;"))]);
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.outcome, Outcome::Completed, "{:?}", r.compile_output);
        assert_eq!((r.passed, r.total, r.score), (3, 3, Some(100)));
    }

    #[test]
    fn ts_passing_solution_scores_100() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("return n * 2"))]);
        let r = submit(d.path(), Language::Typescript);
        assert_eq!((r.passed, r.total, r.score), (3, 3, Some(100)));
    }

    #[test]
    fn wrong_answer_is_failed_with_actual_value() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("Solution.java", &java_f("return n + 1;"))]);
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.cases[0].status, CaseStatus::Passed);
        assert_eq!(r.cases[1].status, CaseStatus::Failed);
        assert_eq!(r.cases[1].actual.as_deref(), Some("3"));
        assert_eq!(r.score, Some(33));
    }

    #[test]
    fn exception_is_an_error_with_message() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(
            DOUBLE,
            &[(
                "solution.ts",
                &ts_f("if (n === 2) throw new Error('mal'); return n * 2"),
            )],
        );
        let r = submit(d.path(), Language::Typescript);
        assert_eq!(r.cases[1].status, CaseStatus::Error, "{r:?}");
        assert_eq!(r.cases[1].message.as_deref(), Some("Error: mal"));
        assert_eq!(r.cases[2].status, CaseStatus::Passed);
    }

    #[test]
    fn infinite_loop_times_out_and_later_cases_are_not_run() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let yaml = DOUBLE.replace("time_limit_ms: 1000", "time_limit_ms: 300");
        let d = exercise(
            &yaml,
            &[("Solution.java", &java_f("while (n == 2) {} return n * 2;"))],
        );
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.outcome, Outcome::TimedOut);
        let statuses: Vec<_> = r.cases.iter().map(|c| c.status).collect();
        assert_eq!(
            statuses,
            [CaseStatus::Passed, CaseStatus::Timeout, CaseStatus::NotRun]
        );
    }

    #[test]
    fn stack_overflow_is_an_error_not_a_crash() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("Solution.java", &java_f("return f(n);"))]);
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.cases[0].status, CaseStatus::Error);
        assert_eq!(r.cases[0].message.as_deref(), Some("StackOverflowError"));
    }

    #[test]
    fn huge_output_is_truncated() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let body = "process.stdout.write('x'.repeat(5_000_000)); return n * 2";
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f(body))]);
        let r = submit(d.path(), Language::Typescript);
        assert!(r.output_truncated);
        assert!(r.output.len() <= OUTPUT_CAP);
        assert_eq!(r.passed, 3);
    }

    #[test]
    fn signature_mismatch_explains_expected_signature() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let wrong = "public class Solution {\n    public static int g(int n) { return n; }\n}\n";
        let d = exercise(DOUBLE, &[("Solution.java", wrong)]);
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.outcome, Outcome::CompileError);
        let out = r.compile_output.unwrap();
        assert!(
            out.starts_with("La firma no coincide. Se esperaba en la clase Solution: public static int f(int n)"),
            "{out}"
        );
        assert!(!out.contains("CodeArenaRunner"), "{out}");
    }

    #[test]
    fn java_syntax_error_is_a_compile_error() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(
            DOUBLE,
            &[("Solution.java", "public class Solution { int f( }\n")],
        );
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.outcome, Outcome::CompileError);
        assert!(r.compile_output.unwrap().contains("Solution.java:1"));
        assert!(r.cases.iter().all(|c| c.status == CaseStatus::NotRun));
    }

    #[test]
    fn ts_syntax_error_is_a_compile_error() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", "export function f( {\n")]);
        let r = submit(d.path(), Language::Typescript);
        assert_eq!(r.outcome, Outcome::CompileError);
        assert!(r.compile_output.is_some());
    }

    #[test]
    fn run_mode_uses_only_visible_cases() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("return n * 2"))]);
        let r = run(
            d.path(),
            "e",
            Language::Typescript,
            RunMode::Run,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(r.total, 2);
        assert_eq!(r.score, None);
        assert_eq!(r.cases.iter().map(|c| c.number).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn submit_hides_hidden_case_details() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("return 0"))]);
        let r = submit(d.path(), Language::Typescript);
        let hidden = &r.cases[2];
        assert!(hidden.hidden);
        assert_eq!(
            (
                hidden.input.as_ref(),
                hidden.expected.as_ref(),
                hidden.actual.as_ref()
            ),
            (None, None, None)
        );
        assert_eq!(hidden.status, CaseStatus::Failed);
    }

    #[test]
    fn strings_round_trip_in_both_languages() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let yaml = r#"version: 1
title: Eco
topic: Prueba
difficulty: easy
statement: x
function:
  name: eco
  parameters:
    - { name: s, type: string }
  returns: string
cases:
  - { input: ["a\"b\\c\nñ\t«»"], expected: "a\"b\\c\nñ\t«»", visible: true }
"#;
        let java =
            "public class Solution {\n    public static String eco(String s) { return s; }\n}\n";
        let ts = "export function eco(s: string): string { return s }\n";
        let d = exercise(yaml, &[("Solution.java", java), ("solution.ts", ts)]);
        for lang in [Language::Java, Language::Typescript] {
            let r = submit(d.path(), lang);
            assert_eq!(
                r.cases[0].status,
                CaseStatus::Passed,
                "{lang:?}: {:?} {:?}",
                r.cases[0],
                r.compile_output
            );
        }
    }

    #[test]
    fn large_cases_run_in_java() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        // 10 000 ints and a 70 000-char string: far beyond a JVM method's
        // 64 KB of code if the inputs were Java literals.
        let nums: Vec<i64> = (1..=10_000).collect();
        let text = "ñ".repeat(70_000);
        let yaml = format!(
            "version: 1\ntitle: Grande\ntopic: Prueba\ndifficulty: easy\nstatement: x\nfunction:\n  name: f\n  parameters:\n    - {{ name: xs, type: \"int[]\" }}\n    - {{ name: s, type: string }}\n  returns: long\ncases:\n  - {{ input: [{}, \"{}\"], expected: {}, visible: true }}\n",
            serde_json::to_string(&nums).unwrap(),
            text,
            50_005_000i64 + 70_000
        );
        let java = "public class Solution {\n    public static long f(int[] xs, String s) {\n        long t = s.length();\n        for (int x : xs) t += x;\n        return t;\n    }\n}\n";
        let d = exercise(&yaml, &[("Solution.java", java)]);
        let r = submit(d.path(), Language::Java);
        assert_eq!(r.outcome, Outcome::Completed, "{:?}", r.compile_output);
        assert_eq!(r.cases[0].status, CaseStatus::Passed, "{:?}", r.cases[0]);
    }

    #[test]
    fn typescript_enum_gets_a_hint() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let code = format!("enum Color {{ Rojo }}\n{}", ts_f("return n * 2"));
        let d = exercise(DOUBLE, &[("solution.ts", &code)]);
        let r = submit(d.path(), Language::Typescript);
        assert_eq!(r.outcome, Outcome::CompileError);
        let out = r.compile_output.unwrap_or_default();
        assert!(
            out.contains("`enum` y `namespace` no están permitidos"),
            "{out}"
        );
    }

    #[test]
    fn exit_zero_mid_run_is_explained() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("process.exit(0)"))]);
        let r = run(
            d.path(),
            "e",
            Language::Typescript,
            RunMode::Run,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        let first = &r.cases[0];
        assert_eq!(first.status, CaseStatus::Error, "{first:?}");
        let message = first.message.as_deref().unwrap_or("");
        assert!(message.contains("process.exit"), "{message}");
    }

    #[test]
    fn hidden_cases_stay_hidden_before_five_failures() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("return 0"))]);
        let r = run(
            d.path(),
            "e",
            Language::Typescript,
            RunMode::Submit,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(!r.revealed);
        assert!(r.cases[2].hidden && r.cases[2].input.is_none());
    }

    #[test]
    fn hidden_cases_are_revealed_when_asked() {
        let Some(_toolchain) = tools_available() else {
            return;
        };
        let d = exercise(DOUBLE, &[("solution.ts", &ts_f("return 0"))]);
        let r = run(
            d.path(),
            "e",
            Language::Typescript,
            RunMode::Submit,
            true,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(r.revealed);
        let hidden = &r.cases[2];
        assert!(hidden.hidden, "still marked as a hidden case");
        assert_eq!(hidden.input.as_deref(), Some("3"));
        assert_eq!(hidden.expected.as_deref(), Some("6"));
        assert_eq!(hidden.actual.as_deref(), Some("0"));
    }

    #[test]
    fn missing_solution_and_cases_are_reported() {
        let d = exercise(DOUBLE, &[]);
        let Err(crate::error::AppError::Validation(m)) = run(
            d.path(),
            "e",
            Language::Java,
            RunMode::Run,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        ) else {
            panic!("expected Validation");
        };
        assert_eq!(m, "Todavía no hay solución en Solution.java");
        let no_cases = DOUBLE.split("cases:").next().unwrap().to_string();
        let d = exercise(&no_cases, &[("solution.ts", "")]);
        let Err(crate::error::AppError::Validation(m)) = run(
            d.path(),
            "e",
            Language::Typescript,
            RunMode::Submit,
            false,
            &ToolOverrides::default(),
            &AtomicBool::new(false),
        ) else {
            panic!("expected Validation");
        };
        assert_eq!(m, "Este ejercicio no tiene casos de prueba");
    }

    #[test]
    fn missing_tool_is_reported() {
        assert!(is_missing_java_runtime(
            "The operation couldn’t be completed. Unable to locate a Java Runtime."
        ));
        assert!(!is_missing_java_runtime(
            "Solution.java:1: error: ';' expected"
        ));
    }
}
