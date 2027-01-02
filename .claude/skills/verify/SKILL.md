---
name: verify
description: Run CodeArena's full verification (frontend type check, build, Vitest and Playwright UI tests; backend clippy/test), and only when the native side changed, drive the running app with screenshots and clicks. Use it at the end of every task or phase, before committing or claiming something is done.
---

# Verify CodeArena

Run the steps in order and stop at the first failure. Redirect long output to
a file in the scratchpad and read only its tail.

1. Rust toolchain on this shell's PATH: `source "$HOME/.cargo/env"`
   (inside an agent worktree sandbox use `PATH="$HOME/.cargo/bin:$PATH"`).
2. Frontend, from the repo root:
   - `npm run check` → must end with `0 ERRORS 0 WARNINGS`.
   - `npm test` → all Vitest tests pass.
   - `npm run build` → must end with `✓ built`.
   - `npm run test:e2e` → ends with `N passed` and no `failed` or `flaky`.
     These are the UI behaviour tests (see "UI tests" below); browsers missing
     → `npx playwright install webkit chromium` once.
3. Backend (`crates/core`) and Tauri commands, from the repo root:
   - `cargo clippy --workspace --all-targets -- -D warnings` → no output besides `Finished`.
   - `cargo test --workspace` → every `test result: ok`.
4. The native app, only for what the UI tests cannot reach (see below):
   - Start `npm run tauri dev` in the background, output to a log.
   - Wait until the log contains `target/debug/codearena` (the log has ANSI
     codes: match that substring, not the whole line).
   - Bring the app to the front, then capture only its window (Screen
     Recording and Accessibility permissions are granted):
     ```bash
     osascript -e 'tell application "System Events" to tell (first process whose name is "codearena") to set frontmost to true'
     B=$(osascript -e 'tell application "System Events" to tell (first process whose name is "codearena") to get {position, size} of window 1' | tr -d ' ')
     screencapture -x -R"$B" <scratchpad>/shot.png
     ```
     and read it with Read to inspect the UI.
   - Clicks: AppleScript clicks do not reach the webview. Build once
     `swiftc -O .claude/skills/verify/click.swift -o <scratchpad>/click` and
     run `<scratchpad>/click X Y` with screen points: take the point in the
     screenshot, divide by the scale (screenshot px width / window width in
     points, ≈2 on Retina) and add the window position.
   - Scrolling a panel: `swiftc -O .claude/skills/verify/scroll.swift -o <scratchpad>/scroll`
     and `<scratchpad>/scroll X Y -5` (negative scrolls down).
   - Writing a solution file directly in `~/Documents/CodeArena/<id>/` and
     reopening the exercise is more reliable than typing long code (the
     editor auto-closes brackets).
   - Typing: `osascript -e 'tell application "System Events" to keystroke "text"'`.
   - Native `<select>` popups cannot be driven this way: cover them with the
     UI tests (`selectOption`).
   - DevTools cannot be read from the shell. To check CSP errors, fonts or
     internal state, add a **temporary** probe to `src/App.svelte` that
     renders that data (e.g. a `securitypolicyviolation` listener,
     `document.fonts`), capture, and revert with `git checkout src/App.svelte`.
     Never commit a probe.
   - Editing a file while the app runs also exercises hot reload (the log
     shows `hmr update`). Rust changes need an app restart.
   - If files under `src-tauri/samples/` were renamed or removed, Tauri does
     not clean the stale copies in `target/{debug,release}/samples/`
     (and the `.app` would ship them): delete those two folders and
     `touch src-tauri/tauri.conf.json` so the build script copies them again.
   - Temporary test data (e.g. a broken exercise in `~/Documents/CodeArena/`)
     is deleted when done, file by file, after listing it.
   - When done: `pkill -f target/debug/codearena; pkill -f "node.*vite"`.

## Native interface (`crates/app`)

`cargo test -p codearena-app` opens the real screens in a headless window, on
a real `Core` with temporary folders (`src/testing.rs`). Find controls by id
or accessible name; a control needs `.test_support().track_focus(…)` for its
focus to be visible to tests. Never `use gpui_kit::*` in a test module: it
replaces Rust's `#[test]`.

To look at the real window without taking the user's mouse or data, script it
with a temporary home folder and read the screenshots:

```bash
cargo build -p codearena-app --features driver
printf 'wait 1500\nclick id:nav-progress\nscreenshot <scratchpad>/shot.png\nquit\n' \
  | HOME=<scratchpad>/home GPUI_KIT_DRIVER=stdin target/debug/codearena-preview
```

Commands: `click`, `type`, `key`, `scroll`, `drag`, `resize`, `wait`,
`screenshot`, `quit`. The driver does not run input methods or native dialogs.

## UI tests (Playwright)

Check UI changes here, not with screenshots of the app. `e2e/*.spec.ts`
drive the Svelte frontend served by Vite (port 1420, reused if
`npm run tauri dev` already runs) in WebKit, the engine of the macOS
webview, and in Chromium, with the Rust backend replaced by a fake one:

- `e2e/fixtures/scenario.ts`: the data it serves (`defaultScenario()`).
- `e2e/fixtures/tauri-mock.ts`: answers each `invoke` from `src/lib/api.ts`.
  A new command in `api.ts` needs its case here; an unknown one rejects with
  "Command not mocked in tests".
- `e2e/fixtures/app.ts`: the `app` fixture. `app.open(s => …)` loads the app
  after changing the scenario, `app.update(s => …)` changes it while the
  page runs (`s.failures[cmd]` makes a command fail, `s.delays[cmd]` makes
  it slow), `app.calls(cmd)` and `app.state()` show what the frontend sent.
  Any uncaught page error fails the test.

Every UI change comes with a test that does what the student does (click,
type, keys) and checks what they see, found by role and accessible name.
Text in `aria-live` regions is repeated in the DOM: scope the locator.
`npx playwright test -g "<name>" --project=webkit` runs one test;
`--repeat-each=3` catches flaky ones; on failure the trace is in
`test-results/` (`npx playwright show-trace <zip>`).

## Exploring the UI by hand (playwright-cli)

To look at a screen or try a flow before writing its test, drive the same
frontend and fake backend with `playwright-cli` (skill `playwright-cli`).
Run it from the scratchpad: it writes snapshots to `./.playwright-cli/`.

```bash
npm run dev > <scratchpad>/vite.log 2>&1 &   # unless tauri dev already runs
node .claude/skills/verify/mock-script.mjs <scratchpad>/mock.js
cd <scratchpad>
playwright-cli open --browser=webkit
playwright-cli run-code "async page => { await page.addInitScript({ path: '<scratchpad>/mock.js' }); await page.goto('http://localhost:1420/') }"
playwright-cli snapshot        # then click/fill/press by ref or "role=…"
playwright-cli console error   # uncaught errors
playwright-cli close; pkill -f "node.*vite"
```

Browser missing → `playwright-cli install-browser webkit` (the CLI keeps its
own browsers, apart from those of `npx playwright install`). This is for
exploring only: what you check by hand still needs a test in `e2e/`.

The fake backend does not cover the real Rust side, the real terminal
output, the CSP of `tauri.conf.json`, the window or the packaged app: those
are `cargo test` plus step 4, only when the change touches them.

Report each step's result with the output line that proves it. If something
fails, do not wave it through: name the step and the error, then follow
superpowers:systematic-debugging.
