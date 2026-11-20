//! Which shell the terminal starts and with which environment.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

pub struct ShellCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// The shell chosen in Settings, or the default one when none was chosen or
/// it no longer exists.
pub fn terminal_shell(chosen: Option<&Path>) -> ShellCommand {
    match chosen.filter(|p| p.is_file()) {
        Some(program) => ShellCommand {
            program: program.to_path_buf(),
            args: shell_args(program),
        },
        None => default_shell(),
    }
}

#[cfg(unix)]
fn shell_args(_program: &Path) -> Vec<String> {
    vec!["-l".to_string()]
}

#[cfg(windows)]
fn shell_args(program: &Path) -> Vec<String> {
    let name = program
        .file_stem()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name == "pwsh" || name == "powershell" {
        vec!["-NoLogo".to_string()]
    } else {
        Vec::new()
    }
}

/// A shell chosen in Settings must be an executable file.
pub fn validate_shell(path: &Path) -> AppResult<()> {
    let executable = path.is_file() && {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        }
        #[cfg(not(unix))]
        {
            true
        }
    };
    if executable {
        Ok(())
    } else {
        Err(AppError::Validation(
            "El archivo elegido no es un programa que se pueda ejecutar.".to_string(),
        ))
    }
}

/// The user's shell. On Unix it starts as a login shell, like Terminal.app,
/// so version managers (fnm, sdkman…) are loaded as the student expects.
#[cfg(unix)]
pub fn default_shell() -> ShellCommand {
    let program = std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            ["/bin/zsh", "/bin/bash", "/bin/sh"]
                .into_iter()
                .map(PathBuf::from)
                .find(|p| p.is_file())
        })
        .unwrap_or_else(|| PathBuf::from("/bin/sh"));
    ShellCommand {
        program,
        args: vec!["-l".to_string()],
    }
}

/// PowerShell 7 when installed, otherwise Windows PowerShell.
#[cfg(windows)]
pub fn default_shell() -> ShellCommand {
    let program = std::env::var_os("PATH")
        .and_then(|path| crate::execution::tools::find_in_path("pwsh", &path))
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));
    ShellCommand {
        program,
        args: vec!["-NoLogo".to_string()],
    }
}

/// Variables added to the shell's environment. GUI apps on macOS start
/// without `LANG`, which makes zsh mangle ñ and accents.
pub fn environment(lang: Option<OsString>) -> Vec<(String, String)> {
    let mut env = vec![
        ("TERM".to_string(), "xterm-256color".to_string()),
        ("COLORTERM".to_string(), "truecolor".to_string()),
    ];
    if lang.is_none_or(|l| l.is_empty()) {
        env.push(("LANG".to_string(), "en_US.UTF-8".to_string()));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
        env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    #[test]
    fn lang_is_added_only_when_missing() {
        let env = environment(None);
        assert_eq!(value(&env, "LANG"), Some("en_US.UTF-8"));
        assert_eq!(value(&env, "TERM"), Some("xterm-256color"));
        assert_eq!(value(&env, "COLORTERM"), Some("truecolor"));
        assert_eq!(
            value(&environment(Some("".into())), "LANG"),
            Some("en_US.UTF-8")
        );
        assert_eq!(
            value(&environment(Some("es_ES.UTF-8".into())), "LANG"),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn chosen_shell_wins_when_it_exists() {
        let dir = tempfile::tempdir().unwrap();
        let fish = dir.path().join("fish");
        std::fs::write(&fish, "").unwrap();
        let shell = terminal_shell(Some(&fish));
        assert_eq!(shell.program, fish);
        assert_eq!(shell.args, ["-l"]);
        // A chosen shell that was uninstalled falls back to the default.
        let gone = dir.path().join("gone");
        assert_eq!(terminal_shell(Some(&gone)).program, default_shell().program);
    }

    #[test]
    fn shell_choice_must_be_an_executable_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            validate_shell(dir.path()).is_err(),
            "a folder is not a shell"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = dir.path().join("zsh");
            std::fs::write(&file, "").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(validate_shell(&file).is_err(), "not executable");
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            validate_shell(&file).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn default_shell_is_an_existing_file() {
        let shell = default_shell();
        assert!(shell.program.is_file(), "{:?}", shell.program);
        assert_eq!(shell.args, ["-l"]);
    }
}
