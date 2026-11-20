---
name: verify
description: Run CodeArena's full verification (frontend type check, build and tests; backend cargo check/clippy/test) and optionally drive the running app with screenshots and clicks. Use it at the end of every task or phase, before committing or claiming something is done.
---

# Verify CodeArena

Run the steps in order and stop at the first failure. Redirect long output to
a file (scratchpad or `.superpowers/`) and read only its tail.

1. Rust toolchain on this shell's PATH: `source "$HOME/.cargo/env"`
   (inside an agent worktree sandbox use `PATH="$HOME/.cargo/bin:$PATH"`).
2. Frontend, from the repo root:
   - `npm run check` → must end with `0 ERRORS 0 WARNINGS`.
   - `npm test` → all Vitest tests pass.
   - `npm run build` → must end with `✓ built`.
3. Backend, in `src-tauri/`:
   - `cargo clippy --all-targets -- -D warnings` → no output besides `Finished`.
   - `cargo test` → every `test result: ok`.
4. Only when the running app must be checked:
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
   - Native `<select>` popups cannot be driven this way: cover them with tests.
   - DevTools cannot be read from the shell. To check CSP errors, fonts or
     internal state, add a **temporary** probe to `src/App.svelte` that
     renders that data (e.g. a `securitypolicyviolation` listener,
     `document.fonts`), capture, and revert with `git checkout src/App.svelte`.
     Never commit a probe.
   - Editing a file while the app runs also exercises hot reload (the log
     shows `hmr update`). Rust changes need an app restart.
   - If files under `src-tauri/samples/` were renamed or removed, Tauri does
     not clean the stale copies in `src-tauri/target/{debug,release}/samples/`
     (and the `.app` would ship them): delete those two folders and
     `touch src-tauri/tauri.conf.json` so the build script copies them again.
   - Temporary test data (e.g. a broken exercise in `~/Documents/CodeArena/`)
     is deleted when done, file by file, after listing it.
   - When done: `pkill -f target/debug/codearena; pkill -f "node.*vite"`.

Report each step's result with the output line that proves it. If something
fails, do not wave it through: name the step and the error, then follow
superpowers:systematic-debugging.
