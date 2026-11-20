# Phase 5 — Integrated Terminal Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A real shell, opened in the exercise folder, in the "Terminal" tab of the exercise screen's bottom panel (design artboard `Ejercicio · terminal`), fast enough for `vim`, `top` and very large outputs, and never left running after the student leaves the exercise or quits.

**Architecture:** Rust module `pty/` wraps `portable-pty`: a `PtyManager` (sessions by id) spawns the shell, a reader thread feeds a batcher that emits output every ~8 ms or 16 KiB through a Tauri `Channel<InvokeResponseBody>` as raw bytes (an `ArrayBuffer` in JS, not a JSON array), and an exit watcher reports the exit code through a second channel. The frontend adds a lazily loaded `Terminal.svelte` (xterm.js + fit + WebGL with fallback) that lives in the bottom panel's new tab.

**Tech Stack:** `portable-pty` 0.9; `@xterm/xterm` 6.0, `@xterm/addon-fit` 0.11, `@xterm/addon-webgl` 0.19.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§7.2 bottom panel, §8 terminal). Original requirements: `pty_spawn/pty_write/pty_resize/pty_kill`, output through `tauri::ipc::Channel` batched ~8 ms / 16 KB, default shell `$SHELL` (Unix) or `pwsh` / `powershell.exe` (Windows), kill on close, xterm fit + WebGL with canvas fallback, large output without blocking the UI.

**Deviation (explained):** the original spec said `Channel<Vec<u8>>`; Tauri serializes `Vec<u8>` as a JSON array of numbers. `Channel<InvokeResponseBody>` with `InvokeResponseBody::Raw` delivers the same bytes as an `ArrayBuffer` — the efficiency the spec asked for.

## Global Constraints

- English artifacts; Spanish student-facing text. No `unwrap`/`expect` outside tests; `AppError` for errors.
- The shell runs as the user with the user's environment; `cwd` is always a validated exercise folder (`exercise_dir`), never a path from the frontend.
- Every session is killed when the exercise screen unmounts, when its window closes and when the app exits.
- Lazy loading: xterm and its addons are imported only when the Terminal tab is first opened.
- RAM target (footprint, `measure-ram.sh`): < 100 MB with one terminal open.
- Small commits, English messages, no attribution lines.

## Review Focus

- `yes | head -c 50000000` must not freeze the window (the "Ejercicios" link and the tabs stay clickable while it streams) → manual check in Task 4 plus batcher tests (Task 1).
- Leaving the exercise or quitting the app must leave no shell behind → test `kill_ends_the_session_and_reports_exit` (Task 1) and a `ps` check in Task 4.
- Typing ñ, á, emoji and pasting multi-line text must reach the shell intact (UTF-8 both ways, `LANG` set when the GUI environment lacks it) → test `utf8_round_trips_through_the_pty` (Task 1).
- Ctrl+J inside the terminal is a newline for the shell, not the panel shortcut; only ⌘J (macOS) toggles the panel while the terminal has focus → manual check in Task 4.
- A shell that exits (`exit`) shows a clear message and a way to restart, not a dead black box → manual check in Task 4.

---

## Contracts

Commands (all async, `run_blocking` where they touch the PTY):

```
pty_spawn(id: String /* exercise id */, cols: u16, rows: u16,
          onOutput: Channel<InvokeResponseBody>, onExit: Channel<Option<u32>>) -> PtySessionInfo
pty_write(session: u32, data: String) -> ()          // data ≤ 64 KiB
pty_resize(session: u32, cols: u16, rows: u16) -> () // 1..=1000 × 1..=500
pty_kill(session: u32) -> ()                          // unknown session: Ok (idempotent)
```

`PtySessionInfo { session: u32, shell: String /* e.g. "zsh" */, cwd: String /* display path, "~/…" when under home */ }` (camelCase JSON).

Errors: invalid sizes or oversized data → `Validation`; unknown session on write/resize → `Validation("la terminal ya no existe")`.

---

### Task 1: `pty/` module (manager, batching, shell)

**Files:**
- Create: `src-tauri/src/pty/mod.rs`, `batch.rs`, `shell.rs`, `manager.rs`
- Modify: `src-tauri/Cargo.toml` (`portable-pty = "0.9"`), `src-tauri/src/lib.rs` (`mod pty;`)

**Interfaces:**
- `batch.rs`: `pub fn forward(chunks: mpsc::Receiver<Vec<u8>>, max_bytes: usize, max_delay: Duration, mut emit: impl FnMut(Vec<u8>))` — accumulates chunks; emits when the batch reaches `max_bytes` (splitting larger chunks into `max_bytes` pieces) or `max_delay` after the batch's first byte; emits the remainder and returns when the sender disconnects. Constants `pub const MAX_BATCH: usize = 16 * 1024; pub const MAX_DELAY: Duration = Duration::from_millis(8);`.
- `shell.rs`: `pub struct ShellCommand { pub program: PathBuf, pub args: Vec<String> }`; `pub fn default_shell() -> ShellCommand` — Unix: `$SHELL` if it is an existing file, else `/bin/zsh`, else `/bin/sh`; args `["-l"]` (login shell, like Terminal.app, so version managers are loaded). Windows: `pwsh` via `find_in_path`, else `powershell.exe`, args `["-NoLogo"]`. `pub fn environment(base_lang: Option<OsString>) -> Vec<(String, String)>` → `TERM=xterm-256color`, `COLORTERM=truecolor`, and `LANG=en_US.UTF-8` only when `base_lang` is `None` or empty (GUI apps on macOS start without `LANG`, which breaks ñ in zsh).
- `manager.rs`: `pub struct PtyManager` (`Mutex<HashMap<u32, Session>>`, `AtomicU32` ids starting at 1) with
  - `pub fn spawn(&self, shell: &ShellCommand, cwd: &Path, cols: u16, rows: u16, on_output: impl FnMut(Vec<u8>) + Send + 'static, on_exit: impl FnOnce(Option<u32>) + Send + 'static) -> AppResult<u32>` — opens a PTY of that size, spawns the shell with `cwd` and `environment(std::env::var_os("LANG"))`, starts a reader thread (reads ≤ 16 KiB chunks into an mpsc channel) and a forwarder thread running `forward`, and an exit-watcher thread that waits for the child, removes the session and calls `on_exit(exit code)`.
  - `pub fn write(&self, id: u32, data: &[u8]) -> AppResult<()>`, `pub fn resize(&self, id: u32, cols: u16, rows: u16) -> AppResult<()>`, `pub fn kill(&self, id: u32)` (idempotent; kills the child; the watcher then reports the exit), `pub fn kill_all(&self)`, `pub fn len(&self) -> usize`.
  - `pub fn validate_size(cols: u16, rows: u16) -> AppResult<()>` (1..=1000, 1..=500; Spanish message `"tamaño de terminal no válido"`).
- [ ] **Step 1: Failing tests:** `batch.rs`: `small_chunks_within_the_delay_coalesce`, `batch_flushes_at_max_bytes_and_splits_large_chunks` (40 000 bytes at once → 16384, 16384, 7232), `remainder_is_flushed_when_the_sender_disconnects`, `a_slow_trickle_is_flushed_after_the_delay` (two chunks 30 ms apart → two emits). `shell.rs`: `lang_is_added_only_when_missing`, `default_shell_is_an_existing_file` (Unix). `manager.rs` (Unix, real `/bin/sh` via a `ShellCommand { program: "/bin/sh", args: [] }`): `spawned_shell_runs_commands_in_cwd` (write `pwd\n`, output contains the temp dir's canonical path), `utf8_round_trips_through_the_pty` (`printf 'ñá🙂\n'` output contains `ñá🙂`), `kill_ends_the_session_and_reports_exit` (`len()` back to 0, `on_exit` called within 2 s), `exit_code_is_reported` (`exit 3\n` → `Some(3)`), `resize_and_write_unknown_session_fail`, `invalid_sizes_are_rejected`.
- [ ] **Steps 2–4:** RED, implement, GREEN; clippy may only flag not-yet-used items.
- [ ] **Step 5: Commit** — `chore: add portable-pty`, `feat: batch terminal output`, `feat: default shell and terminal environment`, `feat: PTY session manager`.

### Task 2: Commands and lifecycle

**Files:**
- Create: `src-tauri/src/pty/commands.rs`
- Modify: `src-tauri/src/lib.rs` (manage `PtyManager`; register commands; `kill_all` on `RunEvent::Exit` and on `WindowEvent::Destroyed`)

**Interfaces:** the four commands of the contract. `pty_spawn` resolves `cwd` with `exercise_dir(&config.exercises_folder, &id)`, uses `default_shell()`, wraps the channels (`on_output.send(InvokeResponseBody::Raw(bytes))`, ignoring send errors after the page is gone), and returns `PtySessionInfo` (`shell` = program file name; `cwd` with the home prefix replaced by `~`). `pty_write` rejects data over 64 KiB.
- [ ] **Step 1:** Unit-test the pure helper `display_path(path: &Path, home: Option<&Path>) -> String` (`/Users/a/Documents/CodeArena/x` with home `/Users/a` → `~/Documents/CodeArena/x`; outside home unchanged) — RED → GREEN.
- [ ] **Step 2:** Implement the commands and lifecycle; `cargo clippy --all-targets -- -D warnings` clean; `cargo test` green.
- [ ] **Step 3: Commit** — `feat: terminal commands`, `feat: kill terminals when the window closes or the app exits`.

### Task 3: Terminal UI (frontend)

**Files:**
- Create: `src/components/Terminal.svelte`, `src/lib/terminal-theme.ts`, `src/lib/terminal-theme.test.ts`
- Modify: `package.json` (xterm packages), `src/lib/api.ts`, `src/lib/types.ts`, `src/components/TestResults.svelte` or the panel wrapper in `src/screens/ExerciseScreen.svelte` (tabs)

**Interfaces / behaviour:**
- `api.ts`: `spawnPty(id, cols, rows, onOutput: (bytes: Uint8Array) => void, onExit: (code: number | null) => void): Promise<PtySessionInfo>` (creates the two `Channel`s; output arrives as `ArrayBuffer`), `writePty(session, data)`, `resizePty(session, cols, rows)`, `killPty(session)`.
- `terminal-theme.ts`: `export function terminalTheme(read: (token: string) => string): ITheme` — maps tokens (`--terminal-bg` background, `--text` foreground, `--accent` cursor, `--selected` selection, plus the 16 ANSI colours: dark theme uses a palette consistent with the design's syntax colours; light theme readable on white). Pure; tested with a fake `read`.
- `Terminal.svelte` props `{ exerciseId: string; active: boolean }`: on mount creates `new Terminal({ fontFamily: 'JetBrains Mono Variable', fontSize: 13, lineHeight: 1.2, cursorBlink: true, scrollback: 5000, theme })`, loads `FitAddon`, tries `WebglAddon` (on exception or `onContextLoss`: dispose it and keep the DOM renderer), fits, then `spawnPty` with the fitted size; `term.onData` → `writePty`; output → `term.write(bytes)`; a `ResizeObserver` on the host (debounced 50 ms, only while `active`) → `fit()` + `resizePty`; when `active` becomes true, fit and focus. Header row (32 px, mono 12 px, `--text-muted`) shows `shell` and `cwd` like the design. On exit: writes `\r\n[El proceso terminó]` dimmed and shows a "Reiniciar terminal" button that spawns a new session. On destroy: `killPty` + `term.dispose()`. Ctrl+C/⌘C/⌘V behave as in a normal terminal (xterm defaults).
- Bottom panel: tabs "Casos de prueba" and "Terminal" (toolbar per design, `aria-pressed`). The Terminal component is dynamically imported the first time its tab is opened and then stays mounted (hidden with `display: none` when the other tab is active) so the session survives tab switches; Run/Submit switch to "Casos de prueba".
- ⌘J/Ctrl+J handler: when the event target is inside the terminal, only ⌘J (Meta, macOS) toggles the panel; Ctrl+J goes to the shell.
- [ ] **Step 1: Failing tests** (`terminal-theme.test.ts`): `maps_tokens_to_xterm_theme`, `has_all_sixteen_ansi_colours`.
- [ ] **Steps 2–4:** RED, implement, GREEN; `npm run check` 0/0; `npm run build` shows xterm in a separate chunk.
- [ ] **Step 5: Commit** — `chore: add xterm.js`, `feat: terminal theme from design tokens`, `feat: terminal component`, `feat: terminal tab in the exercise panel`.

### Task 4: Verification

- [ ] `verify` skill 1–4: open an exercise → Terminal tab → prompt in the exercise folder (`pwd`), `ls -G` colours, type `echo ñandú 🙂`, run `vim` (insert, `:q!`) and `top` (q), resize the window (prompt re-wraps), `yes | head -c 50000000` while clicking "Casos de prueba" and back (UI responsive), Ctrl+J in the shell inserts a newline, ⌘J toggles the panel, `exit` → message + "Reiniciar terminal" works, leave the exercise → `ps` shows no shell child of codearena; quit the app → none either. Screenshots against the `Ejercicio · terminal` artboard.
- [ ] Release build: RAM footprint with one terminal open (< 100 MB) and startup → `docs/performance.md` row; commit `docs: performance with the terminal`.
