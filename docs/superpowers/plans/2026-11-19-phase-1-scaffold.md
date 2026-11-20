# Phase 1 — Scaffold Implementation Plan

> Historical plan (executed). Identifiers, paths, test names and commit messages are kept as they were at the time; the code was translated to English in phase 3 and the on-disk format to English after phase 2.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri 2 + Svelte 5 + TypeScript project called `codearena` that opens an empty window titled "CodeArena", with the design's visual tokens, a strict CSP, minimal capabilities and an optimised release profile.

**Architecture:** Plain Svelte 5 frontend on Vite (no SvelteKit: less weight and no router, which we do not need yet) at the repo root; Rust backend in `src-tauri/` created with `tauri init`. Fonts are bundled locally (no Google Fonts: the CSP does not allow network access and the app must work offline).

**Tech Stack:** Rust (rustup, edition 2021), Tauri 2.12, `@tauri-apps/cli` 2.12, Svelte 5, Vite, TypeScript, `@fontsource-variable/inter`, `@fontsource-variable/jetbrains-mono`.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md`

## Global Constraints

- Product name: `CodeArena`; package/crate: `codearena`; identifier: `app.codearena.desktop`.
- Tauri 2 only (capabilities/permissions; no Tauri 1 API, no `allowlist`).
- Rust edition 2021.
- Release profile: `lto = true`, `codegen-units = 1`, `opt-level = "s"`, `strip = true`, `panic = "abort"`.
- No UI libraries; hand-written CSS with tokens as CSS variables. Dark theme by default, light optional.
- Strict CSP: the UI makes no network requests (the AI is called from Rust).
- Small commits: one per "Commit" step; messages in Spanish with a conventional prefix (`chore:`, `feat:`, `docs:`).
- Work on the `diseno-codearena` branch.

## Review Focus

- Window with empty content in the dark theme: there must be no white flash on startup → `body` with the token background and the window's `backgroundColor` set in `tauri.conf.json`.
- The CSP breaks Vite HMR in `tauri dev` unless it allows `ws://localhost:*` in development → use a separate `devCsp` (Task 3, verified by starting `tauri dev` with no CSP errors in the console).
- Fonts that fail to load because of the CSP (`font-src`) → manual check in Task 4.
- `prefers-color-scheme: light` must not change the theme: dark is the default and light is only enabled by a setting (`data-theme="light"`) → manual check in Task 4.
- A release build that misses the size target: measure and record the baseline in Task 5 (not blocking in this phase).

---

### Task 1: Install the Rust toolchain

**Files:** none (machine environment).

- [ ] **Step 1: Install rustup (default profile, stable toolchain)**

Run: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile default`

- [ ] **Step 2: Verify**

Run: `source "$HOME/.cargo/env" && rustc --version && cargo --version`
Expected: `rustc 1.9x.x` and `cargo 1.9x.x` (any stable ≥ 1.85).

There is no commit in this task.

### Task 2: Svelte 5 + TypeScript frontend with Vite

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `tsconfig.app.json`, `tsconfig.node.json`, `svelte.config.js`, `index.html`, `src/main.ts`, `src/App.svelte`, `src/vite-env.d.ts`, `.gitignore`
- Delete (from the template): `src/lib/Counter.svelte`, `src/assets/`, `public/vite.svg`, `src/app.css`

- [ ] **Step 1: Generate the template in a temporary directory and move it to the root**

Run: `npm create vite@latest codearena -- --template svelte-ts` inside the scratchpad, copy its contents to the repo root (without overwriting `docs/`), and `npm install`.

- [ ] **Step 2: Clean up the template**

`package.json`: `"name": "codearena"`, `"private": true`, `"version": "0.1.0"`. Delete the sample files listed above. `index.html`: `<html lang="es">`, `<title>CodeArena</title>`, no Vite favicon. `App.svelte`: an empty `<main></main>`. `vite.config.ts`: add `clearScreen: false`, `server: { port: 1420, strictPort: true }`, `envPrefix: ['VITE_', 'TAURI_ENV_']`, `build: { target: 'es2022' }`. `.gitignore`: the template's + `src-tauri/target/`.

- [ ] **Step 3: Verify types and build**

Run: `npm run check && npm run build`
Expected: `svelte-check found 0 errors and 0 warnings` and `dist/` generated without errors.

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "chore: scaffold frontend Svelte 5 + TypeScript con Vite"
```

### Task 3: Tauri 2 backend

**Files:**
- Create: `src-tauri/` (via `tauri init`): `Cargo.toml`, `build.rs`, `src/main.rs`, `src/lib.rs`, `tauri.conf.json`, `capabilities/default.json`, `icons/`
- Modify: `package.json` (devDependency `@tauri-apps/cli`, script `"tauri": "tauri"`; dependency `@tauri-apps/api`)

**Interfaces:**
- Produces: `codearena_lib::run()` in `src-tauri/src/lib.rs`, called from `main.rs`. Later phases register commands on the `tauri::Builder` in `run()`.

- [ ] **Step 1: Install the CLI and the API**

Run: `npm i -D @tauri-apps/cli@^2 && npm i @tauri-apps/api@^2`

- [ ] **Step 2: Initialise Tauri**

Run: `npx tauri init --ci --app-name CodeArena --window-title CodeArena --frontend-dist ../dist --dev-url http://localhost:1420 --before-dev-command "npm run dev" --before-build-command "npm run build"`

- [ ] **Step 3: Adjust `src-tauri/Cargo.toml`**

`[package] name = "codearena"`, `edition = "2021"`, `[lib] name = "codearena_lib"`, `crate-type = ["staticlib", "cdylib", "rlib"]`. Remove `tauri-plugin-log` and any plugin the init adds. Add:

```toml
[profile.release]
lto = true
codegen-units = 1
opt-level = "s"
strip = true
panic = "abort"
```

- [ ] **Step 4: Adjust `tauri.conf.json`**

- `productName: "CodeArena"`, `version: "0.1.0"`, `identifier: "app.codearena.desktop"`.
- `main` window: `title: "CodeArena"`, `width: 1280`, `height: 800`, `minWidth: 900`, `minHeight: 600`, `backgroundColor: "#0E1014"`.
- `app.security.csp`: `"default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost"`.
- `app.security.devCsp`: the same but with `connect-src ipc: http://ipc.localhost ws://localhost:1420`.
- `app.withGlobalTauri: false`.

(`style-src 'unsafe-inline'` is needed because Svelte and xterm.js apply inline styles.)

- [ ] **Step 5: Minimal capabilities**

`src-tauri/capabilities/default.json`: `identifier: "default"`, `windows: ["main"]`, `permissions: ["core:default"]`. Nothing else in this phase.

- [ ] **Step 6: `lib.rs` without plugins**

`pub fn run()` builds `tauri::Builder::default()` and calls `.run(tauri::generate_context!())`, ending with `.expect("error al iniciar CodeArena")`. `main.rs` keeps `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` and calls `codearena_lib::run()`.

- [ ] **Step 7: Verify compilation and tests**

Run: `cd src-tauri && cargo check && cargo test`
Expected: compiles without warnings; `test result: ok. 0 passed`.

- [ ] **Step 8: Verify startup**

Run: `npm run tauri dev`
Expected: a window titled "CodeArena" opens, dark background, no CSP errors in the webview console (DevTools via right click → Inspect). Closing the window ends the process.

- [ ] **Step 9: Commit (two commits)**

```bash
git add package.json package-lock.json && git commit -m "chore: añade CLI y API de Tauri 2"
git add src-tauri && git commit -m "feat: backend Tauri 2 con CSP estricta, capabilities mínimas y perfil release"
```

### Task 4: Visual tokens and local fonts

**Files:**
- Create: `src/styles/tokens.css`, `src/styles/base.css`
- Modify: `src/main.ts` (import styles and fonts), `package.json`

- [ ] **Step 1: Install fonts**

Run: `npm i @fontsource-variable/inter @fontsource-variable/jetbrains-mono`

- [ ] **Step 2: `src/styles/tokens.css`**

Variables in `:root` (dark, the design's values) and redefined in `:root[data-theme="light"]`. No `prefers-color-scheme`: the theme is decided by the setting.

| Token | Dark | Light |
|---|---|---|
| `--bg` | `#0E1014` | `#F7F8FA` |
| `--bg-sidebar` | `#13161C` | `#EEF0F4` |
| `--surface` | `#161920` | `#FFFFFF` |
| `--surface-raised` | `#1D212A` | `#F1F3F7` |
| `--selected` | `#1F2633` | `#E3EAF6` |
| `--border` | `#2A2F3A` | `#D5DAE3` |
| `--border-strong` | `#343A47` | `#C2C8D3` |
| `--divider` | `#22262F` | `#E4E7EC` |
| `--text` | `#E7E9EE` | `#14171C` |
| `--text-soft` | `#C9CED8` | `#353B47` |
| `--text-muted` | `#A0A8B8` | `#5A6272` |
| `--text-faint` | `#5D6575` | `#8A92A2` |
| `--accent` | `#7AB4FF` | `#1F5FBF` |
| `--on-accent` | `#0E1014` | `#FFFFFF` |
| `--ok` / `--ok-bg` / `--ok-text` | `#4FD18B` / `#143224` / `#6FE0A2` | `#1E8A52` / `#DDF3E6` / `#14663B` |
| `--warn` / `--warn-bg` / `--warn-text` | `#F2B45A` / `#3A2C12` / `#F5C46F` | `#B26A00` / `#FBEBD0` / `#7A4A00` |
| `--err` / `--err-bg` / `--err-text` | `#FF8A7A` / `#3D1A18` / `#FF9C8F` | `#C4372B` / `#FBE0DC` / `#9A2A20` |
| `--terminal-bg` | `#0A0C0F` | `#FFFFFF` |

Plus: `--font-ui: "Inter Variable", system-ui, sans-serif`, `--font-mono: "JetBrains Mono Variable", ui-monospace, monospace`, `--radius: 8px`, `--radius-lg: 12px`.

- [ ] **Step 3: `src/styles/base.css`**

Global `box-sizing: border-box`; `html, body { margin: 0; height: 100%; background: var(--bg); color: var(--text); font-family: var(--font-ui); font-size: 14px; }`; `#app { height: 100%; }`; `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }`; no transitions or animations.

- [ ] **Step 4: Import in `src/main.ts`**

Import `@fontsource-variable/inter`, `@fontsource-variable/jetbrains-mono`, `./styles/tokens.css`, `./styles/base.css`, in that order.

- [ ] **Step 5: Verify**

Run: `npm run check && npm run build`, then `npm run tauri dev`.
Expected: no errors; in DevTools, `getComputedStyle(document.body).fontFamily` starts with `"Inter Variable"` and the Network tab shows the `.woff2` files loaded from `self` with no CSP errors. With the OS in light mode, the window stays dark. `document.documentElement.dataset.theme = 'light'` in the console switches to light.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat: tokens de color del diseño (oscuro/claro) y fuentes locales"
```

### Task 5: Measure the release build baseline

**Files:**
- Create: `docs/rendimiento.md`

- [ ] **Step 1: Release build**

Run: `npm run tauri build -- --bundles app`
Expected: produces `src-tauri/target/release/bundle/macos/CodeArena.app`.

- [ ] **Step 2: Measure**

- Binary size: `ls -lh src-tauri/target/release/codearena`
- `.app` size: `du -sh src-tauri/target/release/bundle/macos/CodeArena.app`
- Idle RAM: open the app, wait 10 s and add up the RSS of `CodeArena` and its WebKit processes (`ps -axo rss,comm | grep -Ei 'codearena|WebKit'`). Record the figure as approximate: shared WebKit processes may be over-counted.
- Startup: time it by hand from launch until the window is painted, 3 times.

- [ ] **Step 3: Record in `docs/rendimiento.md`**

A table with date, phase ("1 — scaffold"), platform (macOS x86_64), the measurements and the targets (binary < 15 MB, RAM < 100 MB, startup < 1 s).

- [ ] **Step 4: Commit**

```bash
git add docs/rendimiento.md && git commit -m "docs: baseline de rendimiento tras el scaffold"
```

## Manual checks when closing the phase

1. `npm run tauri dev` opens the "CodeArena" window in dark mode, with no white flash.
2. Closing the window ends the process (`ps` shows no `codearena`).
3. `npm run tauri build -- --bundles app` produces the `.app` and it starts.
