# Phase 9 — Polish and Build Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** CodeArena is finished for a first unsigned release: light theme and appearance settings, keyboard shortcuts, the minor issues deferred by earlier phases closed, app icons, GitHub Actions that test on and package for macOS, Windows and Linux without code signing (ready to add it), and the performance targets verified on a release build.

**Architecture:** Appearance settings live in `config.json` and are applied in Rust before the window is shown (no dark flash in light mode) and in the frontend through `data-theme` and CSS tokens (the light token set already exists in `src/styles/tokens.css`). CI is two workflows: `ci.yml` (tests on every push/PR, three OS) and `release.yml` (tag `v*` → `tauri-action` builds draft-release artifacts, unsigned).

**Tech Stack:** Tauri 2 window API (`set_theme`, `set_background_color`, `show`), CSS variables, `@xterm/addon-unicode11`, `tauri icon`, GitHub Actions with `tauri-apps/tauri-action`.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§3 performance, §6 TS limitation note, §7 theme, §7.4 Settings, §12 phase 9, §13 identity).

**Phase 8 (AI) is postponed:** this plan runs right after Phase 7 and nothing in it depends on AI code. The first release has no AI buttons and no AI Settings section.

## Global Constraints

- Performance targets (§3): binary < 15 MB, idle RAM < 100 MB with one terminal (physical footprint), cold start < 1 s — enforced on macOS, measured and reported on Windows and Linux.
- No code signing or notarisation now; the configuration and docs leave clear places to add it (secrets names, `tauri.conf.json` keys).
- Release profile unchanged (`lto`, `codegen-units = 1`, `opt-level = "s"`, `strip`, `panic = "abort"`).
- English artifacts; Spanish UI. Small commits, no attribution lines.
- Every deferred item in Task 4 is first checked against the current code: if it no longer applies, note "already fixed by <commit>" in the commit message of the batch instead of changing code.

## Review Focus

- Light theme must be readable everywhere, including the editor, terminal, Markdown statement, badges, results table and Settings — and starting the app in light mode must not flash dark → manual checklist in Task 1 and test `window_colors_follow_theme` (Task 1).
- "Sistema" theme must follow the OS when it changes while the app is open → manual check in Task 1.
- Shortcuts must not steal keys the editor or terminal need (Ctrl+Enter inside xterm, Cmd+, inside CodeMirror) and must be ignored while a modal is open → tests in Task 2.
- A CI run must fail when tests fail on any OS, and Linux builds need the WebKitGTK packages installed → Task 6 workflow reviewed by running it on a branch.
- An upgraded `config.json` from Phases 1–8 must load with the new appearance fields defaulted → test `old_config_gets_default_appearance` (Task 1).

---

### Task 1: Appearance settings and light theme

**Files:** Modify `src-tauri/src/config/mod.rs`, `config/commands.rs`, `src-tauri/src/lib.rs` (setup), `src-tauri/tauri.conf.json` (`"visible": false`, `theme` removed), `src/styles/tokens.css`, `src/lib/terminal-theme.ts` (+ test), `src/components/CodeEditor.svelte`, `src/components/Terminal.svelte`, `src/components/SettingsModal.svelte` (section "Apariencia"), `src/App.svelte`, `src/main.ts`.

**Interfaces:**
- `Config` gains `#[serde(default)] pub appearance: Appearance { theme: Theme /* system | dark | light, default dark */, mono_font (rename monoFont): MonoFont /* jetbrains | system, default jetbrains */, font_size (rename fontSize): u8 /* 11–24, default 14 */, shell: Option<PathBuf> }`.
- `pub fn window_colors(theme: Theme, os_dark: bool) -> (tauri::Theme, tauri::window::Color)` — dark `#0E1014`, light = the light `--bg` token value; `system` follows `os_dark`.
- Setup: read config, `window.set_theme(...)`, `window.set_background_color(...)`, then `window.show()` after the first page load (`on_page_load` Finished) with a 1 s fallback timer so a failed load still shows the window.
- Commands `config_set_appearance(appearance) -> Config` (validates range; shell must be an executable file, picked with `config_pick_shell() -> Option<Config>`) and the frontend applies `document.documentElement.dataset.theme` immediately; for `system` it listens to `matchMedia('(prefers-color-scheme: dark)')` and Tauri's `onThemeChanged`.
- `terminal-theme.ts`: `export function terminalTheme(mode: 'dark' | 'light'): ITheme` (light ANSI colours with ≥ 4.5:1 contrast on the light background for the normal colours); CodeMirror theme switched through a `Compartment`.
- `pty/shell.rs`: `default_shell(override: Option<&Path>)`.
- [ ] **Step 1: Failing tests:** Rust `old_config_gets_default_appearance`, `font_size_out_of_range_is_rejected`, `window_colors_follow_theme`; Vitest `light_terminal_colours_have_contrast` (contrast ratio helper, all 8 normal colours ≥ 4.5 except black/white which are checked against their use), `theme_attribute_for_system_mode`.
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Manual checklist (light theme, every screen):** list, Mi progreso, exercise (statement, editor, results with passed/failed/hidden, compile error, program output), terminal (`ls --color`, a Nerd Font prompt), Settings (all sections), confirmation dialogs (install); start in light → no dark flash; switch the OS appearance with "Sistema" selected → the app follows.
- [ ] **Step 6: Commit** — `feat: appearance settings`, `feat: window colours follow the theme`, `feat: light editor and terminal themes`, `feat: shell override`.

### Task 2: Keyboard shortcuts

**Files:** Create `src/lib/shortcuts.ts` (+ test); modify `src/App.svelte`, `src/screens/ExerciseScreen.svelte`, `src/components/Sidebar.svelte`, button tooltips (`title`) for Ejecutar/Enviar/Ajustes.

**Interfaces:** `export type Action = 'run' | 'submit' | 'settings' | 'togglePanel'`; `export function actionFor(e: KeyboardEvent, ctx: { mac: boolean; modalOpen: boolean; inTerminal: boolean }): Action | null` — `Mod+Enter` → run, `Mod+Shift+Enter` → submit, `Mod+,` → settings, `Mod+J` → togglePanel (existing behaviour, moved here); `Mod` = Cmd on macOS, Ctrl elsewhere; returns null when `modalOpen`, and for anything but `settings` when `inTerminal` and not macOS (Ctrl combinations belong to the shell).
- [ ] **Step 1: Failing tests:** `mod_enter_runs`, `mod_shift_enter_submits`, `ctrl_enter_in_terminal_on_linux_goes_to_the_shell`, `cmd_enter_in_terminal_on_mac_runs`, `nothing_while_a_modal_is_open`.
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** — `feat: keyboard shortcuts`.

### Task 3: App icons

**Files:** Create `src-tauri/icons/app-icon.svg` (the sidebar `</>` mark, accent colour on the dark surface, rounded square, 1024 px viewBox); regenerate `src-tauri/icons/*` with `npx tauri icon src-tauri/icons/app-icon.svg`.
- [ ] **Step 1:** Generate; check the Dock icon, the `.app` and the window in a `--bundles app` build; `.app` size grows < 0.5 MB.
- [ ] **Step 2: Commit** — `feat: app icon`.

### Task 4: Deferred minors

One commit per line unless noted; each with a test when the behaviour is testable.

- [ ] Progress: refuse to rewrite a `progress.json` whose `version` is newer than 1 ("Tu historial es de una versión más nueva de CodeArena…"); test `newer_progress_version_is_not_rewritten`.
- [ ] I/O errors shown in Spanish with context: `AppError::Io` messages wrapped at the call sites that reach the UI (save solution, record progress, export, create exercise) as "No se pudo <acción>: <detalle del sistema>"; test on `record` with an unwritable dir.
- [ ] List "N de M resueltos" and Mi progreso use one rule (exercises without errors) and `ExerciseList` uses `progress-stats` helpers instead of its own `statusOf` (one commit; Vitest).
- [ ] History table: latest 50 rows with "Ver más"; column "Fecha"; dates older than this year show the year (`16 nov 2025`); export menu closes on `focusout` outside it.
- [ ] Results: `aria-live` only on the summary line, not the whole table; tabs use `role="tablist"`/`role="tab"`/`aria-selected` with arrow-key navigation; `aria-controls` ids sanitised.
- [ ] Execution: leaving the exercise screen during a run cancels it (kill the process group; `solution_run` gets a cancel token: a clonable flag registered per run id in managed state, with a `solution_cancel(run)` command); `System.exit` / `process.exit` during a run reports "El programa terminó antes de completar los casos" instead of an unexplained not-run list; a TS top-level runtime error gets its own title.
- [ ] TypeScript limitation (§6): when Node reports `ERR_UNSUPPORTED_TYPESCRIPT_SYNTAX` (enum, namespace, parameter properties), add the hint "Node ejecuta TypeScript sin compilar: `enum` y `namespace` no están permitidos; usa uniones de literales u objetos."; the same note appears under Node in Settings › Entorno.
- [ ] Terminal: `@xterm/addon-unicode11` (activated, lazy with WebGL); `screenReaderMode` follows the OS setting; Channel callbacks unregistered on unmount; `kill_all` only for the main window's sessions on its `Destroyed`.
- [ ] Exercises: YAML 1.1 values (`yes`, `no`, `on`, `off`, `007`) in `expected`/`input` produce a hint "en YAML 1.2 escribe true/false o el número sin ceros a la izquierda"; symbolic links in `samples/` copied as their targets; `fish` shell: tool lookup falls back to `sh -lc` when `$SHELL` is fish.
- [ ] Config: `config.json` save goes through `write_atomic` (with fsync) everywhere; `Cargo.toml` `license` and `repository` (`https://github.com/leopohf/CodeArena`) filled in — license chosen by the user (ask; leave a TODO-free placeholder only if they defer).
- [ ] Verify each item that "already applies" against the code first (Global Constraints).

### Task 5: CI — tests on three platforms

**Files:** Create `.github/workflows/ci.yml`.

**Contents:** on `push` and `pull_request`; matrix `macos-latest`, `windows-latest`, `ubuntu-22.04`; steps: checkout, Node 24 (`actions/setup-node`, npm cache), Rust stable (`dtolnay/rust-toolchain`), `Swatinem/rust-cache` (workspace `src-tauri`), Linux packages `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`, Temurin 21 (`actions/setup-java`) so execution tests run, `npm ci`, `npm run check`, `npm test`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; on Windows also `pwsh -NoProfile -File src-tauri/scripts/check.ps1` (exit 0 expected) and `install.ps1 -Tool node` with `CODEARENA_DRY_RUN=1` (output contains `winget install`). Tests that need a display or a PTY are skipped on CI only where they already are; Windows-specific failures found here are fixed in this task.
- [ ] **Step 1:** Write the workflow; push the branch; the run passes on all three OS (fix what fails, one commit per fix).
- [ ] **Step 2: Commit** — `ci: tests on macOS, Windows and Linux`.

### Task 6: Release packaging, unsigned

**Files:** Create `.github/workflows/release.yml`, `docs/release.md`; modify `src-tauri/tauri.conf.json` (`bundle.targets`: `app`, `dmg`, `msi`, `nsis`, `deb`, `appimage`; `bundle.macOS.signingIdentity: null`, `bundle.windows.certificateThumbprint: null`).

**Contents:** on tag `v*` and `workflow_dispatch`; matrix macOS (`--target aarch64-apple-darwin` and `--target x86_64-apple-darwin`), Windows, Ubuntu 22.04; `tauri-apps/tauri-action` creating a **draft** GitHub release with the artifacts; a final job prints each artifact's size and the main binary size into the job summary. `docs/release.md`: how to cut a release (bump `version` in `tauri.conf.json`, `Cargo.toml`, `package.json`; tag), what unsigned means for students (macOS: right-click › Abrir / `xattr -dr com.apple.quarantine`; Windows SmartScreen "Más información › Ejecutar de todas formas"), and the exact secrets and config keys to add signing later (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`; Windows certificate thumbprint / Azure Trusted Signing).
- [ ] **Step 1:** Write; run with `workflow_dispatch` on the branch; download the artifacts and launch the macOS one locally.
- [ ] **Step 2: Commit** — `ci: unsigned release builds for three platforms`, `docs: release guide`.

### Task 7: Performance verification and wrap-up

- [ ] Release build on macOS: binary, `.app`, cold start (5 runs), RAM footprint idle on the list, on an exercise, with the terminal open (`.claude/skills/verify/measure-ram.sh`); all within targets or explained.
- [ ] Windows and Linux: binary and package sizes from the release run; RAM/start-up measured if a machine is available, otherwise marked "not measured".
- [ ] Update `docs/performance.md` (phase 9 rows) and the spec's status line; full `verify` skill run.
- [ ] Final whole-branch review; then propose merging `diseno-codearena` into `main` (user's decision).

---

## Outcome

Verified in the app on 2026-11-20 (macOS):
- Apariencia section; light theme on the list, Settings, exercise and terminal (ANSI colours readable, Nerd Font prompt);
- "Sistema" follows a live macOS switch;
- ⌘↵ runs from the editor without inserting a line, and ⌘J toggles the panel;
- Unicode 11 emoji widths.

Release build: binary 5.1 MB, `.app` 5.2 MB, start 0.65–0.91 s. RAM: 73–77 MB on the list, 92 MB on an exercise, 108–112 MB with a terminal (see `docs/performance.md`).

Found while verifying and fixed:
- the black xterm viewport strip in light mode;
- showing the window on page load cost about 0.3 s of start-up;
- the PowerShell scripts replaced PATH instead of extending it.

Fixed after the final review:
- a dark frame before a light page at start;
- "Sistema" right after switching to it;
- three Windows CI problems (unix-only helpers, execution tests silently skipped).

**CI (Task 5):** green on macOS, Windows and Linux (run 44769167527, commit 9be2f06) after fixing Windows-only problems: unix-only code left unused, a test that created `C:x` folders, and real-toolchain tests timing out when run in parallel on small runners (now serialized).

**Release (Task 6): postponed** (2026-11-20, user's decision). For now the project is downloaded and built from source by each person. `release.yml` and `docs/release.md` stay in the repository for later; the workflow only runs on a `v*` tag and was never run (GitHub had not registered it for manual runs).

Deferred minors:

- A cancel sent before the run is registered is lost; run ids restart at 1 after a page reload.
- Editor line height is fixed at 24px (cramped near font size 24).
- Some Spanish I/O texts are too specific ("para escribir ahí", "la carpeta no existe"); exercise reads and the progress folder creation still show the system's English text.
- With "Sistema", the native window background does not follow later OS changes (visible only on resize).
- xterm's screen-reader mode stays off (a page cannot detect an active screen reader).
- Phase 7's deferred minors other than the list remount remain open.
