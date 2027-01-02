---
name: verify
description: Run CodeArena's full verification (format, clippy and tests) and, when the interface changed, look at the real window with a scripted driver. Use it at the end of every task or phase, before committing or claiming something is done.
---

# Verify CodeArena

Run the steps in order from the repo root and stop at the first failure.
Redirect long output to a file in the scratchpad and read only its tail.

1. Rust toolchain on this shell's PATH: `source "$HOME/.cargo/env"`.
2. `cargo fmt --all --check` → no output.
3. `cargo clippy --workspace --all-targets -- -D warnings` → only `Finished`.
4. `cargo test --workspace` → every `test result: ok`. Tests that run
   solutions need a JDK 17 and Node.js 22.18 or later.
5. If the interface changed, look at the window (below).

## Interface tests (`crates/app`)

They open the real screens in a headless window, on a real `Core` with
temporary folders (`src/testing.rs`). Every change of the interface comes with
a test that does what the student does and checks what they see.

- Find controls by id or accessible name. A control needs
  `.test_support().track_focus(…)` for its focus to be visible to tests.
- `app.wait_for(…)` waits for work of `Core`; `cx.executor().advance_clock(…)`
  moves the clock of the timers.
- `testing::FakeAi` answers like an OpenAI-compatible provider.
- Never `use gpui_kit::*` in a test module: it replaces Rust's `#[test]`.
- Add each new screen to `every_screen_works_with_a_screen_reader`.
- Fonts are not the real ones: check widths in the real window.

## The real window

Script it with a temporary home folder, without taking the user's mouse, data
or keychain, and read the screenshots:

```bash
cargo build -p codearena-app --features driver
printf 'wait 1500\nclick id:nav-progress\nscreenshot <scratchpad>/shot.png\nquit\n' \
  | HOME=<scratchpad>/home GPUI_KIT_DRIVER=stdin target/debug/codearena
```

Commands: `click`, `type`, `key`, `scroll`, `drag`, `resize`, `wait`,
`screenshot`, `quit`. `GPUI_KIT_DRIVER_SIZE=1280x768` sets the size. The
driver does not run input methods or native dialogs.

Look at dark and light themes, at 1280x768 and at the smallest size, 900x600.

## Memory and packages

`measure-ram.sh <CodeArena.app>` measures a packaged app (`docs/release.md`
says how to make one). The limit is 100 MB with one terminal open.

Never open a packaged app with `open`: it uses the user's real data.

Report each step's result with the output line that proves it. If something
fails, name the step and the error, then follow
superpowers:systematic-debugging.
