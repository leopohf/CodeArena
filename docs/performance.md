# Performance

Targets (design §3): binary < 30 MB (15 MB until GPUI) · idle RAM < 100 MB with one terminal ·
cold start < 1 s. Enforced on macOS; measured and reported on Windows and Linux.

## Measurements

| Date | Phase | Platform | Binary | `.app` | Idle RAM | Startup |
|---|---|---|---|---|---|---|
| 2026-11-19 | 1 — scaffold | macOS x86_64 | 3.5 MB | 3.8 MB | ≈ 98 MB | 0.79–0.88 s |
| 2026-11-19 | 3 — exercise screen | macOS x86_64 | 4.4 MB | 4.7 MB | ≈ 97 MB RSS · 78–80 MB footprint | 0.72–0.73 s (first launch after build: 1.40 s) |
| 2026-11-19 | 4 — test execution | macOS x86_64 | 4.5 MB | 4.8 MB | ≈ 102–110 MB RSS · 78–80 MB footprint | 0.71–0.72 s (first launch after build: 1.49 s) |
| 2026-11-19 | 5 — terminal | macOS x86_64 | 4.7 MB | 5.0 MB | 81–85 MB on the exercise screen · 98–105 MB with one terminal open | — |
| 2026-11-20 | 7 — environment | macOS x86_64 | 5.0 MB | 5.3 MB | 69–74 MB on the list (environment detection runs after the first paint) | — |
| 2026-11-20 | 9 — polish | macOS x86_64 | 5.1 MB | 5.2 MB | 73–77 MB on the list · 92 MB on an exercise · 108–112 MB with one terminal open (dark and light alike; a build without the Unicode 11 addon measured 120 MB, so builds vary by about ±10 MB) | 0.65–0.91 s (first launch after a build: 1.74 s) |
| 2026-11-21 | 8 — AI clients | macOS x86_64 | 5.8 MB (`cargo build --release`; reqwest + rustls with ring, keyring) | — | — | — |
| 2026-11-21 | 8 — AI generation (complete) | macOS x86_64 | 6.6 MB | 6.7 MB | 69–86 MB on the list (two runs; the first after a build is the higher one) | — |
| 2027-01-02 | GPUI app (packaged) | macOS x86_64 | 21.4 MB | 22 MB | 47–50 MB on the list · 47–48 MB on an exercise with one terminal open | — |

### How it is measured

- **GPUI app:** `.claude/skills/verify/measure-ram.sh <CodeArena.app>` gives the
  physical footprint (`footprint`, the figure Activity Monitor shows) of its
  only process, 12 s after starting on the exercise list. The figure with a
  terminal open was taken by driving the window with the `driver` feature.

What follows is how the Tauri app was measured, until 2027-01-02.

- **Binary and `.app`:** `ls -lh` / `du -sh` after `npm run tauri build -- --bundles app`.
- **RAM (from phase 4):** physical footprint (`footprint`, the figure Activity
  Monitor shows) of `codearena` and the WebKit processes that start with it,
  12 s after opening the app on the exercise list:
  `.claude/skills/verify/measure-ram.sh <CodeArena.app>`. Phase 4:
  codearena 32 + GPU 28–30 + WebContent 14 + Networking 3.6 MB.
- **RAM (phases 1–3, RSS):** sum of the RSS of the same processes. RSS counts
  system library pages shared with other processes, so it over-states usage
  and fluctuates: building phase 3 and phase 4 side by side gave RSS 97 vs
  102 MB but identical footprints (78–80 MB). The target is judged on
  footprint from now on.
  Phase 3 RSS: codearena 50.2 + WebContent 24.3 + GPU 13.2 + Networking 9.5 MB.
- **Startup:** from `open -n` until the window exists (polled through
  AppleScript, which adds some latency). The first launch after a fresh build
  is slower (1.4 s in phase 3) because macOS verifies and caches the new
  binary; later launches are the representative cold start.
- **Frontend bundle (phase 3):** startup chunk 54.9 kB (21.1 kB gzip). The
  exercise screen (CodeMirror, marked, DOMPurify) is a separate 538.8 kB
  (186.1 kB gzip) chunk loaded only when an exercise is opened.
- **Terminal (phase 5):** measured on the exercise screen with the Terminal
  tab open (zsh running), footprint as above. Three alternating samples:
  WebGL renderer 98 / 105 / 100 MB; DOM renderer (experimental build)
  100 / 97 / 93 MB — WebGL costs at most a few MB, within the noise of the
  WebKit GPU process (it varied 23–49 MB between identical runs). The first
  two launches after a fresh build measured ~130 MB (font and shader caches
  being built) and are not representative. The user's shell adds ~3.4 MB
  of its own. The < 100 MB target is met only at the low end; the user
  accepted this result as is (2026-11-19).

### Phase 9 notes

- The terminal figure is above the 100 MB target, as in phase 5 (98–105 MB,
  accepted by the user). Most of it is WebKit's WebContent process (52–56 MB
  with xterm and CodeMirror loaded); the app process is 34 MB.
- Start-up is measured until the window is visible. The window is created
  hidden, painted with the theme's background in `setup` and shown at once:
  waiting for the page load instead cost about 0.3 s (1.02–1.16 s).
- Windows and Linux: not measured. Builds there are not packaged for now
  (the project is built from source); CI only runs the tests.
