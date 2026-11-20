//! Resolving javac, java and node, also when the app was not started from a shell.
//!
//! A GUI app on macOS gets a minimal PATH, while students usually install
//! Node and Java with version managers (fnm, nvm, sdkman…) configured in
//! their shell start-up files. So after the process PATH, the user's login
//! shell is asked where each tool is.

use std::collections::HashMap;
use std::ffi::OsStr;
#[cfg(unix)]
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
#[cfg(unix)]
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};

#[cfg(unix)]
const SHELL_MARKER: &str = "__CODEARENA__";
#[cfg(unix)]
const SHELL_TIMEOUT: Duration = Duration::from_secs(5);
/// Time to collect the shell's output after it exits.
#[cfg(unix)]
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
#[cfg(unix)]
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

/// Paths the student forced in Settings; they win over any lookup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolOverrides {
    pub java_home: Option<PathBuf>,
    pub node_path: Option<PathBuf>,
}

impl From<&crate::config::Config> for ToolOverrides {
    fn from(c: &crate::config::Config) -> Self {
        Self {
            java_home: c.java_home.clone(),
            node_path: c.node_path.clone(),
        }
    }
}

fn executable_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn overridden(tool: Tool, overrides: &ToolOverrides) -> Option<PathBuf> {
    match tool {
        Tool::Javac | Tool::Java => overrides
            .java_home
            .as_ref()
            .map(|home| home.join("bin").join(executable_name(tool.command()))),
        Tool::Node => overrides.node_path.clone(),
    }
}

/// A JDK root: it must contain `bin/javac` and `bin/java`.
pub fn validate_java_home(dir: &Path) -> AppResult<()> {
    let bin = dir.join("bin");
    if bin.join(executable_name("javac")).is_file() && bin.join(executable_name("java")).is_file() {
        Ok(())
    } else {
        Err(AppError::Validation(
            "La carpeta elegida no contiene bin/javac: elige la carpeta raíz del JDK.".to_string(),
        ))
    }
}

pub fn validate_node(path: &Path) -> AppResult<()> {
    let is_node = path
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n == "node" || n.eq_ignore_ascii_case("node.exe"));
    if is_node && path.is_file() {
        Ok(())
    } else {
        Err(AppError::Validation(
            "El archivo elegido no es el ejecutable de Node.js.".to_string(),
        ))
    }
}

/// Machine PATH followed by user PATH, without empty or repeated entries.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn merge_windows_path(machine: &str, user: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for part in machine.split(';').chain(user.split(';')) {
        let part = part.trim();
        if !part.is_empty() && !seen.iter().any(|s| s.eq_ignore_ascii_case(part)) {
            seen.push(part);
        }
    }
    seen.join(";")
}

/// Forgets every cached path, so the next lookup sees newly installed tools.
pub fn forget_all() {
    cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
}

fn cache() -> &'static Mutex<HashMap<Tool, PathBuf>> {
    static CACHE: OnceLock<Mutex<HashMap<Tool, PathBuf>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Absolute path of `tool`. A forced path wins and is never cached. Only
/// successful lookups are cached, so installing a tool while the app runs is
/// picked up on the next attempt.
pub fn resolve(tool: Tool, overrides: &ToolOverrides) -> AppResult<PathBuf> {
    if let Some(path) = overridden(tool, overrides) {
        return if path.is_file() {
            Ok(path)
        } else {
            Err(AppError::Validation(format!(
                "No se encontró {} en la ruta elegida en Ajustes: {}",
                tool.command(),
                path.display()
            )))
        };
    }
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
#[cfg(unix)]
pub fn shell_script(name: &str) -> String {
    // Parameter expansion instead of dirname/basename: no external commands.
    format!(
        "p=\"$(command -v {name})\"; [ -n \"$p\" ] && printf '{SHELL_MARKER}%s/%s' \"$(cd \"${{p%/*}}\" && pwd -P)\" \"${{p##*/}}\""
    )
}

#[cfg(unix)]
const LOOKUP_VAR: &str = "CODEARENA_LOOKUP";

/// Arguments (and an environment variable) for asking `shell` where `name`
/// is. fish does not speak POSIX sh: it loads its configuration (and with it
/// the PATH of fnm, nvm…) and then runs the script with `/bin/sh`.
#[cfg(unix)]
pub fn login_shell_command(
    shell: &Path,
    name: &str,
) -> (Vec<String>, Option<(&'static str, String)>) {
    let is_fish = shell.file_name().is_some_and(|n| n == "fish");
    if is_fish {
        (
            vec![
                "-ilc".to_string(),
                format!("exec /bin/sh -c \"${LOOKUP_VAR}\""),
            ],
            Some((LOOKUP_VAR, shell_script(name))),
        )
    } else {
        (vec!["-ilc".to_string(), shell_script(name)], None)
    }
}

/// Asks the user's interactive login shell, which loads version managers.
#[cfg(unix)]
fn from_login_shell(name: &str) -> Option<PathBuf> {
    let shell = PathBuf::from(std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into()));
    let (args, env) = login_shell_command(&shell, name);
    let out = shell_output(shell.as_os_str(), &args, env, SHELL_TIMEOUT)?;
    parse_login_shell_output(&out)
}

/// Stdout of `shell args…`, or `None` if it does not finish within `timeout`.
/// Once the shell exits, output is collected for a short grace period only:
/// a background process started by a start-up file may keep the pipe open.
#[cfg(unix)]
fn shell_output(
    shell: &OsStr,
    args: &[String],
    env: Option<(&str, String)>,
    timeout: Duration,
) -> Option<String> {
    let mut command = Command::new(shell);
    if let Some((key, value)) = env {
        command.env(key, value);
    }
    let mut child = command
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

/// On Windows the app keeps the PATH it started with; an installer updates
/// the registry, so the current Machine and User PATH are read from there.
#[cfg(windows)]
fn from_login_shell(name: &str) -> Option<PathBuf> {
    let script = "[Environment]::GetEnvironmentVariable('Path','Machine'); [Environment]::GetEnvironmentVariable('Path','User')";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let merged = merge_windows_path(lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    find_in_path(name, OsStr::new(&merged))
}

#[cfg(not(any(unix, windows)))]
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

    fn fake_jdk(root: &Path) {
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fake_executable(&bin, if cfg!(windows) { "javac.exe" } else { "javac" });
        fake_executable(&bin, if cfg!(windows) { "java.exe" } else { "java" });
    }

    #[test]
    fn override_wins_over_lookup() {
        let jdk = tempfile::tempdir().unwrap();
        fake_jdk(jdk.path());
        let n = tempfile::tempdir().unwrap();
        let node = fake_executable(n.path(), "node");
        let overrides = ToolOverrides {
            java_home: Some(jdk.path().to_path_buf()),
            node_path: Some(node.clone()),
        };
        let javac = resolve(Tool::Javac, &overrides).unwrap();
        assert!(javac.starts_with(jdk.path().join("bin")), "{javac:?}");
        assert_eq!(resolve(Tool::Node, &overrides).unwrap(), node);
    }

    #[test]
    fn java_home_without_javac_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let err = validate_java_home(dir.path()).unwrap_err().to_string();
        assert!(err.contains("bin/javac"), "{err}");
        fake_jdk(dir.path());
        validate_java_home(dir.path()).unwrap();
    }

    #[test]
    fn node_override_must_be_node() {
        let dir = tempfile::tempdir().unwrap();
        let other = fake_executable(dir.path(), "python3");
        let err = validate_node(&other).unwrap_err().to_string();
        assert!(err.contains("Node.js"), "{err}");
        validate_node(&fake_executable(dir.path(), "node")).unwrap();
        assert!(validate_node(dir.path()).is_err(), "a folder is not node");
    }

    #[test]
    fn forget_all_clears_cached_paths() {
        cache()
            .lock()
            .unwrap()
            .insert(Tool::Node, PathBuf::from("/stale/node"));
        forget_all();
        assert!(!cache().lock().unwrap().contains_key(&Tool::Node));
    }

    #[test]
    fn windows_path_merges_machine_and_user() {
        assert_eq!(
            merge_windows_path("C:\\a;C:\\b;", "C:\\b;;C:\\u"),
            "C:\\a;C:\\b;C:\\u"
        );
        assert_eq!(merge_windows_path("", ""), "");
    }

    #[cfg(unix)]
    #[test]
    fn fish_runs_the_lookup_through_sh() {
        let posix = login_shell_command(Path::new("/bin/zsh"), "node");
        assert_eq!(posix.0[0], "-ilc");
        assert_eq!(posix.0[1], shell_script("node"));
        assert_eq!(posix.1, None);
        // fish loads its configuration, then hands the POSIX script to sh.
        let (args, env) = login_shell_command(Path::new("/opt/homebrew/bin/fish"), "node");
        assert_eq!(args, ["-ilc", "exec /bin/sh -c \"$CODEARENA_LOOKUP\""]);
        assert_eq!(env, Some(("CODEARENA_LOOKUP", shell_script("node"))));
    }

    #[cfg(unix)]
    #[test]
    fn lookup_through_sh_finds_the_tool() {
        // The fish form, run by sh itself: the script arrives intact.
        let bin = tempfile::tempdir().unwrap();
        fake_executable(bin.path(), "node");
        let (args, env) = login_shell_command(Path::new("/opt/homebrew/bin/fish"), "node");
        let (key, value) = env.unwrap();
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &args[1]])
            .env(key, value)
            .env("PATH", bin.path())
            .output()
            .unwrap();
        let found = parse_login_shell_output(&String::from_utf8_lossy(&out.stdout)).unwrap();
        assert_eq!(found.file_name().unwrap(), "node");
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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
            &[
                "-c".to_string(),
                "(sleep 30 &); printf '__CODEARENA__/x/node'".to_string(),
            ],
            None,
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
            println!(
                "{:?} -> {:?}",
                tool,
                resolve(tool, &ToolOverrides::default())
            );
        }
    }
}
