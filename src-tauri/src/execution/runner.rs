//! Compiling and running a harness under time limits with capped output.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::compare::values_match;
use super::report::{CaseResult, CaseStatus, RunMode};
use crate::error::AppResult;
use crate::exercises::model::TestCase;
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

/// Runs `command` until it exits or `timeout` passes; then the whole process
/// group is killed (the student's code may have started children).
pub fn run_process(mut command: Command, timeout: Duration) -> AppResult<ProcessResult> {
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
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if Instant::now() >= deadline {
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

/// Compact JSON of a value as shown to the student.
fn shown(v: &Value) -> String {
    v.to_string()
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
                input: (!hidden)
                    .then(|| case.input.iter().map(shown).collect::<Vec<_>>().join(", ")),
                expected: (!hidden).then(|| shown(&case.expected)),
                actual: if hidden {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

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
        );
        assert_eq!(r[0].status, CaseStatus::Passed);
        assert_eq!(r[0].input.as_deref(), Some("0"));
        assert_eq!(r[1].status, CaseStatus::Failed);
        assert_eq!(r[1].actual.as_deref(), Some("7"));
        assert_eq!(r[1].expected.as_deref(), Some("10"));
        assert_eq!(r[2].status, CaseStatus::Error);
        assert_eq!(r[2].message.as_deref(), Some("RuntimeException: x"));
        // Case 3 is hidden: nothing of it reaches the frontend.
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
        );
        assert!(r.iter().all(|c| !c.hidden && c.input.is_some()));
        assert!(r.iter().all(|c| c.status == CaseStatus::NotRun));
    }
}
