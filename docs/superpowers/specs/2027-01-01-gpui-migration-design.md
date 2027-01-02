# GPUI Migration Design

- **Date:** 2027-01-01
- **Status:** approved (2027-01-01)
- **Plan:** [`../plans/2027-01-01-gpui-migration.md`](../plans/2027-01-01-gpui-migration.md)
- **Replaces:** the [React migration](2026-12-29-react-migration-design.md), which is not merged

## 1. Intent

Replace the web interface (Svelte in a Tauri webview) with a native one written
in Rust with [GPUI](https://gpui.rs). Each screen is migrated independently.
When no web screen is left, Tauri, Node and the web code are removed.

**Why:** memory. The goal is under 100 MB with one terminal open. Measured on
the same Mac (physical footprint, one terminal open):

| Svelte | React | GPUI spike |
|---|---|---|
| 127–136 MB | 144–150 MB | 43–50 MB (62–65 MB after printing 50 MB of text) |

The spike has one screen and no backend, so the finished app will use more.

### Goals

- Every feature of today's app is kept.
- RAM under 100 MB with one terminal; cold start under 1 s.
- `main` always holds a complete app students can use.
- One screen, one pull request. A screen can be reviewed, merged or postponed
  without blocking the others.

### Non-goals

- New features or a redesign. The layout, colours and Spanish text stay the
  same; text rendering will not be pixel-identical.
- Mixing Svelte and GPUI screens in one window (see §3).
- Android, iOS or web builds.

### Anti-goals

- Losing a student's code, history or settings.
- Leaving a shell, run or AI generation alive after its screen closes.
- Removing Tauri before the GPUI app covers every feature.

## 2. Current state

- The backend (~12,600 lines of Rust in `src-tauri/src/`) barely depends on
  Tauri: the `commands.rs` files, `lib.rs`, `blocking.rs`, and a few lines in
  `ai/cancel.rs`, `ai/generate.rs`, `config/appearance.rs` and
  `progress/attempts.rs`.
- Some behaviour lives **inside** the commands and has to move with the
  backend: recording attempts and submissions, revealing hidden cases, and
  native file dialogs.
- The interface is 20 Svelte files plus `src/lib/` (tested TypeScript).
- 96 Playwright tests describe the interface. They cannot drive GPUI, but each
  one is a requirement: this is the checklist for every screen.

## 3. Approaches

| Approach | Trade-off |
|---|---|
| **Two apps on one backend (chosen)** | The GPUI app grows screen by screen on `main` while the Tauri app keeps working unchanged. Nothing is thrown away. Until the end the GPUI app is a preview with missing screens, and both interfaces are in the repository |
| One app, with the web screens in a webview inside the GPUI window | Mixed screens in one app, but needs a temporary replacement for Tauri's IPC, CSP and events, and keeps the webview's memory until the last screen |
| Tauri and GPUI in one process | Both want to own the main thread's event loop. Not tried; high risk for temporary code |
| Rewrite everything on one branch | No preview app, but nothing merges until the end |

**Consequence:** a Svelte screen is not deleted when its GPUI version is done,
because the Tauri app still needs it. All of them go together in the last
phase. A table in the plan tracks which screens are ported.

## 4. Architecture

```
Cargo.toml          workspace (profiles move here)
crates/core/        codearena-core: today's backend, without Tauri
crates/app/         codearena-app: the GPUI interface
src-tauri/          thin Tauri commands over codearena-core (removed at the end)
src/, e2e/, visual/ web interface and its tests (removed at the end)
```

- **`codearena-core`** exposes one struct, `Core`, which owns the config, the
  progress and attempt stores, runs, terminals, generations and keys. Its
  methods do what the commands do today. It never opens dialogs or windows.
- **Tauri commands** become one-line calls to `Core`, so the existing 96
  Playwright tests and the Rust tests keep guarding that app.
- **The GPUI app** calls `Core` directly: no IPC or serialization. `Core` needs
  Tokio (AI requests, blocking work), so the app owns one Tokio runtime; GPUI
  tasks await its results and update the interface on the main thread.
- **Terminal:** `codearena-core`'s `PtyManager` keeps starting shells (login
  environment, process-group kill, flow control). `alacritty_terminal` only
  interprets the output and holds the grid.

## 5. Decisions

| Topic | Decision |
|---|---|
| UI packages | `gpui-kit` 1.2 (GPUI 0.3, components, editor, tests), `gpui_platform` 0.3, `alacritty_terminal` 0.26 |
| Versions | Pinned by `Cargo.lock`; GPUI is before 1.0, so it is upgraded on purpose, in its own PR |
| Other new packages | `dirs` (folders Tauri provided). Packaging: `cargo-packager` and its resource resolver |
| Metal shaders | Compiled at launch (`runtime_shaders`), so contributors do not need full Xcode |
| Fonts | Inter and JetBrains Mono as static TTF (the app has WOFF2 today), with their OFL licences |
| Icons | Only the SVGs in use, not a whole icon set |
| Tests | `gpui_kit::test` in a headless window, against a real `Core` on temporary folders. No fake backend |
| Preview data | The preview keeps its own config and history (`app.codearena.desktop.preview`), so two running apps cannot overwrite each other's files. It switches to `app.codearena.desktop` in the last phase |
| Exercises folder | The default is the same folder in both apps, so solutions can be compared. Do not edit the same exercise in both at once: the last save wins |
| Feature freeze | While the migration lasts, the web interface only gets fixes |
| React branch | `refactor/react-migration` is not merged. It stays until the user asks to delete it |

### Binary size

The original design sets a 15 MB limit, which GPUI cannot meet: the spike with
today's backend linked measures 18.2 MB on macOS, 18.1 MB on Windows and
29.8 MB on Linux. **The user set the limit at 30 MB, enforced on macOS only**
(2027-01-01); Windows and Linux are measured and reported. Today's binary is
6.6 MB.

## 6. What must be kept

The inventory in [§5 of the React design](2026-12-29-react-migration-design.md#5-what-must-be-kept)
still applies, by file and by command. Differences in GPUI:

| Today | In GPUI |
|---|---|
| CodeMirror | `gpui-kit`'s `Editor` with Tree-sitter for Java and TypeScript |
| Java completion (`java-completion.ts`) | A `CompletionProvider` with the same words |
| xterm.js | Own terminal view (from the spike) |
| `marked` + DOMPurify | The kit's Markdown `TextView`. Raw HTML is never run, and remote images are never requested |
| ARIA roles and labels | GPUI's AccessKit roles and labels |
| Native `<select>`, file inputs, Tauri dialogs | The kit's `Select`; `prompt_for_paths` and `prompt_for_new_path` |
| CSP and Tauri capabilities | Not needed: there is no web page |
| ⌘R reload kills shells | Not needed: there is no page to reload |

### Where a literal translation breaks something

1. **Work that outlives its screen.** Dropping a GPUI `Task` stops the waiting,
   not the Tokio work. Leaving a screen must cancel the run or generation, kill
   the shell and save the code explicitly.
2. **A shell still starting** when its screen closes must be killed when it
   arrives.
3. **Flow control.** `PtyManager` stops reading after 1 MB without
   acknowledgement: the view acknowledges after the grid has processed it.
4. **Blocking the UI thread.** Anything that touches disk, processes or the
   network goes through the runtime.
5. **Loading a document is not an edit:** it must not trigger autosave.
   Restoring an attempt is one undoable edit.
6. **Shortcuts.** ⌘↵ and ⇧⌘↵ must win over the editor; outside macOS, Ctrl
   combinations in the terminal belong to the shell.
7. **Dead keys and input methods** (´ + a → á) need an `EntityInputHandler` in
   the terminal. Key events alone are not enough.
8. **Quitting** has three paths: closing the window, ⌘Q and the system. All
   three save pending code and kill the shells.

## 7. Risks

| Risk | How it is handled |
|---|---|
| Not tried in the spike: typing in the editor, completion, dead keys, text selection, mouse, VoiceOver, Windows, Linux | Phase 0 tries them first. **The user decides whether to go on** |
| GPUI before 1.0, breaking changes | Versions pinned; upgrades in their own PR |
| `gpui-kit` is a third-party library | Only used inside `crates/app` |
| No pixel comparison with the current app | Each screen is reviewed side by side with the Tauri app, in dark and light |
| Two interfaces to maintain for a while | Feature freeze |

Open PR #10 (pnpm) only affects the web tooling, which ends up removed; the user
decides whether it is still worth merging.

## 8. Acceptance

- Every row of the plan's screen table is done, and every one of the 96
  Playwright scenarios has a Rust test or a written reason.
- On macOS, with one terminal open: RAM under 100 MB. Cold start under 1 s.
  Binary under the agreed limit.
- The tests pass on macOS, Windows and Linux.
- An existing student's settings, history, solutions and keys are still there
  after updating.
- `git grep -il tauri` and `git grep -il svelte` list only historical notes.
  `package.json` no longer exists.
