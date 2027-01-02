# CodeArena

A lightweight desktop app for practising programming: pick an exercise, write
a function in **Java** or **TypeScript**, run it against test cases and track
your progress. It has a built-in editor and a real terminal. The interface is
in Spanish.

Built with [Tauri 2](https://tauri.app) (Rust) and Svelte 5. There are no
installers yet: download the source and build it yourself.

## Requirements

### To build

| Tool | Version | Get it |
|---|---|---|
| Rust | 1.90 or newer | <https://rustup.rs> |
| Node.js | 24 LTS (22.18 or newer works) | <https://nodejs.org> |

Plus, per platform:

- **macOS:** Xcode Command Line Tools: `xcode-select --install`.
- **Windows:** [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
  with "Desktop development with C++". WebView2 already comes with Windows 10
  and 11.
- **Linux (Debian/Ubuntu):**
  ```sh
  sudo apt-get update
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf build-essential curl
  ```
  Other distributions: see Tauri's
  [prerequisites](https://tauri.app/start/prerequisites/).

### To solve exercises

- **Java:** a JDK 17 or newer (`javac` and `java`), e.g. from <https://adoptium.net>.
- **TypeScript:** Node.js 22.18 or newer. It runs `.ts` files directly; no
  `tsc` needed.

You only need the one for the language you use. Inside the app,
**Ajustes › Entorno** checks both and can install what is missing (it shows
the exact command and asks before running it).

## Run it

```sh
git clone https://github.com/jlhf-1106/CodeArena.git
cd CodeArena
npm ci
npm run tauri dev
```

The first build compiles the Rust dependencies and takes a few minutes; later
starts are quick. On first launch the app copies six sample exercises to
`~/Documents/CodeArena` (on Windows, your Documents folder).

### Native interface (preview)

The web interface is being replaced, screen by screen, by a native one built
with [GPUI](https://gpui.rs) (see the
[plan](docs/superpowers/plans/2027-01-01-gpui-migration.md)). It is incomplete
and keeps its own settings and history:

```sh
cargo run -p codearena-app
```

On Linux it also needs `libfontconfig-dev libwayland-dev libxkbcommon-dev
libxkbcommon-x11-dev libxcb1-dev`.

## Build the app

```sh
npm ci
npm run tauri build
```

The result is in `target/release/bundle/`:

| Platform | What you get |
|---|---|
| macOS | `macos/CodeArena.app` (drag it to Applications) and `dmg/CodeArena_*.dmg` |
| Windows | `msi/CodeArena_*.msi` and `nsis/CodeArena_*-setup.exe` |
| Linux | `deb/*.deb` and `appimage/*.AppImage` |

The plain executable is `target/release/codearena` (`codearena.exe`
on Windows). For one format only, e.g. just the macOS app:
`npm run tauri build -- --bundles app`.

The builds are not code-signed. A build you made yourself runs normally on
your own machine; if you copy it to another Mac, open it the first time with
right-click › Abrir.

## Exercises

Each exercise is a folder with an `exercise.yaml` (statement, function
signature and test cases) plus your solutions (`Solution.java`,
`solution.ts`). You can change the exercises folder in **Ajustes › General**
and add your own exercises there; the format is described in
[`docs/superpowers/specs/2026-11-19-codearena-design.md`](docs/superpowers/specs/2026-11-19-codearena-design.md#5-exercise-format).
The samples in [`src-tauri/samples/`](src-tauri/samples/) are good templates.

Your settings and submission history stay on your computer. **Mi progreso**
can export the history to JSON or YAML.

## Development

```sh
npm run check     # Svelte and TypeScript type check
npm test          # frontend tests (Vitest)
npm run test:e2e  # UI tests (Playwright; first run: npx playwright install webkit chromium)
cargo test --workspace  # backend tests (need a JDK and Node to run the execution tests)
cargo clippy --workspace --all-targets -- -D warnings
```

GitHub Actions runs all of these on macOS, Windows and Linux for every pull request
and every push to `main`.
Design and implementation notes are in [`docs/`](docs/).

## License

[MIT](LICENSE)
