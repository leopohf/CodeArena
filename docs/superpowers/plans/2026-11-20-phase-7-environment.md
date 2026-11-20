# Phase 7 — Environment Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The student can see whether the JDK and Node.js are ready, install what is missing by running a bundled script in the integrated terminal after confirming the exact command, and force tool paths; this lives in a new Settings modal ("Ajustes") that also holds the exercises folder and the student's name.

**Architecture:** A Rust module `environment/` detects tools (reusing `execution::tools`, now aware of per-user path overrides) and builds the install command for the bundled scripts in `src-tauri/scripts/`. The install script runs in a PTY session started by a new command that takes a tool name, never a command line, so the frontend can only start the scripts the app ships. The frontend adds the Settings modal (sections General and Entorno), a startup banner on the list when something is missing, and a generalised `Terminal.svelte`.

**Tech Stack:** Rust (existing `pty`, `execution::tools`, `config`), `tauri-plugin-dialog` (folder/file pickers opened from Rust), POSIX `sh` and PowerShell 5.1+ scripts, Svelte 5.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§3 student environment, §7.4 Settings, §7.5 Environment, §8 scripts, §10 install scripts).

## Global Constraints

- English artifacts, file names, config keys; Spanish UI text.
- Requirements: **JDK ≥ 17** (`javac` and `java`), **Node.js ≥ 22.18** (23.x ≥ 23.6) — `tools::node_runs_typescript` is the single rule for Node.
- Nothing is installed without explicit confirmation; the confirmation shows the **exact** command that will run, and that same string is what Rust executes.
- The scripts never install Homebrew; without it they print the official Homebrew command and the alternatives (https://adoptium.net, https://nodejs.org) and exit with code 2.
- Passwords (`sudo`, UAC) are typed by the student in the terminal; the app never handles them.
- The frontend never sends a file path or a command: folders and files are picked through dialogs opened from Rust; scripts are chosen by an enum.
- Detection never blocks startup: the first paint does not wait for it (cold start < 1 s).
- No `unwrap`/`expect` outside tests; blocking work through `run_blocking`. Small commits, no attribution lines.

## Review Focus

- A version manager's Node (fnm, nvm, Volta) found through the login shell must count as installed, and an old one (e.g. 20.x) must show "Versión antigua", not "No encontrado" → tests `detects_outdated_node` and `status_uses_overrides_first` (Task 2).
- `java` present but `javac` missing (a JRE, or macOS's `/usr/bin/java` stub with no JDK) must be "No encontrado", because exercises cannot compile → test `jre_without_javac_is_missing` (Task 2).
- After a successful install, "Comprobar de nuevo" must see the new tool without restarting the app, including on Windows where the app's PATH is stale → test `windows_path_merges_machine_and_user` (Task 1) and the cache-forgetting test `forget_all_clears_cached_paths` (Task 1).
- An override pointing to a folder without `bin/javac` or to something that is not Node is rejected with a Spanish message and nothing is saved → tests in Task 1.
- Running the install script twice, or with the tool already present, is harmless (package managers report "already installed"; the script ends by running the check) → dry-run tests in Task 3.

---

## Contracts

`config.json` gains (all optional, `#[serde(default)]`):

```json
{ "exercisesFolder": "…", "language": "java", "name": "Ana", "javaHome": "/Library/Java/JavaVirtualMachines/temurin-21.jdk/Contents/Home", "nodePath": "/opt/homebrew/bin/node" }
```

Commands (all `async`, results camelCase):

- `environment_status() -> EnvironmentStatus` — forgets cached tool paths, then detects. `EnvironmentStatus { java: ToolStatus, node: ToolStatus }`, `ToolStatus { state: "ok" | "missing" | "outdated", path: Option<String>, version: Option<String>, required: String /* "17" | "22.18" */, message: String /* Spanish */ }`.
- `environment_install_command(tool: "java" | "node" | "all") -> String` — the exact command line shown in the confirmation.
- `pty_spawn_script(script: "check" | "install", tool: "java" | "node" | "all", cols, rows, on_output, on_exit) -> PtySessionInfo` — runs the same command in a PTY, cwd = home.
- `config_pick_exercises_folder() -> Option<Config>`, `config_set_name(name: String) -> Config`, `config_pick_java_home() -> Option<Config>`, `config_pick_node() -> Option<Config>`, `config_clear_tool_path(tool: "java" | "node") -> Config`.

Scripts (bundled resources, `src-tauri/scripts/`): `check.sh`, `install.sh <java|node|all>`, `check.ps1`, `install.ps1 -Tool <java|node|all>`. Exit codes: 0 ready, 1 something missing/failed, 2 a prerequisite (Homebrew / winget / supported package manager) is missing. `CODEARENA_DRY_RUN=1` makes `install.*` print each command prefixed with `+ ` instead of running it.

---

### Task 1: Config fields and tool overrides

**Files:** Modify `src-tauri/src/config/mod.rs`, `config/commands.rs`, `src-tauri/src/execution/tools.rs`, callers of `tools::resolve` (`execution/java.rs`, `typescript.rs`, `runner.rs`), `src-tauri/src/lib.rs`.

**Interfaces:**
- `Config` gains `pub name: Option<String>`, `#[serde(rename = "javaHome")] pub java_home: Option<PathBuf>`, `#[serde(rename = "nodePath")] pub node_path: Option<PathBuf>`.
- `pub struct ToolOverrides { pub java_home: Option<PathBuf>, pub node_path: Option<PathBuf> }` with `impl From<&Config>`.
- `pub fn resolve(tool: Tool, overrides: &ToolOverrides) -> AppResult<PathBuf>` — an override wins (`<javaHome>/bin/javac[.exe]`, `<javaHome>/bin/java[.exe]`, `nodePath`) and is not cached; otherwise the existing lookup.
- `pub fn forget_all()` empties the cache.
- `pub fn validate_java_home(dir: &Path) -> AppResult<()>` ("La carpeta elegida no contiene bin/javac: elige la carpeta raíz del JDK.") and `pub fn validate_node(path: &Path) -> AppResult<()>` (file named `node`/`node.exe`, else "El archivo elegido no es el ejecutable de Node.js.").
- `pub fn merge_windows_path(machine: &str, user: &str) -> String` and, `#[cfg(windows)]`, `from_login_shell` reads both through `powershell -NoProfile -Command "[Environment]::GetEnvironmentVariable('Path','Machine'); [Environment]::GetEnvironmentVariable('Path','User')"` and searches the merged list.
- `pub fn validate_name(name: &str) -> AppResult<Option<String>>`: trimmed; empty → `None`; > 60 chars or control characters → "El nombre puede tener como máximo 60 caracteres."
- Commands listed in Contracts; pickers use `app.dialog().file().blocking_pick_folder()` / `blocking_pick_file()` inside `run_blocking`, validate, save, `forget_all()`, return the new `Config`. `config_pick_exercises_folder` starts in the current folder.
- [ ] **Step 1: Failing tests:** `old_config_without_new_fields_loads`, `override_wins_over_lookup`, `java_home_without_javac_is_rejected`, `node_override_must_be_node`, `forget_all_clears_cached_paths`, `windows_path_merges_machine_and_user` (`"C:\\a;C:\\b"` + `"C:\\b;C:\\u"` → `"C:\\a;C:\\b;C:\\u"`, empty parts dropped), `name_is_trimmed_and_limited`.
- [ ] **Steps 2–4:** RED, implement, GREEN; `cargo clippy --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** — `feat: name and tool path settings`, `feat: tool path overrides`, `feat: fresh PATH lookup on Windows`, `feat: settings commands with native pickers`.

### Task 2: Environment detection

**Files:** Create `src-tauri/src/environment/mod.rs`, `detect.rs`, `commands.rs`; modify `lib.rs`.

**Interfaces:**
- `pub fn parse_javac_version(output: &str) -> Option<u32>` — `"javac 21.0.2"` → 21, `"javac 17"` → 17, `"javac 1.8.0_391"` → 8; reads the first line containing `javac `.
- `pub fn tool_status_java(javac: Result<(PathBuf, String), String>) -> ToolStatus` and `pub fn tool_status_node(node: Result<(PathBuf, String), String>) -> ToolStatus` — pure; the `String` is the version output (`javac -version` reads stdout+stderr; `node --version`).
- `pub fn detect(overrides: &ToolOverrides) -> EnvironmentStatus` — resolves `javac`, `java` and `node`, runs the version commands with a 5 s limit; `java` missing ⇒ Java "missing" even when `javac` exists.
- Messages: ok → "Listo"; missing Java → "No se encontró un JDK (se necesita Java 17 o superior)."; outdated Java → "Java {v} es antiguo: se necesita 17 o superior."; missing Node → "No se encontró Node.js (se necesita 22.18 o superior)."; outdated Node → "Node.js {v} es antiguo: se necesita 22.18 o superior."
- Command `environment_status` (Contracts).
- [ ] **Step 1: Failing tests:** `parses_javac_versions` (three examples above, garbage → None), `detects_outdated_node` (`v20.11.0` → outdated, required "22.18"), `node_23_5_is_outdated_23_6_ok`, `jre_without_javac_is_missing`, `status_uses_overrides_first` (stub executables in a tempdir printing versions; unix only).
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** — `feat: environment detection`.

### Task 3: Check and install scripts

**Files:** Create `src-tauri/scripts/check.sh`, `install.sh`, `check.ps1`, `install.ps1`; modify `src-tauri/tauri.conf.json` (`"scripts/": "scripts/"` in `bundle.resources`); create `src-tauri/src/environment/scripts.rs` (tests + path helpers).

**Behaviour (designer's calls):**
- `check.*`: prints one Spanish line per tool (`✓ Java 21 (…/javac)`, `✗ Node.js 20.11.0: se necesita 22.18 o superior`) using the same thresholds; exit 0/1. It looks the tools up through `PATH` only (it runs inside the student's login shell).
- `install.sh` detects the platform with `uname -s` (`CODEARENA_OS` overrides it, for tests):
  - macOS: needs `brew`; Java `brew install --cask temurin`; Node `brew install node`.
  - Linux with `apt-get`: Java `sudo apt-get update && sudo apt-get install -y default-jdk`; Node `curl -fsSL https://deb.nodesource.com/setup_lts.x | sudo -E bash -` then `sudo apt-get install -y nodejs`.
  - Linux with `dnf`: Java `sudo dnf install -y java-21-openjdk-devel`; Node `sudo dnf install -y nodejs`.
  - Otherwise: print the manual alternatives, exit 2.
  - Skips a tool the check already reports as ready; ends by running `check.sh`.
- `install.ps1`: needs `winget`; Java `winget install -e --id EclipseAdoptium.Temurin.21.JDK`; Node `winget install -e --id OpenJS.NodeJS.LTS`; both with `--accept-package-agreements --accept-source-agreements`; ends with `check.ps1` after refreshing `$env:Path` from Machine+User.
- `scripts.rs`: `pub enum Script { Check, Install }`, `pub enum Target { Java, Node, All }` (serde lowercase), `pub fn script_command(scripts_dir: &Path, script: Script, target: Target) -> ShellCommand` (unix: `/bin/sh <dir>/install.sh node`; windows: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File <dir>\install.ps1 -Tool node`) and `pub fn display_command(&ShellCommand) -> String` (arguments with spaces quoted) — the string the confirmation shows.
- [ ] **Step 1: Failing tests (unix, `sh` scripts run with a stub `PATH` of fake `javac`/`java`/`node`/`brew`/`apt-get` executables in a tempdir):** `check_reports_ready_tools` (exit 0), `check_reports_old_node` (exit 1, output contains "22.18"), `install_dry_run_on_macos_uses_brew` (`CODEARENA_OS=Darwin`, `CODEARENA_DRY_RUN=1`, Node missing → output has `+ brew install node`, no Java line), `install_without_brew_explains_and_exits_2` (output contains `https://brew.sh` command and `adoptium.net`), `install_dry_run_on_apt` (`+ sudo apt-get install -y default-jdk`), `scripts_parse_with_sh_n` (`sh -n` on both), `display_command_quotes_paths_with_spaces`.
- [ ] **Steps 2–4:** RED, implement, GREEN. PowerShell scripts are checked in Phase 9 CI on Windows; locally run `pwsh -NoProfile -File check.ps1` if `pwsh` exists.
- [ ] **Step 5: Commit** — `feat: environment check scripts`, `feat: environment install scripts`.

### Task 4: Running scripts in a terminal

**Files:** Modify `src-tauri/src/pty/commands.rs`, `src-tauri/src/environment/commands.rs`, `lib.rs`; `src/lib/api.ts`, `src/lib/types.ts`, `src/components/Terminal.svelte`, `src/screens/ExerciseScreen.svelte`.

**Interfaces:**
- `environment_install_command(tool)` and `pty_spawn_script(script, tool, …)` (Contracts) both build the command with `script_command(app.path().resource_dir()?.join("scripts"), …)`, so what is shown is what runs. The session is a normal `PtyManager` session (same flow control, kill on reload/close).
- `Terminal.svelte` prop `exerciseId` becomes `target: { kind: 'exercise'; id: string } | { kind: 'script'; script: 'check' | 'install'; tool: 'java' | 'node' | 'all' }`; for a script target the exit code is shown as a final line (`[proceso terminado con código 0]`) and an `onexit(code)` prop is called. ExerciseScreen passes `{ kind: 'exercise', id }`.
- [ ] **Step 1: Failing tests:** Rust `script_session_runs_in_home` (spawn `check` with stub tools, output contains "Java"); Vitest none (component).
- [ ] **Steps 2–4:** RED, implement, GREEN; `npm run check` 0/0.
- [ ] **Step 5: Commit** — `feat: run environment scripts in a terminal session`, `refactor: terminal component takes a target`.

### Task 5: Settings modal and startup banner

**Files:** Create `src/components/SettingsModal.svelte`, `src/components/EnvironmentSection.svelte`, `src/lib/environment.ts` (+ test); modify `src/components/Sidebar.svelte` ("Ajustes" button at the bottom, gear icon, opens the modal), `src/App.svelte`, `src/screens/ExerciseList.svelte` (banner), `src/screens/ProgressScreen.svelte` (show `name`), `src/lib/api.ts`, `src/lib/types.ts`.

**Behaviour:**
- Modal (`role="dialog"`, `aria-modal`, focus trapped, Escape and the close button close it, focus returns to "Ajustes"; disabled while a script runs) with two sections in a left list: **General** (carpeta de ejercicios with "Cambiar…", nombre with save-on-blur) and **Entorno**.
- Entorno: one row per tool — state badge (Listo / Versión antigua / No encontrado), version, path, message; "Comprobar de nuevo" (spinner while detecting); "Instalar…" when anything is not ok; "Ver comprobación en el terminal" (runs `check`); per tool "Usar otra ruta…" / "Quitar ruta" for overrides.
- "Instalar…" opens a confirmation (`role="alertdialog"`): "Se ejecutará este comando en un terminal. Si pide tu contraseña, escríbela allí." + the exact command in a mono block + "Cancelar" (default focus) / "Ejecutar". On "Ejecutar" an embedded terminal (≈ 320 px) shows the run; when it exits, detection runs again automatically.
- `src/lib/environment.ts`: `export function bannerMessage(s: EnvironmentStatus): string | null` — null when both ok; otherwise one sentence naming what is affected: Java → "no podrás ejecutar soluciones en Java", Node → "… en TypeScript".
- The list calls `environmentStatus()` after mount (not before first paint) and shows the banner with "Configurar entorno" (opens Settings on Entorno) and a close button (hidden for the rest of the session).
- Changing the exercises folder reloads the list.
- [ ] **Step 1: Failing tests (Vitest):** `banner_is_null_when_ready`, `banner_names_both_languages_when_both_missing`, `banner_mentions_old_node_version`.
- [ ] **Steps 2–4:** RED, implement, GREEN; `npm test`, `npm run check`, `npm run build` (report the startup chunk size; the modal is imported lazily when it pushes the startup chunk above 80 kB).
- [ ] **Step 5: Commit** — `feat: settings modal`, `feat: environment section`, `feat: missing environment banner`.

### Task 6: Verification in the app

- [ ] Status shows Java and Node "Listo" with versions and paths on the development machine; the banner does not appear.
- [ ] Override Node with a stub script printing `v20.11.0` (in the scratchpad) → "Versión antigua", banner appears naming TypeScript; Run in TypeScript shows the existing missing-tool message; "Quitar ruta" restores it.
- [ ] "Instalar…" → confirmation shows the exact command → "Cancelar" runs nothing; "Ver comprobación en el terminal" runs `check.sh` and prints both tools.
- [ ] "Cambiar…" folder → pick a copy of the exercises in the scratchpad → list reloads; switch back.
- [ ] Name saved → appears on Mi progreso; restart keeps it.
- [ ] RAM and cold start unchanged within noise (`.claude/skills/verify/measure-ram.sh`); update `docs/performance.md`.
- [ ] Restore `config.json` to its previous content.

---

## Outcome

Verified in the app on 2026-11-20 (macOS): Settings with General and Entorno; Java 21 and Node 24.18 (fnm) detected through the login shell; the check script runs in an embedded terminal; a forced Node 20 shows "Versión antigua", the list banner and the Run error; "Instalar…" shows the exact command and cancels cleanly; removing the forced path and changing the exercises folder work. Release: binary 5.0 MB, `.app` 5.3 MB, 69–74 MB on the list.

Fixed after the final review: PowerShell functions leaked `Write-Output` into their return values (check always "ready"); the macOS `/usr/bin/javac` stub without a JDK showed as "Versión antigua" instead of missing; a script that failed to start locked Settings; the Windows scripts used the app's stale PATH; a finished script terminal could rerun the script without confirmation. The PowerShell scripts have not been executed yet: Phase 9 CI runs them on Windows.

Deferred minors:

- The confirmation shows the inner command, not the `$SHELL -i -l -c` wrapper that runs it; tcsh rejects `-i -l -c`.
- Backslash is left unquoted in the Unix display command.
- Config saves happen outside the mutex: two quick updates can be written out of order.
- The Node override only checks the file name (no `--version` at pick time).
- Picking a macOS `.jdk` bundle is rejected instead of using `Contents/Home`.
- The Windows registry PATH lookup has no timeout and may flash a console window.
- Detection runs more than needed (Settings mount, each config change, close); name and tool-path changes remount the list.
- Linux: `default-jdk` can be JDK 11 on old Ubuntu; `curl | bash` without `pipefail` falls back to the distro's `nodejs` (the final check reports it).
