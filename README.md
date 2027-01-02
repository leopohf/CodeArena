# CodeArena

A lightweight desktop app for practising programming: pick an exercise, write
a function in **Java** or **TypeScript**, run it against test cases and track
your progress. It has a built-in editor and a real terminal. The interface is
in Spanish.

A native app written in Rust with [GPUI](https://gpui.rs): about 50 MB of
memory with a terminal open. There are no installers yet: download the source
and build it yourself.

## Requirements

### To build

[Rust](https://rustup.rs) 1.90 or newer. Plus, per platform:

- **macOS:** Xcode Command Line Tools: `xcode-select --install`.
- **Windows:** [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
  with "Desktop development with C++".
- **Linux (Debian/Ubuntu):**
  ```sh
  sudo apt-get update
  sudo apt-get install -y build-essential pkg-config libdbus-1-dev libfontconfig-dev \
    libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libvulkan1
  ```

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
cargo run -p codearena-app
```

The first build compiles the Rust dependencies and takes a few minutes; later
starts are quick. On first launch the app copies six sample exercises to
`~/Documents/CodeArena` (on Windows, your Documents folder).

An app started this way keeps its own settings and history, apart from those
of a packaged one.

## Build the app

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo build --release -p codearena-app
cargo packager --release -p codearena-app
```

The result is in `target/release/bundle/`: `CodeArena.app` and a `.dmg` on
macOS (drag the app to Applications), an installer on Windows, and a `.deb` and
an AppImage on Linux. [`docs/release.md`](docs/release.md) has the details.

The builds are not code-signed. A build you made yourself runs normally on
your own machine; if you copy it to another Mac, open it the first time with
right-click › Abrir.

## Exercises

Each exercise is a folder with an `exercise.yaml` (statement, function
signature and test cases) plus your solutions (`Solution.java`,
`solution.ts`). You can change the exercises folder in **Ajustes › General**
and add your own exercises there; the format is described in
[`docs/superpowers/specs/2026-11-19-codearena-design.md`](docs/superpowers/specs/2026-11-19-codearena-design.md#5-exercise-format).
The samples in [`crates/app/samples/`](crates/app/samples/) are good templates.

Your settings and submission history stay on your computer. **Mi progreso**
can export the history to JSON or YAML.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace  # the tests that run solutions need a JDK and Node.js
```

`crates/core` is the backend, without any interface; `crates/app` is the
interface and what the packages carry. GitHub Actions runs all of these on macOS, Windows and Linux for every pull request
and every push to `main`.
Design and implementation notes are in [`docs/`](docs/).

## License

[MIT](LICENSE)
