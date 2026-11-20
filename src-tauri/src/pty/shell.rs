//! Which shell the terminal starts and with which environment.

use std::ffi::OsString;
use std::path::PathBuf;

pub struct ShellCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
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
    fn default_shell_is_an_existing_file() {
        let shell = default_shell();
        assert!(shell.program.is_file(), "{:?}", shell.program);
        assert_eq!(shell.args, ["-l"]);
    }
}
