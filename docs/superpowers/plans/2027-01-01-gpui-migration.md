# GPUI Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the web interface with a native GPUI one, screen by screen, and then remove Tauri.

**Architecture:** The backend becomes `codearena-core`, a crate without Tauri. Two apps use it: today's Tauri app, unchanged for students, and a GPUI app that gains one screen per pull request. When every screen is ported, the GPUI app takes over and Tauri, Node and the web code are deleted.

**Tech Stack:** Rust, GPUI 0.3, gpui-kit 1.2, alacritty_terminal 0.26, Tokio, cargo-packager.

**Spec:** [`../specs/2027-01-01-gpui-migration-design.md`](../specs/2027-01-01-gpui-migration-design.md). Read it too, with the feature inventory it links to.

---

## Resume here

1. Read the spec, then the two tables and the log below.
2. Look at the real state:
   ```bash
   git status --short && git branch --show-current && git log --oneline -8
   ls crates crates/app/src/screens 2>/dev/null
   gh pr list
   ```
3. Continue at the first unchecked step of a task whose dependencies are merged. If the tables and git disagree, git is right: fix the table.
4. At the end of each task tick its steps, update the tables, log any deviation, and commit this file with the task.

### Screens

A screen is **done** when its PR is merged, its Playwright scenarios have Rust tests, and the user has compared it with the Tauri app.

| Screen | Task | Depends on | Branch | Status | PR |
|---|---|---|---|---|---|
| Shell: window, sidebar, navigation | 5 | 4 | `feat/gpui-shell` | done | #35 |
| Exercise list and start dialog | 6 | 5 | `feat/gpui-exercise-list` | done | #37 |
| Progress | 7 | 5 | `feat/gpui-progress` | done | #38 |
| Settings: general, appearance, AI | 8 | 5 | `feat/gpui-settings` | done | #36 |
| Terminal (component) | 9 | 1, 5 | `feat/gpui-terminal` | done | #39 |
| Settings: environment | 10 | 8, 9 | `feat/gpui-environment` | done | #40 |
| Exercise | 11–13 | 1, 5, 9 | `feat/gpui-exercise` | done | #41 |
| Generate cases (dialog) | 14 | 8, 13 | `feat/gpui-cases-dialog` | done | #42 |
| Generate exercise | 15 | 8, 14 | `feat/gpui-generate-exercise` | done | #43 |

Tasks 6, 7, 8 and 9 do not depend on each other: any order works.

| Other work | Tasks | Branch | Status | PR |
|---|---|---|---|---|
| Phase 0: remaining risks | 1–2 | `spike/gpui`, `spike/gpui-platforms` (never merged) | done | — |
| Phase 1: shared backend | 3–4 | `refactor/core-crate` | done | #34 |
| Phase 3: switch and remove Tauri | 16–18 | `feat/gpui-release`, `chore/remove-tauri` | in review | #44 |

### Measurements

macOS, packaged release build, warm, one terminal open unless noted.

| Build | Binary | RAM, list | RAM, one terminal | Cold start |
|---|---|---|---|---|
| Tauri + Svelte | 6.6 MB | 75–87 MB | 127–136 MB | 0.63–0.71 s |
| Tauri + React (not merged) | 6.7 MB | 78–92 MB | 144–150 MB | 0.70–0.76 s |
| GPUI spike (not packaged, no backend) | 15.5 MB | — | 43–50 MB | 0.44–0.48 s to first frame; 1.29 s the first time |
| GPUI spike with the backend linked | 18.2 MB | — | 44–49 MB (without the backend) | — |
| GPUI after Task 8 (not packaged) | 17.0 MB | 46–48 MB | — | 0.57–0.64 s; 2.04 s the first time after a build |
| GPUI after Task 9 (not packaged) | 18.2 MB | — | 47 MB (65 MB after printing 50 MB of text) | — |
| GPUI after Task 13 (not packaged) | 20.9 MB | — | 47–48 MB, also after running Java; 45 MB before opening the terminal | — |
| GPUI packaged (`.app` of 22 MB) | 21 MB | 47–50 MB | — | — |

### Decision and deviation log

| Date | Task | What and why |
|---|---|---|
| 2027-01-01 | — | React abandoned for memory; GPUI chosen after the spike |
| 2027-01-01 | — | Two apps on one backend instead of mixed screens (spec §3) |
| 2027-01-01 | — | The user approved the plan, with a provisional binary limit of 30 MB, and up to 3 agents in separate worktrees |
| 2027-01-01 | 1 | Works in the real window: completion, auto-closed quotes and brackets, undo, ñ á ü, Java ↔ TypeScript; in the terminal, `vim` with mouse and wheel, `less` with the wheel, Ctrl+C, selection, resize. Composed text and ⌘C are covered by 2 tests. RAM is still 44–49 MB |
| 2027-01-01 | 1 | Accessibility tree read through System Events: the editor exposes its label and code. **Plain text in a `div` is not exposed** and the terminal shows no content → new global constraint |
| 2027-01-01 | 2 | Size on macOS x86_64 with today's backend linked: **18.2 MB** (15.5 MB without it). Fonts, samples and the other screens are missing. `opt-level = "z"` gives 15.6 MB, speed not measured. The TypeScript grammar costs 1.4 MB |
| 2027-01-01 | 2 | CI run 53211625142 (branch `spike/gpui-platforms`) builds on both, with the backend linked: Windows **18.1 MB**, Linux **29.8 MB**. Built only, never run there |
| 2027-01-01 | 2 | For Windows and Linux (found by reading): use the system's monospace font or the bundled one, never "Menlo"; copy and paste with Ctrl+Shift+C/V, because `platform` is the Windows key there; take the shell from `Core` (`pwsh` first) |
| 2027-01-01 | 2 | **The user decided to go on with GPUI.** Binary limit: 30 MB, enforced on macOS only; Windows and Linux are measured and reported |
| 2027-01-01 | 1 | Step 4 is still open: typing accents with the real keyboard and VoiceOver. Needed before Task 9 |
| 2027-01-01 | 1 | The kit's own texts ("Fold") are in English until `set_locale("es")` is called: do it in Task 5 |
| 2027-01-01 | 1 | Tests must not `use gpui_kit::*`: it replaces Rust's `#[test]` |
| 2027-01-01 | 3–4 | One commit for both tasks: the logic inside the commands had to move with its tests, so a middle state would be thrown away. Each area's `commands.rs` became `api.rs` (`impl Core`) in `codearena-core`, and Tauri keeps one `src-tauri/src/commands.rs` with the 37 commands |
| 2027-01-01 | 4 | `Core` is not `Clone`; interfaces share an `Arc<Core>`. Closing the app now also cancels runs and generations, not only shells |
| 2027-01-01 | 4 | Before: 297 Rust tests. After: 302 (5 new for `Core`). Binary 6.97 MB. In the packaged app, on a temporary home: samples, submit in Java, terminal, folder dialog and quit |
| 2027-01-01 | 4 | `e2e/ai.spec.ts` "editing changes preview" failed once, as the first test of a cold Vite in a new worktree under heavy load; then 30/30 alone and 192/192 in full |
| 2027-01-02 | 1 | The user confirmed that accents and ñ work with the real keyboard, in the editor and the terminal. VoiceOver was not reported |
| 2027-01-02 | 5 | The kit's dialog already traps and returns the focus, so there is no `components/dialog.rs` |
| 2027-01-02 | 5 | Shortcuts are GPUI key bindings, not a port of `actionFor`. Its run and submit cases move to Task 11, including Ctrl+Enter going to the shell outside macOS |
| 2027-01-02 | 5 | Code uses JetBrains Mono NL, the variant without ligatures, as the web app shows it |
| 2027-01-02 | 5 | Binary 11.5 MB, without the editor and the terminal. **RAM and start time not measured yet:** the Mac was locked, so windows were not drawn |
| 2027-01-02 | 6–8 | Ported in parallel by three agents, then joined and reviewed. All 34 scenarios have a Rust test |
| 2027-01-02 | 8 | Fixed in `Core`: a setting that could not be saved stayed in memory and was written by the next save. The Tauri app had it too |
| 2027-01-02 | 7 | New package `jiff`, for local dates. The kit already compiles it |
| 2027-01-02 | 6–8 | Accepted differences: no letter spacing in headers; arrows and widths of the kit's lists; file dialogs without title, starting folder or file filter, which GPUI does not offer |
| 2027-01-02 | 6–8 | A `Label` created in a loop or a helper needs an id or a parent with one: without it, a screen reader misses it and debug builds panic. `every_screen_works_with_a_screen_reader` in `root.rs` walks every screen: **add each new screen to it** |
| 2027-01-02 | 6 | Tests configure tools that do not exist. Task 11 needs real ones to run solutions |
| 2027-01-02 | 8 | Opening "IA" in the real app asks the keychain for the keys, even with a temporary `HOME` |
| 2027-01-02 | 10 | Block closing the settings with the dialog's `.on_cancel(…)`. `STATE_LABEL` of `environment.ts` is still to port |
| 2027-01-02 | 9 | Output is interpreted on the thread that brings it. While it prints 50 MB (2.7 s) the window answers in 4 ms at most |
| 2027-01-02 | 9 | Tab, Shift+Tab, Escape and Enter are unbound while the terminal has the focus (`KEY_CONTEXT`), or the window would take them |
| 2027-01-02 | 9 | Accepted difference: the cursor does not blink. `keeps the shell and the editor across tabs` belongs to Task 13. The tests need `/bin/sh`, so they do not run on Windows |
| 2027-01-02 | — | Pull requests with visible changes show before (Tauri) and after (GPUI) screenshots. They are only a reference for the review: no image is kept in the repository |
| 2027-01-02 | 10 | Tests put stand-in scripts in a temporary folder instead of setting `CODEARENA_DRY_RUN`: the real ones are never there |
| 2027-01-02 | 11 | Quitting saves first: `Quit` and the window's close button wait for the autosave. If the system ends the app without asking, `on_app_quit` saves and blocks until it is written |
| 2027-01-02 | 11 | `leave` is `settle` (save) plus `on_release` (cancel the run), so no way of closing the screen can forget the run. The interface remembers its sizes in `ui.json` |
| 2027-01-02 | 11 | Statements: links lead nowhere and only `data:` images are shown. `TextView` of the kit renders Markdown, so there is no `logic/markdown.rs` |
| 2027-01-02 | 11 | "Generar casos con IA" is missing until Task 14 |
| 2027-01-02 | 11 | Tests that run code use the Node of the machine and are skipped without one (22.18 or later) |
| 2027-01-02 | 11 | Accepted differences: the text of hidden cases is not in italics, and there is no blank line under the code |
| 2027-01-02 | 14–15 | Tests talk to a local server (`testing::FakeAi`) through the OpenAI-compatible provider. They need the Node of the machine, like those that run code |
| 2027-01-02 | 14–15 | Builds with the `driver` feature keep the AI keys in memory, so the scripted window can open any screen without reaching the keychain |
| 2027-01-02 | 15 | The kit's text areas write a tab when Tab is pressed. Ours go on to the next control, as in the web version |
| 2027-01-02 | 14–15 | Accepted differences: the number of cases has no arrows; a description over 1000 characters turns the counter red and disables "Generar" instead of being cut; an exercise without cases keeps the small "Generar casos con IA" button |
| 2027-01-02 | 16 | The executable keeps the name `codearena-preview` until Task 17: two binaries of the workspace cannot both be `codearena`. Students see "CodeArena" |
| 2027-01-02 | 16 | Only a packaged app uses the real folders (`app.codearena.desktop`). Started from the source tree it keeps its own, now and after Tauri is gone |
| 2027-01-02 | 16 | Tauri joins `dirs::config_dir()` and `dirs::data_dir()` with the identifier, as the GPUI app does, so the folders are the same on the three systems (read in its source) |
| 2027-01-02 | 16 | Installers built in run 53324428182: `.dmg` 8.6 MB (Apple silicon) and 9.2 MB (Intel), Windows 7.4 MB (`-setup.exe`) and 9.3 MB (`.msi`), `.deb` 13.3 MB, AppImage 14.6 MB. Only the Intel `.dmg` has been started. The Linux binary is 32.6 MB, over the limit that only macOS enforces |
| 2027-01-02 | 16 | The packaged app opened the user's real folders, after a verified backup: exercises, best score and theme are right and no file changed. The history, the solutions and the AI key are for the user to check |
| 2027-01-02 | 16 | The user used the packaged app on the real data, said that everything is right and asked to remove Tauri |
| 2027-01-02 | 17 | The tag `last-tauri` keeps the last commit with the Tauri app |
| 2027-01-02 | 17 | Coverage: the 95 titles of `e2e/` have a Rust test, 16 of them inside one that covers several. Left out: `the code is shown without ligatures`, because JetBrains Mono NL has none. Two cases that only Vitest covered were added: Run with a dialog open, and Ctrl/Cmd+Enter in the terminal |
| 2027-01-02 | 17 | The executable is now `codearena`. `click.swift` and `scroll.swift` went too: the driver of the window replaces them |

## Global Constraints

- Interface text stays in Spanish, exactly as today; code, tests, commits and docs are in English.
- New packages: only those in spec §5.
- The Tauri app keeps working in every PR until Task 17: `npm run check`, `npm test`, `npm run test:e2e` and its `cargo` checks pass.
- From Task 5 to Task 15, `src/`, `e2e/` and `src-tauri/` do not change, except for fixes.
- Nothing slow on the UI thread: disk, processes and network go through the runtime.
- Every control has an accessible role and label. Text in a `div` is invisible to screen readers: use the kit's text components or set a role and label, and test it. The terminal exposes its visible text as its value.
- Port by reading the `.svelte` file and its tests, never from memory.
- Conventional Commits, without AI attribution. Run the `verify` skill before committing code.
- Push, open PRs and merge only when the user agrees.

## Review Focus

1. The student closes the window or presses ⌘Q right after typing → the last keystrokes are saved (Task 11).
2. The student leaves while a shell is still starting, or a program is flooding the terminal → the shell dies and the app stays responsive (Task 9).
3. The student types accents with dead keys in the terminal and in the editor → `á`, `ñ` and `ü` arrive once and complete (Tasks 1, 9, 11).
4. The student updates from the Tauri version → settings, history, solutions and keys are still there (Task 16).
5. A statement contains raw HTML, a remote image or a `javascript:` link → shown as text or ignored; nothing runs or is requested (Task 11).

---

# Phase 0 — Remaining risks

On `spike/gpui`, in `spike/gpui/`. Throwaway code: it is never merged.

### Task 1: Editor and terminal behave

**Files:** `spike/gpui/src/main.rs`, `spike/gpui/src/terminal.rs`

- [x] **Step 1: Terminal input.** Implement `EntityInputHandler` for `TerminalView`: committed text goes to the shell, composing text is drawn at the cursor
- [x] **Step 2: Terminal selection and mouse.** Drag selects (`alacritty_terminal::selection`), ⌘C copies; programs that ask for the mouse receive clicks and wheel
- [x] **Step 3: Java completion.** A `CompletionProvider` with five words in the editor
- [x] **Step 4: The user tries it** and the answers go into the log:
  - editor: type, ´ + a, ñ, undo, auto-closed brackets, indentation, completion, ⌘C/⌘V, switch Java → TypeScript
  - terminal: ´ + a, ñ, copy and paste, `vim`, `htop` or `top`, `less` with the wheel, window resize
  - VoiceOver (⌘F5): reads the editor's label and content

### Task 2: Platforms, size and decision

**Files:** temporary `.github/workflows/gpui-spike.yml` on the branch

- [x] **Step 1: Build on Windows and Linux.** A job per platform runs `cargo build --release` in `spike/gpui` and prints the binary size. Needs the user's permission to push the branch
- [x] **Step 2: Estimate the size.** Add `reqwest`, `rustls`, `keyring` and `portable-pty` as in `src-tauri/Cargo.toml`, call each once, and note the binary size
- [x] **Step 3: Stop and ask the user.** Present what failed, the size and the platforms. They decide: go on, go on with conditions, or stay on Svelte; and the new size limit

---

# Phase 1 — Shared backend

One PR, two tasks. Students notice nothing.

### Task 3: Workspace and `codearena-core`

**Files:**
- Create: `Cargo.toml` (workspace, with today's `[profile.release]`), `crates/core/Cargo.toml`, `crates/core/src/lib.rs`
- Move with `git mv`: every module of `src-tauri/src/` except `lib.rs`, `main.rs` and the `commands.rs` files; `src-tauri/samples/` and `src-tauri/scripts/` stay until Task 17
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`; the paths that contain `src-tauri/target` in `.github/workflows/{ci,release}.yml`, `README.md`, `.gitignore` and `.claude/skills/verify/SKILL.md` (the workspace builds in `target/`); CI also runs Rust for changes in `crates/` and `Cargo.*`

**Interfaces — Produces:** the modules `ai`, `config`, `environment`, `error`, `execution`, `exercises`, `files`, `progress`, `pty`, `state`, public in `codearena_core`.

- [x] **Step 1: Branch** `refactor/core-crate` from an updated `main`. Note the number of passing Rust tests (`cargo test`): none may be lost
- [x] **Step 2: Move the modules.** `tauri::async_runtime::{spawn, spawn_blocking}` become `tokio::spawn` and `tokio::task::spawn_blocking`; the tests' `block_on` becomes `#[tokio::test]`. In `config/appearance.rs`, `window_colors` and `apply_to_window` stay in `src-tauri`
- [x] **Step 3: Check.** `cargo test --workspace` → the same number of tests as in Step 1. `cargo tree -p codearena-core | grep -i tauri` → nothing
- [x] **Step 4: Commit** `refactor: extract the backend into codearena-core`

### Task 4: `Core` and thin commands

**Files:** Create `crates/core/src/core.rs`; modify every `src-tauri/src/**/commands.rs`, `src-tauri/src/lib.rs`

**Interfaces — Produces:**
```rust
pub struct Paths { pub home: PathBuf, pub documents: Option<PathBuf>, pub config_dir: PathBuf,
                   pub data_dir: PathBuf, pub samples: PathBuf, pub scripts: PathBuf }

pub struct Core { /* … */ }            // interfaces share it as Arc<Core>

impl Core {
    pub fn open(paths: Paths, secrets: Arc<dyn SecretStore>) -> Core;   // what setup_app does today
    pub fn config(&self) -> Config;
    pub async fn run(&self, run: u32, id: String, language: Language, mode: RunMode,
                     timed: Option<Timed>) -> AppResult<RunReport>;
    pub fn cancel_run(&self, run: u32);
    pub async fn export_progress(&self, format: ExportFormat, to: PathBuf) -> AppResult<()>;
    pub async fn set_java_home(&self, dir: PathBuf) -> AppResult<Config>;   // same for node, shell, folder
    pub fn spawn_shell(&self, id: &str, cols: u16, rows: u16,
                       on_output: impl FnMut(Vec<u8>) + Send + 'static,
                       on_exit: impl FnOnce(Option<u32>) + Send + 'static) -> AppResult<PtySessionInfo>;
    pub async fn generate_cases(&self, generation: u32, id: String, count: u8,
                                on_event: impl Fn(GenerationEvent)) -> AppResult<CasesDraft>;
    pub fn shutdown(&self);              // kills every shell, run and generation
}
```
The remaining commands become methods with the same name without its prefix (`exercises_list` → `exercises`, `solution_write` → `write_solution`…) and the same arguments and result. Dialogs stay out: a picker command asks for the path and calls `set_…`.

- [x] **Step 1: Write the failing tests** in `core.rs`, on temporary folders with `MemoryStore`:
```rust
#[tokio::test] async fn open_creates_the_config_and_copies_the_samples()       // 6 exercises listed
#[tokio::test] async fn submitting_records_an_attempt_and_a_submission()       // Node solution; attempts == 1, submissions == 1
#[tokio::test] async fn a_cancelled_run_is_not_a_submission()                  // endless loop, cancel → AppError::Cancelled
#[tokio::test] async fn an_invalid_java_home_leaves_the_config_untouched()
#[tokio::test] async fn shutdown_kills_the_shells()                            // on_exit is called
```
- [x] **Step 2: Run them** (`cargo test -p codearena-core core::`) → they fail to compile
- [x] **Step 3: Move the logic** out of the commands into `Core`, with the tests that were next to it. Each command becomes a call to `Core`
- [x] **Step 4: Verify** with the `verify` skill, including its native step: the real Tauri app runs, submits, opens a terminal and picks a folder
- [x] **Step 5: Commit** `refactor: give the backend one entry point` and open the PR (waiting for the user's permission)

---

# Phase 2 — One screen at a time

### How every screen is done

Tasks 6–15 follow these steps; each task only adds what is its own.

- [ ] **A. Branch** from an updated `main`
- [ ] **B. Port the logic first.** The listed `src/lib/*.ts` become `crates/app/src/logic/*.rs`, and each of their Vitest tests a Rust test with the same inputs and expected values
- [ ] **C. Write the screen's tests.** One `#[gpui_kit::test]` per listed Playwright scenario, same title in `snake_case`, finding elements by role and label. Run → they fail
- [ ] **D. Build the screen** until they pass. In `Root`, its "not available yet" view is replaced by the real screen
- [ ] **E. Check by hand** beside the Tauri app, in dark and light, at 1280×800 and 900×600. Screenshots go in the PR
- [ ] **F. Verify and commit** `feat: add the <screen> to the GPUI app`, update the tables, open the PR

A scenario that only makes sense in a browser is not ported: write the reason in the log.

### Task 5: Shell of the GPUI app

**Files:**
- Create: `crates/app/Cargo.toml`, `crates/app/src/{main,root,backend,theme,assets,shortcuts}.rs`, `crates/app/src/components/{sidebar,logo,dialog}.rs`, `crates/app/src/screens/mod.rs`, `crates/app/src/testing.rs`, `crates/app/assets/{fonts,icons}/`
- Modify: root `Cargo.toml`, `.github/workflows/ci.yml` (Linux packages for GPUI), `.claude/skills/verify/SKILL.md`, `README.md` ("GPUI preview")
- Source: `src/App.svelte`, `Sidebar`, `Logo`, `src/styles/`, `src/lib/{appearance,shortcuts}.ts`

**Interfaces — Produces:**
```rust
// backend.rs — the only door to Core. A GPUI global.
pub struct Backend { pub core: Arc<Core>, /* tokio::runtime::Runtime */ }
impl Backend {
    pub fn core(cx: &App) -> &Arc<Core>;
    /// Runs on Tokio; await the task on the UI thread:
    /// `Backend::call(cx, |core| async move { core.exercises().await })`
    pub fn call<T, F>(cx: &App, work: impl FnOnce(Arc<Core>) -> F) -> Task<AppResult<T>>;
}
// root.rs
pub enum View { List, Progress, Exercise { id: String, minutes: Option<u32> }, Generate }
impl Root { pub fn open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>); }
// theme.rs — one field per token in tokens.css
pub struct Tokens { pub bg: Hsla, pub surface: Hsla, /* … */ }
pub fn tokens(cx: &App) -> Tokens;
pub fn apply(appearance: &Appearance, cx: &mut App);
// Dialogs: the kit's `window.open_dialog` (focus trap, Escape, backdrop, focus returns)
// testing.rs (cfg(test)) — real Core on temporary folders with the six samples
pub struct TestApp { /* window, TempDir */ }   // app.update(cx, |window, cx| …); the core is Backend::core(cx)
pub fn open_app(cx: &mut TestAppContext) -> TestApp;
```

- [x] **Step 1: Branch** `feat/gpui-shell`. Create the crate with binary name `codearena-preview`; folders come from `dirs`, with identifier `app.codearena.desktop.preview`
- [x] **Step 2: Write the failing tests**
```rust
#[test] fn tokens_match_tokens_css()                       // parses src/styles/tokens.css, both themes
#[test] fn shortcuts…                                      // the 6 cases of shortcuts.test.ts
#[gpui_kit::test] fn the_sidebar_marks_the_open_section()
#[gpui_kit::test] fn dialog_keeps_the_focus_and_returns_it()
#[gpui_kit::test] fn closing_the_window_shuts_the_core_down()
```
- [x] **Step 3: Build it.** Window 1280×800, minimum 900×600, created hidden and shown painted. macOS menu with Quit, Edit and Window. Closing the window, ⌘Q and a system quit all end in `Root::before_quit`, which calls `Core::shutdown`. Unported views say "Esta pantalla aún no está disponible en la versión de prueba."
- [x] **Step 4: CI.** The three platforms run clippy and the tests of `crates/app`. `tokens_match_tokens_css` is deleted with the web code in Task 17
- [x] **Step 5: Measure** binary, RAM on the list and cold start; fill in the table. **Stop and ask the user** if start exceeds 1 s or the size goes over the limit
- [x] **Step 6: Verify and commit** `feat: add the GPUI app shell`, and open the PR

### Task 6: Exercise list and start dialog

**Files:** Create `screens/exercise_list.rs`, `components/{start_dialog,difficulty_badge}.rs`, `logic/{exercise_list,timed,environment}.rs`
**Source:** `ExerciseList.svelte`, `StartDialog.svelte`, `DifficultyBadge.svelte`; `lib/{exercise-list,timed,environment}.ts`
**Scenarios:** the 14 in `e2e/exercise-list.spec.ts`

**Interfaces — Produces:** `ExerciseList::new(window, cx)`, which emits `ListEvent`; `Root` creates a new one each time it is shown or the folder changes

- [x] Steps A–F. Column headers expose their sort order; a broken exercise (an invalid `exercise.yaml` in the temporary folder) does not open and shows its details
- [x] The environment warning appears after the first paint and can be closed. Until Task 10, its button opens the "not available yet" view

### Task 7: Progress

**Files:** Create `screens/progress.rs`, `components/menu_button.rs`, `logic/progress_stats.rs`
**Source:** `ProgressScreen.svelte`; `lib/progress-stats.ts`
**Scenarios:** `progress` in `e2e/settings-progress.spec.ts` (7)

- [x] Steps A–F. Dates and numbers keep today's Spanish format. Exporting uses `prompt_for_new_path`, starting in Documents with `codearena-progress.json` or `.yaml`, and then `Core::export_progress`

### Task 8: Settings — general, appearance and AI

**Files:** Create `screens/settings/{mod,general,appearance,ai}.rs`, `logic/ai.rs`
**Source:** `SettingsModal.svelte`, `AppearanceSection.svelte`, `AiSection.svelte`; `lib/ai.ts`
**Scenarios:** `settings` in `e2e/settings-progress.spec.ts` (13)

**Interfaces — Produces:** `enum Section { General, Appearance, Environment, Ai }`, `settings::open(section, on_config_change, on_close, window, cx)`

- [x] Steps A–F. "Entorno" shows "not available yet" until Task 10
- [x] Extra test `a_saved_key_never_returns_to_the_field`: after saving, no element's value contains the key. Tests use `MemoryStore`, never the real keychain
- [x] The connection test runs against a local HTTP server, as in `ai/provider.rs`
- [x] Theme, font and size repaint at once, and are reverted if saving fails (the config folder replaced by a file)

### Task 9: Terminal

**Files:** Create `components/terminal/{mod,grid,keys,shell}.rs`, `logic/terminal_theme.rs`. Start from the spike's `terminal.rs`
**Source:** `Terminal.svelte`; `lib/terminal-theme.ts`
**Scenarios:** the 7 in `e2e/terminal.spec.ts`

**Interfaces — Produces:**
```rust
pub enum Target { Exercise(String), Script { script: Script, tool: scripts::Target } }
impl TerminalView {
    pub fn new(target: Target, on_exit: impl Fn(Option<u32>, &mut Window, &mut App) + 'static,
               window: &mut Window, cx: &mut Context<Self>) -> Self;
}
```

- [x] Steps A–F. Shells come from `Core`, not from `alacritty_terminal::tty`. 5,000 lines of history; fonts with Nerd Font fallbacks, as today
- [x] Extra tests:
```rust
fn composed_text_reaches_the_shell_once()              // "á" from the input handler
fn dropping_the_view_while_starting_kills_the_shell()
fn output_is_acknowledged_after_it_is_processed()      // 5 MB through `cat`: it finishes
fn selecting_copies_the_text()
fn a_paste_over_64_kib_arrives_whole()
fn wide_characters_take_two_cells()
```
- [x] Until Task 11 it is shown under the notice of the exercise view
- [x] With 50 MB of output, the UI thread is never blocked for more than 50 ms (the spike's `report_stalls`: 8 ms)

### Task 10: Settings — environment

**Files:** Create `screens/settings/environment.rs`
**Source:** `EnvironmentSection.svelte`
**Scenarios:** `environment settings` in `e2e/settings-progress.spec.ts` (3); `the environment warning opens the environment settings` in `e2e/exercise-list.spec.ts`

- [x] Steps A–F. Nothing is installed without showing the exact command and a confirmation. Settings cannot close while the script runs, by button, Escape or backdrop. Tests set `CODEARENA_DRY_RUN=1`: they never install anything

### Task 11: Exercise — editor, saving, runs and results

Tasks 11–13 share one branch and one PR.

**Files:** Create `screens/exercise/{mod,header,statement}.rs`, `components/{code_editor,test_results,splitter}.rs`, `logic/{autosave,results,panel_size,java_completion,markdown}.rs`
**Source:** `ExerciseScreen.svelte`, `CodeEditor.svelte`, `TestResults.svelte`, `Splitter.svelte`; the matching `lib/*.ts`
**Scenarios:** `exercise screen` in `e2e/exercise.spec.ts` (19, except the terminal tab), and `shows the error when the exercise cannot be opened`

**Interfaces — Produces:**
```rust
impl CodeEditor {
    pub fn load(&mut self, code: &str, language: Language, …);   // not an edit; clears undo
    pub fn replace(&mut self, code: &str, …);                    // one undoable edit, saved
}
impl ExerciseScreen {
    pub fn new(id: String, minutes: Option<u32>, window: &mut Window, cx: &mut Context<Self>) -> Self;
    /// Saves and stops the run. Err: the code could not be saved, do not leave.
    pub fn leave(&mut self, cx: &mut Context<Self>) -> Task<AppResult<()>>;
}
```

- [x] Steps B–D
- [x] `Root::before_quit` waits for `leave`. If saving fails, the app stays open with the error and a "Salir sin guardar" option
- [x] Extra tests:
```rust
fn quitting_right_after_typing_saves_the_code()
fn quitting_with_a_failed_save_asks_first()
fn loading_a_solution_does_not_save_it()
fn composed_text_reaches_the_editor_once()
fn a_statement_never_runs_html_or_requests_images()   // <script>, <img src=http…>, javascript: link
```
- [x] Panel sizes, kept in `localStorage` today, go to `ui.json` in the data folder. Old sizes are not imported

### Task 12: Exercise — timed mode and history

**Files:** Create `components/attempt_history.rs`, `logic/history.rs`; modify `screens/exercise/mod.rs`
**Source:** `AttemptHistory.svelte`; `lib/history.ts`
**Scenarios:** `history tab` and `timed mode` in `e2e/exercise.spec.ts`, and `without a time limit there is no countdown`

- [x] Steps B–D. Tests move GPUI's clock forward; none waits for real minutes. At 00:00 there is exactly one submission, after any run in progress

### Task 13: Exercise — terminal tab

**Files:** Modify `screens/exercise/mod.rs`
**Scenarios:** `the terminal tab opens a shell in the exercise folder`, `keeps the shell and the editor across tabs`, `kills the shell on leaving`

- [x] Steps B–D. The shell starts when the tab is first opened; changing tab hides it and never ends it
- [x] **Measure** RAM with one terminal and fill in the table. **Stop and ask the user** if it exceeds 100 MB
- [x] Steps E–F for the whole screen (Tasks 11–13)

### Task 14: Generate cases dialog

**Files:** Create `components/{cases_dialog,generation_stream}.rs`, `logic/generation.rs`; modify `screens/exercise/mod.rs`
**Source:** `CasesDraftDialog.svelte`, `GenerationStream.svelte`; `lib/generation.ts`
**Scenarios:** `generate cases` in `e2e/ai.spec.ts` (4)

- [x] Steps A–F, with a local HTTP server that streams the answer. Closing in any phase cancels the generation: the server sees the connection close

### Task 15: Generate exercise

**Files:** Create `screens/generate_exercise.rs`
**Source:** `GenerateExerciseScreen.svelte`
**Scenarios:** `generate exercise` in `e2e/ai.spec.ts` (9)

- [x] Steps A–F. Whether a draft was edited is decided by comparing it with the one received

---

# Phase 3 — Switch and remove Tauri

Starts when every row of the screen table is **done**.

### Task 16: Packaging and real data

**Files:** `crates/app/Cargo.toml` (`[package.metadata.packager]`), `crates/app/src/main.rs`, `.github/workflows/release.yml`, `docs/release.md`

- [x] **Step 1: Write the failing test** `data_written_by_the_tauri_app_opens`: a fixture with `config.json`, `progress.json` and the attempts written by today's app → the same settings, submissions and attempts
- [x] **Step 2: Same identity.** Binary `codearena`, product `CodeArena`, identifier `app.codearena.desktop`, same icons and minimum macOS 11 (raise it only if GPUI needs it, and log it). Check that `dirs` gives the same folders as Tauri on the three platforms
- [x] **Step 3: Package** with `cargo-packager`: `.app` and `.dmg`, an installer for Windows, `.deb` and AppImage for Linux, with `samples/` and `scripts/` as resources
- [x] **Step 4: Update test on macOS.** Back up the user's real config and data folders first, **with their permission**. Open the packaged GPUI app over them: settings, history, solutions and the AI key status are right. macOS may ask once for access to the key, because the app is a different program
- [x] **Step 5: Measure** and fill in "GPUI final" and `docs/performance.md`
- [x] **Step 6: The user uses it** for real for as long as they want. **Stop here until they say that Tauri can go**
- [x] **Step 7: Commit** `feat: package the GPUI app as CodeArena` and open the PR

### Task 17: Remove Tauri and the web code

**Files:**
- Move: `src-tauri/{samples,scripts,icons}` → `crates/app/`
- Delete: `src-tauri/`, `src/`, `e2e/`, `visual/`, `index.html`, `package.json`, `package-lock.json`, `vite.config.ts`, `svelte.config.js`, `playwright*.config.ts`, `tsconfig*.json`, `.claude/skills/verify/mock-script.mjs`, and the test `tokens_match_tokens_css`
- Modify: `Cargo.toml`, both workflows, `.gitignore`, `.vscode/`, `.claude/skills/verify/`

- [x] **Step 1: Tag** the last commit with the Tauri app (`last-tauri`), with the user's permission, so it can be recovered
- [x] **Step 2: Check coverage.** Every scenario of `npx playwright test --list` has its Rust test or a reason in the log
- [x] **Step 3: Move, delete and fix** what refers to those paths. CI keeps Node and Java: the solutions of the tests need them
- [x] **Step 4: Check.** `git grep -ilE 'tauri|svelte|webview|playwright'` → only historical documents. `cargo tree --workspace | grep -iE 'tauri|wry'` → nothing. CI is green on the three platforms
- [x] **Step 5: Commit** `chore: remove Tauri and the web interface`

### Task 18: Documentation

**Files:** `README.md`, `docs/release.md`, `docs/performance.md`, `docs/superpowers/specs/2026-11-19-codearena-design.md` (stack, modules, security, size limit), `.claude/skills/verify/SKILL.md`, `.github/pull_request_template.md`

- [x] **Step 1: Update** requirements (no Node to build), commands, packages and the `verify` skill (`measure-ram.sh` adds only one process)
- [x] **Step 2: Follow the README** on a clean clone: it builds and starts
- [x] **Step 3: Commit** `docs: describe the GPUI app` and open the PR with Task 17
- [ ] **Step 4: Ask the user** whether to delete the branches `spike/gpui` and `refactor/react-migration`
