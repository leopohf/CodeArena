//! The bundled check/install scripts and the command that runs each one.
//! The same [`ShellCommand`] is shown in the confirmation and executed, so
//! the student always sees exactly what will run.

use std::path::Path;

use serde::Deserialize;

use crate::pty::shell::ShellCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Script {
    Check,
    Install,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Java,
    Node,
    All,
}

impl Target {
    fn arg(self) -> &'static str {
        match self {
            Target::Java => "java",
            Target::Node => "node",
            Target::All => "all",
        }
    }
}

pub fn script_command(scripts_dir: &Path, script: Script, target: Target) -> ShellCommand {
    let name = match script {
        Script::Check => "check",
        Script::Install => "install",
    };
    if cfg!(windows) {
        ShellCommand {
            program: "powershell.exe".into(),
            args: vec![
                "-NoProfile".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-File".into(),
                scripts_dir
                    .join(format!("{name}.ps1"))
                    .display()
                    .to_string(),
                "-Tool".into(),
                target.arg().into(),
            ],
        }
    } else {
        ShellCommand {
            program: "/bin/sh".into(),
            args: vec![
                scripts_dir.join(format!("{name}.sh")).display().to_string(),
                target.arg().into(),
            ],
        }
    }
}

fn quoted(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-:\\".contains(c));
    if plain {
        arg.to_string()
    } else if cfg!(windows) {
        format!("\"{arg}\"")
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// Runs `command` inside the student's interactive login shell, so it sees
/// the PATH their version managers set up (a GUI app starts with a minimal
/// one). What runs inside is exactly [`display_command`]. On Windows the
/// script refreshes its PATH itself.
pub fn in_login_shell(shell: &ShellCommand, command: &ShellCommand) -> ShellCommand {
    if cfg!(windows) {
        return ShellCommand {
            program: command.program.clone(),
            args: command.args.clone(),
        };
    }
    ShellCommand {
        program: shell.program.clone(),
        args: vec![
            "-i".into(),
            "-l".into(),
            "-c".into(),
            display_command(command),
        ],
    }
}

/// The command line as the student sees it in the confirmation.
pub fn display_command(command: &ShellCommand) -> String {
    std::iter::once(command.program.display().to_string())
        .chain(command.args.iter().cloned())
        .map(|a| quoted(&a))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    #[cfg(unix)]
    use std::process::Command;

    fn scripts_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/scripts")
    }

    #[cfg(unix)]
    fn stub(dir: &Path, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let file = dir.join(name);
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A PATH with only the given fake tools: no real javac/node leak in.
    #[cfg(unix)]
    fn tools(java: Option<&str>, node: Option<&str>, extra: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        if let Some(v) = java {
            stub(dir.path(), "javac", &format!("echo 'javac {v}' >&2"));
            stub(dir.path(), "java", "exit 0");
        }
        if let Some(v) = node {
            stub(dir.path(), "node", &format!("echo 'v{v}'"));
        }
        for name in extra {
            stub(dir.path(), name, "exit 0");
        }
        dir
    }

    #[cfg(unix)]
    fn run_script(script: &str, args: &[&str], path: &Path, env: &[(&str, &str)]) -> (i32, String) {
        let out = Command::new("/bin/sh")
            .arg(scripts_dir().join(script))
            .args(args)
            .env_clear()
            .env("PATH", path)
            .envs(env.iter().copied())
            .output()
            .unwrap();
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap_or(-1), text)
    }

    #[cfg(unix)]
    #[test]
    fn check_reports_ready_tools() {
        let t = tools(Some("21.0.2"), Some("24.1.0"), &[]);
        let (code, out) = run_script("check.sh", &[], t.path(), &[]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Java 21"), "{out}");
        assert!(out.contains("Node.js 24.1.0"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn check_reports_old_node() {
        let t = tools(Some("17.0.1"), Some("20.11.0"), &[]);
        let (code, out) = run_script("check.sh", &[], t.path(), &[]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("20.11.0") && out.contains("22.18"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn check_reports_missing_and_old_java() {
        let t = tools(None, Some("24.1.0"), &[]);
        let (code, out) = run_script("check.sh", &["java"], t.path(), &[]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("JDK"), "{out}");
        assert!(!out.contains("Node"), "only the requested tool: {out}");
        let t = tools(Some("1.8.0_391"), None, &[]);
        let (code, out) = run_script("check.sh", &["java"], t.path(), &[]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("Java 8"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn install_dry_run_on_macos_uses_brew() {
        let t = tools(Some("21.0.2"), None, &["brew"]);
        let env = [("CODEARENA_OS", "Darwin"), ("CODEARENA_DRY_RUN", "1")];
        let (_, out) = run_script("install.sh", &["all"], t.path(), &env);
        assert!(out.contains("+ brew install node"), "{out}");
        assert!(
            !out.contains("temurin"),
            "Java is ready, not reinstalled: {out}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn install_without_brew_explains_and_exits_2() {
        let t = tools(None, None, &[]);
        let env = [("CODEARENA_OS", "Darwin"), ("CODEARENA_DRY_RUN", "1")];
        let (code, out) = run_script("install.sh", &["java"], t.path(), &env);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("Homebrew/install"), "{out}");
        assert!(
            out.contains("adoptium.net") && out.contains("nodejs.org"),
            "{out}"
        );
        assert!(!out.contains("+ "), "nothing runs: {out}");
    }

    #[cfg(unix)]
    #[test]
    fn install_dry_run_on_apt() {
        let t = tools(None, None, &["apt-get"]);
        let env = [("CODEARENA_OS", "Linux"), ("CODEARENA_DRY_RUN", "1")];
        let (_, out) = run_script("install.sh", &["all"], t.path(), &env);
        assert!(
            out.contains("+ sudo apt-get update && sudo apt-get install -y default-jdk"),
            "{out}"
        );
        assert!(out.contains("deb.nodesource.com/setup_lts.x"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn scripts_parse_with_sh_n() {
        for script in ["check.sh", "install.sh"] {
            let ok = Command::new("/bin/sh")
                .arg("-n")
                .arg(scripts_dir().join(script))
                .status()
                .unwrap()
                .success();
            assert!(ok, "{script} has a syntax error");
        }
    }

    #[cfg(unix)]
    #[test]
    fn login_wrapper_runs_the_shown_command() {
        let command = script_command(Path::new("/s"), Script::Check, Target::All);
        let shell = ShellCommand {
            program: "/bin/zsh".into(),
            args: vec!["-l".into()],
        };
        let wrapped = in_login_shell(&shell, &command);
        assert_eq!(wrapped.program, PathBuf::from("/bin/zsh"));
        assert_eq!(
            wrapped.args,
            vec!["-i", "-l", "-c", "/bin/sh /s/check.sh all"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn script_session_runs_in_a_terminal() {
        use crate::pty::manager::PtyManager;
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};

        let home = tempfile::tempdir().unwrap();
        let manager = PtyManager::default();
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = output.clone();
        let (tx, exit) = std::sync::mpsc::channel();
        manager
            .spawn(
                &script_command(&scripts_dir(), Script::Check, Target::Java),
                home.path(),
                80,
                24,
                move |bytes| sink.lock().unwrap().extend(bytes),
                move |code| {
                    let _ = tx.send(code);
                },
            )
            .unwrap();
        let code = exit.recv_timeout(Duration::from_secs(10)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !String::from_utf8_lossy(&output.lock().unwrap()).contains("Java")
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        let text = String::from_utf8_lossy(&output.lock().unwrap()).into_owned();
        assert!(text.contains("Java"), "{text}");
        assert!(code.is_some(), "the exit code reaches the frontend");
    }

    /// In PowerShell, `Write-Output` inside a function becomes part of its
    /// return value: `Write-Output 'x'; return $false` returns a truthy array.
    #[test]
    fn powershell_scripts_print_with_write_host_only() {
        for script in ["check.ps1", "install.ps1"] {
            let text = fs::read_to_string(scripts_dir().join(script)).unwrap();
            assert!(!text.contains("Write-Output"), "{script} uses Write-Output");
        }
    }

    /// The app's PATH is the one it started with; installers change the
    /// registry, so both scripts read the current one first.
    #[test]
    fn powershell_scripts_refresh_the_path_first() {
        for script in ["check.ps1", "install.ps1"] {
            let text = fs::read_to_string(scripts_dir().join(script)).unwrap();
            // Extended, not replaced: what this session added stays first.
            let refresh = text
                .find("$env:Path = $env:Path + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine')")
                .unwrap_or_else(|| panic!("{script} does not extend PATH"));
            let first_use = text.find("Get-Command").unwrap();
            assert!(refresh < first_use, "{script} refreshes PATH too late");
        }
    }

    #[test]
    fn display_command_quotes_paths_with_spaces() {
        let command = script_command(
            Path::new("/Applications/Code Arena.app/Contents/Resources/scripts"),
            Script::Install,
            Target::Node,
        );
        let shown = display_command(&command);
        if cfg!(windows) {
            assert!(shown.contains("\"/Applications/Code Arena.app"), "{shown}");
            assert!(shown.ends_with("-Tool node"), "{shown}");
        } else {
            assert_eq!(
                shown,
                "/bin/sh '/Applications/Code Arena.app/Contents/Resources/scripts/install.sh' node"
            );
        }
    }
}
