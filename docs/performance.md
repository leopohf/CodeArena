# Performance

Targets (design §3): binary < 15 MB · idle RAM < 100 MB with one terminal ·
cold start < 1 s. Enforced on macOS; measured and reported on Windows and Linux.

## Measurements

| Date | Phase | Platform | Binary | `.app` | Idle RAM | Startup |
|---|---|---|---|---|---|---|
| 2026-11-19 | 1 — scaffold | macOS x86_64 | 3.5 MB | 3.8 MB | ≈ 98 MB | 0.79–0.88 s |
| 2026-11-19 | 3 — exercise screen | macOS x86_64 | 4.4 MB | 4.7 MB | ≈ 97 MB | 0.72–0.73 s (first launch after build: 1.40 s) |

### How it is measured

- **Binary and `.app`:** `ls -lh` / `du -sh` after `npm run tauri build -- --bundles app`.
- **RAM:** sum of the RSS of `codearena` and its WebKit processes (WebContent,
  GPU, Networking) 10 s after opening the app on the exercise list. It is an
  upper bound: RSS counts system library pages shared with other processes.
  Phase 3: codearena 50.2 + WebContent 24.3 + GPU 13.2 + Networking 9.5 MB.
  There is no terminal yet (phase 5), so the margin to 100 MB is tight.
- **Startup:** from `open -n` until the window exists (polled through
  AppleScript, which adds some latency). The first launch after a fresh build
  is slower (1.4 s in phase 3) because macOS verifies and caches the new
  binary; later launches are the representative cold start.
- **Frontend bundle (phase 3):** startup chunk 54.9 kB (21.1 kB gzip). The
  exercise screen (CodeMirror, marked, DOMPurify) is a separate 538.8 kB
  (186.1 kB gzip) chunk loaded only when an exercise is opened.
