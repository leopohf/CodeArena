//! Detecting `javac`/`java` and `node`, with their versions.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::execution::runner::{run_process, ProcessResult};
use crate::execution::tools::{
    node_runs_typescript, parse_node_version, resolve, Tool, ToolOverrides,
};

const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
pub const JAVA_REQUIRED: u32 = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolState {
    Ok,
    Missing,
    Outdated,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatus {
    pub state: ToolState,
    pub path: Option<String>,
    pub version: Option<String>,
    pub required: String,
    /// Spanish, for the student.
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentStatus {
    pub java: ToolStatus,
    pub node: ToolStatus,
}

/// Major version from `javac -version`: `javac 21.0.2` → 21, `javac 1.8.0` → 8.
pub fn parse_javac_version(output: &str) -> Option<u32> {
    let line = output
        .lines()
        .find_map(|l| l.trim().strip_prefix("javac "))?;
    let mut parts = line.trim().split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

/// `found` is the tool's path and its version output, or why it is missing.
pub fn tool_status_java(found: Result<(PathBuf, String), String>) -> ToolStatus {
    let required = JAVA_REQUIRED.to_string();
    // macOS ships a `/usr/bin/javac` stub that only says "Unable to locate a
    // Java Runtime": no readable version means there is no JDK.
    let found = found.and_then(|(path, output)| match parse_javac_version(&output) {
        Some(_) => Ok((path, output)),
        None => Err("no version".to_string()),
    });
    let Ok((path, output)) = found else {
        return ToolStatus {
            state: ToolState::Missing,
            path: None,
            version: None,
            required,
            message: format!(
                "No se encontró un JDK (se necesita Java {JAVA_REQUIRED} o superior)."
            ),
        };
    };
    let version = parse_javac_version(&output);
    let (state, message) = match version {
        Some(v) if v >= JAVA_REQUIRED => (ToolState::Ok, "Listo".to_string()),
        Some(v) => (
            ToolState::Outdated,
            format!("Java {v} es antiguo: se necesita {JAVA_REQUIRED} o superior."),
        ),
        // Unparseable output was turned into "missing" above.
        None => (ToolState::Missing, String::new()),
    };
    ToolStatus {
        state,
        path: Some(path.display().to_string()),
        version: version.map(|v| v.to_string()),
        required,
        message,
    }
}

pub fn tool_status_node(found: Result<(PathBuf, String), String>) -> ToolStatus {
    let required = "22.18".to_string();
    let Ok((path, output)) = found else {
        return ToolStatus {
            state: ToolState::Missing,
            path: None,
            version: None,
            required,
            message: "No se encontró Node.js (se necesita 22.18 o superior).".to_string(),
        };
    };
    let version = parse_node_version(&output);
    let shown = version.map(|(a, b, c)| format!("{a}.{b}.{c}"));
    let (state, message) = match version {
        Some(v) if node_runs_typescript(v) => (ToolState::Ok, "Listo".to_string()),
        _ => (
            ToolState::Outdated,
            format!(
                "Node.js {} es antiguo: se necesita 22.18 o superior.",
                shown.as_deref().unwrap_or(output.trim())
            ),
        ),
    };
    ToolStatus {
        state,
        path: Some(path.display().to_string()),
        version: shown,
        required,
        message,
    }
}

/// `ETXTBSY`: the file is still open for writing somewhere (a tool being
/// installed, or a forked process that has not exec'd yet). It passes.
const TEXT_FILE_BUSY: i32 = 26;

fn run_version(path: &Path, flag: &str) -> AppResult<ProcessResult> {
    let mut attempt = 0;
    loop {
        let mut command = Command::new(path);
        command.arg(flag);
        match run_process(command, VERSION_TIMEOUT) {
            Err(AppError::Io(e)) if e.raw_os_error() == Some(TEXT_FILE_BUSY) && attempt < 3 => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Path of `tool` and the output of `tool <flag>`.
fn version_of(
    tool: Tool,
    flag: &str,
    overrides: &ToolOverrides,
) -> Result<(PathBuf, String), String> {
    let path = resolve(tool, overrides).map_err(|e| e.to_string())?;
    let result = run_version(&path, flag).map_err(|e| e.to_string())?;
    if result.timed_out {
        return Err(format!("{} no respondió", tool.command()));
    }
    if result.exit_code != Some(0) {
        return Err(format!("{} no se pudo ejecutar", tool.command()));
    }
    Ok((path, result.output))
}

/// Status of both toolchains. A `javac` without `java` cannot run solutions,
/// so it counts as missing.
pub fn detect(overrides: &ToolOverrides) -> EnvironmentStatus {
    let javac = version_of(Tool::Javac, "-version", overrides);
    let java = javac.and_then(|found| {
        resolve(Tool::Java, overrides)
            .map(|_| found)
            .map_err(|e| e.to_string())
    });
    EnvironmentStatus {
        java: tool_status_java(java),
        node: tool_status_node(version_of(Tool::Node, "--version", overrides)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::{fs, path::Path};

    #[cfg(unix)]
    use crate::execution::tools::ToolOverrides;

    #[test]
    fn parses_javac_versions() {
        assert_eq!(parse_javac_version("javac 21.0.2\n"), Some(21));
        assert_eq!(
            parse_javac_version("Picked up _JAVA_OPTIONS\njavac 17"),
            Some(17)
        );
        assert_eq!(parse_javac_version("javac 1.8.0_391"), Some(8));
        assert_eq!(parse_javac_version("command not found"), None);
        assert_eq!(parse_javac_version("javac x.y"), None);
    }

    #[test]
    fn ready_java_is_ok() {
        let s = tool_status_java(Ok((PathBuf::from("/jdk/bin/javac"), "javac 21.0.2".into())));
        assert_eq!(s.state, ToolState::Ok);
        assert_eq!(s.version.as_deref(), Some("21"));
        assert_eq!(s.path.as_deref(), Some("/jdk/bin/javac"));
        assert_eq!(s.message, "Listo");
    }

    #[test]
    fn old_java_is_outdated() {
        let s = tool_status_java(Ok((PathBuf::from("/j/javac"), "javac 1.8.0_391".into())));
        assert_eq!(s.state, ToolState::Outdated);
        assert_eq!(s.required, "17");
        assert!(s.message.contains("Java 8"), "{}", s.message);
    }

    #[test]
    fn jre_without_javac_is_missing() {
        let s = tool_status_java(Err("no javac".into()));
        assert_eq!(s.state, ToolState::Missing);
        assert!(s.message.contains("JDK"), "{}", s.message);
        assert_eq!(s.path, None);
    }

    #[test]
    fn macos_javac_stub_without_jdk_is_missing() {
        let s = tool_status_java(Ok((
            PathBuf::from("/usr/bin/javac"),
            "The operation couldn’t be completed. Unable to locate a Java Runtime.".into(),
        )));
        assert_eq!(s.state, ToolState::Missing);
        assert!(s.message.contains("JDK"), "{}", s.message);
    }

    #[cfg(unix)]
    #[test]
    fn javac_failing_to_run_is_missing() {
        let jdk = tempfile::tempdir().unwrap();
        let bin = jdk.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        stub(&bin, "java", "");
        let javac = bin.join("javac");
        fs::write(&javac, "#!/bin/sh\necho 'javac 21.0.2' >&2\nexit 1\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&javac, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let status = detect(&ToolOverrides {
            java_home: Some(jdk.path().to_path_buf()),
            node_path: None,
        });
        assert_eq!(status.java.state, ToolState::Missing);
    }

    #[test]
    fn detects_outdated_node() {
        let s = tool_status_node(Ok((PathBuf::from("/n/node"), "v20.11.0\n".into())));
        assert_eq!(s.state, ToolState::Outdated);
        assert_eq!(s.required, "22.18");
        assert_eq!(s.version.as_deref(), Some("20.11.0"));
        assert!(s.message.contains("22.18"), "{}", s.message);
    }

    #[test]
    fn node_23_5_is_outdated_23_6_ok() {
        let at = |v: &str| tool_status_node(Ok((PathBuf::from("/n/node"), v.into()))).state;
        assert_eq!(at("v23.5.0"), ToolState::Outdated);
        assert_eq!(at("v23.6.0"), ToolState::Ok);
        assert_eq!(at("v22.18.0"), ToolState::Ok);
        assert_eq!(at("garbage"), ToolState::Outdated);
    }

    #[cfg(unix)]
    fn stub(dir: &Path, name: &str, output: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let file = dir.join(name);
        fs::write(&file, format!("#!/bin/sh\necho '{output}' >&2\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    #[cfg(unix)]
    #[test]
    fn status_uses_overrides_first() {
        let jdk = tempfile::tempdir().unwrap();
        let bin = jdk.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        stub(&bin, "javac", "javac 11.0.1");
        stub(&bin, "java", "openjdk 11");
        let n = tempfile::tempdir().unwrap();
        // node prints its version on stdout.
        let node = n.path().join("node");
        fs::write(&node, "#!/bin/sh\necho v24.1.0\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let status = detect(&ToolOverrides {
            java_home: Some(jdk.path().to_path_buf()),
            node_path: Some(node),
        });
        assert_eq!(status.java.state, ToolState::Outdated);
        assert_eq!(status.java.version.as_deref(), Some("11"));
        assert_eq!(status.node.state, ToolState::Ok);
        assert_eq!(status.node.version.as_deref(), Some("24.1.0"));
    }

    #[cfg(unix)]
    #[test]
    fn javac_without_java_is_missing() {
        let jdk = tempfile::tempdir().unwrap();
        let bin = jdk.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        stub(&bin, "javac", "javac 21.0.2");
        let status = detect(&ToolOverrides {
            java_home: Some(jdk.path().to_path_buf()),
            node_path: None,
        });
        assert_eq!(status.java.state, ToolState::Missing);
    }
}
