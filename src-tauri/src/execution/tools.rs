//! Resolving javac, java and node, also when the app was not started from a shell.
//!
//! A GUI app on macOS gets a minimal PATH, while students usually install
//! Node and Java with version managers (fnm, nvm, sdkman…) configured in
//! their shell start-up files. So after the process PATH, the user's login
//! shell is asked where each tool is.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};

const SHELL_MARKER: &str = "__CODEARENA__";
const SHELL_TIMEOUT: Duration = Duration::from_secs(5);
/// Time to collect the shell's output after it exits.
const SHELL_GRACE: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Javac,
    Java,
    Node,
}

impl Tool {
    pub fn command(self) -> &'static str {
        match self {
            Tool::Javac => "javac",
            Tool::Java => "java",
            Tool::Node => "node",
        }
    }
}

/// First `name` found in a PATH-style list; on Windows also `.exe` / `.cmd`.
pub fn find_in_path(name: &str, path: &OsStr) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![
            format!("{name}.exe"),
            format!("{name}.cmd"),
            name.to_string(),
        ]
    } else {
        vec![name.to_string()]
    };
    std::env::split_paths(path)
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find(|candidate| candidate.is_file())
}

/// The path printed after the last marker; shell start-up noise is ignored.
pub fn parse_login_shell_output(out: &str) -> Option<PathBuf> {
    let (_, after) = out.rsplit_once(SHELL_MARKER)?;
    let path = after.lines().next().unwrap_or("").trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

pub fn parse_node_version(s: &str) -> Option<(u32, u32, u32)> {
    let mut parts = s.trim().strip_prefix('v')?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some((next()?, next()?, next()?))
}

/// Node runs `.ts` files without flags from 22.18 (22.x) and 23.6 (23.x).
pub fn node_runs_typescript((major, minor, _): (u32, u32, u32)) -> bool {
    match major {
        22 => minor >= 18,
        23 => minor >= 6,
        m => m > 23,
    }
}

pub fn missing_message(tool: Tool) -> String {
    match tool {
        Tool::Node => {
            "No se encontró Node.js. Instálalo (versión 22.18 o superior) para ejecutar TypeScript."
                .to_string()
        }
        Tool::Javac | Tool::Java => {
            "No se encontró un JDK. Instala Java 17 o superior para ejecutar Java.".to_string()
        }
    }
}

fn cache() -> &'static Mutex<HashMap<Tool, PathBuf>> {
    static CACHE: OnceLock<Mutex<HashMap<Tool, PathBuf>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Absolute path of `tool`. Only successful lookups are cached, so installing
/// a tool while the app runs is picked up on the next attempt.
pub fn resolve(tool: Tool) -> AppResult<PathBuf> {
    if let Some(path) = cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&tool)
    {
        return Ok(path.clone());
    }
    // The login shell goes first: on macOS the process PATH has stubs in
    // /usr/bin (java, javac) that only work with a system-registered JDK.
    let found = from_login_shell(tool.command())
        .or_else(|| std::env::var_os("PATH").and_then(|path| find_in_path(tool.command(), &path)))
        .and_then(|path| stable_path(&path))
        .ok_or_else(|| AppError::Validation(missing_message(tool)))?;
    cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(tool, found.clone());
    Ok(found)
}

/// `path` with its directory resolved but its file name kept: version-manager
/// shims (Volta, mise) are symlinks to one binary that dispatches on argv[0].
pub fn stable_path(path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?))
}

/// Shell snippet printing the marker and the physical path of `name`. The
/// directory is resolved inside the shell because version managers (fnm)
/// expose tools through per-shell symlinks that vanish when the shell exits.
/// `name` is one of [`Tool::command`], never user input.
pub fn shell_script(name: &str) -> String {
    // Parameter expansion instead of dirname/basename: no external commands.
    format!(
        "p=\"$(command -v {name})\"; [ -n \"$p\" ] && printf '{SHELL_MARKER}%s/%s' \"$(cd \"${{p%/*}}\" && pwd -P)\" \"${{p##*/}}\""
    )
}

/// Asks the user's interactive login shell, which loads version managers.
#[cfg(unix)]
fn from_login_shell(name: &str) -> Option<PathBuf> {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let out = shell_output(&shell, &["-ilc", &shell_script(name)], SHELL_TIMEOUT)?;
    parse_login_shell_output(&out)
}

/// Stdout of `shell args…`, or `None` if it does not finish within `timeout`.
/// Once the shell exits, output is collected for a short grace period only:
/// a background process started by a start-up file may keep the pipe open.
#[cfg(unix)]
fn shell_output(shell: &OsStr, args: &[&str], timeout: Duration) -> Option<String> {
    let mut child = Command::new(shell)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut chunk) {
            if n == 0 || tx.send(chunk[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut out = Vec::new();
    let deadline = Instant::now() + timeout;
    loop {
        while let Ok(chunk) = rx.try_recv() {
            out.extend(chunk);
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let grace = Instant::now() + SHELL_GRACE;
    while let Ok(chunk) = rx.recv_timeout(grace.saturating_duration_since(Instant::now())) {
        out.extend(chunk);
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

#[cfg(not(unix))]
fn from_login_shell(_name: &str) -> Option<PathBuf> {
    None
}

/// Rejects a Node too old to run TypeScript natively.
pub fn check_node(node: &Path) -> AppResult<()> {
    let out = Command::new(node)
        .arg("--version")
        .stdin(Stdio::null())
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    match parse_node_version(&text) {
        Some(v) if node_runs_typescript(v) => Ok(()),
        _ => Err(AppError::Validation(format!(
            "Tu versión de Node.js ({}) no ejecuta TypeScript; se necesita 22.18 o superior.",
            text.trim()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;

    fn path_of(dirs: &[&Path]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    fn fake_executable(dir: &Path, name: &str) -> PathBuf {
        let file = dir.join(name);
        fs::write(&file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        file
    }

    #[test]
    fn finds_executable_in_path_list() {
        let empty = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let node = fake_executable(bin.path(), "node");
        assert_eq!(
            find_in_path("node", &path_of(&[empty.path(), bin.path()])),
            Some(node)
        );
    }

    #[test]
    fn missing_executable_is_none() {
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(find_in_path("node", &path_of(&[empty.path()])), None);
    }

    #[test]
    fn parses_marker_after_shell_noise() {
        assert_eq!(
            parse_login_shell_output("Welcome!\n__CODEARENA__/a/b/node"),
            Some(PathBuf::from("/a/b/node"))
        );
        assert_eq!(
            parse_login_shell_output("__CODEARENA__/x\n__CODEARENA__/y/node\n"),
            Some(PathBuf::from("/y/node"))
        );
        assert_eq!(parse_login_shell_output("__CODEARENA__"), None);
        assert_eq!(parse_login_shell_output("no marker"), None);
    }

    #[cfg(unix)]
    #[test]
    fn shell_script_prints_the_physical_path_of_symlinked_dirs() {
        // Version managers like fnm expose tools through temporary symlinked
        // directories; the script must print the real location.
        let root = tempfile::tempdir().unwrap();
        let real_bin = root.path().join("real/bin");
        fs::create_dir_all(&real_bin).unwrap();
        fake_executable(&real_bin, "node");
        let link = root.path().join("multishell");
        std::os::unix::fs::symlink(root.path().join("real"), &link).unwrap();
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &shell_script("node")])
            .env("PATH", link.join("bin"))
            .output()
            .unwrap();
        let printed = parse_login_shell_output(&String::from_utf8_lossy(&out.stdout)).unwrap();
        assert_eq!(printed, real_bin.canonicalize().unwrap().join("node"));
    }

    #[test]
    fn shell_script_prints_nothing_for_missing_tools() {
        let empty = tempfile::tempdir().unwrap();
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &shell_script("node")])
            .env("PATH", empty.path())
            .output()
            .unwrap();
        assert_eq!(
            parse_login_shell_output(&String::from_utf8_lossy(&out.stdout)),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn stable_path_keeps_the_file_name_of_symlinked_shims() {
        // Volta and mise expose `node` as a symlink to a shim binary that
        // looks at its own name: resolving the file would break it.
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("real");
        fs::create_dir_all(&real).unwrap();
        fake_executable(&real, "volta-shim");
        let shims = root.path().join("shims");
        fs::create_dir_all(&shims).unwrap();
        std::os::unix::fs::symlink(real.join("volta-shim"), shims.join("node")).unwrap();
        assert_eq!(
            stable_path(&shims.join("node")),
            Some(shims.canonicalize().unwrap().join("node"))
        );
        assert_eq!(stable_path(&shims.join("missing")), None);
    }

    #[cfg(unix)]
    #[test]
    fn login_shell_lookup_returns_even_if_a_child_keeps_stdout_open() {
        // A start-up file that leaves a background process holding stdout
        // must not hang the lookup.
        let start = std::time::Instant::now();
        let out = shell_output(
            OsStr::new("/bin/sh"),
            &["-c", "(sleep 30 &); printf '__CODEARENA__/x/node'"],
            Duration::from_secs(5),
        );
        assert_eq!(
            out.as_deref().and_then(parse_login_shell_output),
            Some(PathBuf::from("/x/node"))
        );
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn parses_node_versions() {
        assert_eq!(parse_node_version("v24.18.0\n"), Some((24, 18, 0)));
        assert_eq!(parse_node_version("v22.18.1"), Some((22, 18, 1)));
        assert_eq!(parse_node_version("24"), None);
        assert_eq!(parse_node_version("vX.1.2"), None);
    }

    #[test]
    fn node_typescript_support_thresholds() {
        assert!(!node_runs_typescript((20, 19, 0)));
        assert!(!node_runs_typescript((22, 17, 9)));
        assert!(node_runs_typescript((22, 18, 0)));
        assert!(!node_runs_typescript((23, 5, 0)));
        assert!(node_runs_typescript((23, 6, 0)));
        assert!(node_runs_typescript((24, 0, 0)));
    }

    #[test]
    fn missing_tool_messages_name_what_to_install() {
        assert!(missing_message(Tool::Node).contains("Node.js"));
        assert!(missing_message(Tool::Javac).contains("JDK"));
        assert!(missing_message(Tool::Java).contains("JDK"));
    }

    /// Run with a GUI-like PATH to check the login-shell fallback:
    /// `env -i HOME=$HOME SHELL=$SHELL PATH=/usr/bin:/bin cargo test -- --ignored resolves_real_tools --nocapture`
    #[test]
    #[ignore]
    fn resolves_real_tools() {
        for tool in [Tool::Node, Tool::Javac, Tool::Java] {
            println!("{:?} -> {:?}", tool, resolve(tool));
        }
    }
}
