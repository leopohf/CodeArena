# Phase 6 — Progress Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every "Enviar" is recorded locally; the list shows each exercise's status and best score; a "Mi progreso" screen (design artboard `Perfil`) shows the student's statistics and history; the history can be exported to JSON or YAML; hidden test cases are revealed after 5 failed submissions of an exercise.

**Architecture:** Rust module `progress/` owns `progress.json` in the app data directory (atomic writes, a corrupt file is set aside), records submissions from `solution_run` in Submit mode, counts failed submissions to reveal hidden cases, and exports through a native save dialog opened from Rust (the frontend never sends a file path). Statistics for the UI are computed in TypeScript from the submissions and the exercise list (pure, tested with Vitest).

**Tech Stack:** `tauri-plugin-dialog` 2.8 (Rust side only), `serde_saphyr` (YAML export), `serde_json`; Svelte 5.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§6 hidden cases, §7.1 list status, §7.3 Mi progreso, §8 progress).

## Global Constraints

- English artifacts; Spanish UI text. On-disk and export formats in English.
- No `unwrap`/`expect` outside tests. File work off the main thread (`run_blocking`).
- A submission is recorded only for `RunMode::Submit` with `Outcome::Completed` or `Outcome::TimedOut` (a compile error is not a submission: nothing ran).
- "Failed" submission = score < 100. Hidden cases are revealed when the exercise has **≥ 5 failed submissions counting the current one**, summed over both languages (user's rule + designer's call already in the spec).
- Small commits, English messages, no attribution lines.

## Review Focus

- A corrupt or partially written `progress.json` must never lose the student's history silently nor stop the app → tests `corrupt_progress_is_set_aside` and `record_is_atomic` (Task 1).
- Two quick submissions must both be recorded (no lost update between read and write) → test `concurrent_records_are_all_kept` (Task 1).
- Revealing hidden cases: the 5th failed submission's own report reveals them; Run mode never shows hidden cases (they are not run) → tests in Task 2.
- Export to a path the user picks, with Spanish file-type names, cancellable; nothing is written when cancelled → manual check in Task 5.
- Exercises deleted from the folder still appear in the history (title stored in each submission) and do not break statistics → test `stats_ignore_unknown_exercises_for_topic_bars` (Task 4).

---

## Contracts

On disk, `<app data dir>/progress.json`:

```json
{ "version": 1, "submissions": [
  { "exercise": "two-sum", "title": "Suma de dos números", "date": "2026-11-19T20:15:03Z",
    "language": "java", "passed": 7, "total": 8, "score": 88, "duration_ms": 412 } ] }
```

IPC uses the same shape (snake_case `duration_ms` included) so the frontend sees exactly what is stored.

Commands:
- `progress_get() -> Progress` (`{ version, submissions }`, oldest first).
- `progress_export(format: "json" | "yaml") -> Option<String>` — opens a save dialog (title "Exportar progreso", default name `codearena-progress.json|yaml`, filter "JSON" / "YAML"); returns the written path, or `null` when cancelled. Content: `{ "version": 1, "exported_at": "<RFC 3339>", "summary": { "submissions": n, "exercises_attempted": n, "exercises_solved": n, "average_best_score": n }, "submissions": [...] }`.
- `RunReport` gains `revealed: bool` (camelCase `revealed`): true when hidden cases are shown because of the 5-failure rule.

---

### Task 1: `progress/` store

**Files:** Create `src-tauri/src/progress/mod.rs`, `store.rs`, `time.rs`; modify `src-tauri/src/lib.rs` (`mod progress;`, manage `ProgressStore`).

**Interfaces:**
- `time.rs`: `pub fn rfc3339_utc(unix_seconds: u64) -> String` (`1795110903` → `"2026-11-19T17:55:03Z"`; civil-from-days algorithm, no dependency) and `pub fn now_rfc3339() -> String`.
- `store.rs`:
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct Submission { pub exercise: String, pub title: String, pub date: String, pub language: Language, pub passed: usize, pub total: usize, pub score: u32, pub duration_ms: u64 }`
  - `#[derive(Serialize, Deserialize, Default)] pub struct Progress { pub version: u32, pub submissions: Vec<Submission> }`
  - `pub struct ProgressStore { path: PathBuf, lock: Mutex<()> }` with `new(data_dir: &Path)`, `load(&self) -> AppResult<Progress>` (missing file → empty with version 1; unreadable/invalid → rename to `progress.json.invalid` (numbered `.invalid.1`, `.2`… if one exists) and return empty), `record(&self, s: Submission) -> AppResult<()>` (under the lock: load, push, `write_atomic` pretty JSON), `failed_count(&self, exercise: &str) -> AppResult<usize>` (score < 100).
- [ ] **Step 1: Failing tests:** `rfc3339_formats_known_instants` (epoch, 2000-02-29, the example above), `missing_file_is_empty_progress`, `record_then_load_round_trips`, `record_is_atomic` (no `.tmp` left; file always valid JSON), `corrupt_progress_is_set_aside` (garbage → `.invalid` keeps the bytes, a second corruption → `.invalid.1`), `failed_count_counts_scores_below_100_per_exercise`, `concurrent_records_are_all_kept` (8 threads × 10 records → 80).
- [ ] **Steps 2–4:** RED, implement, GREEN. **Step 5: Commit** — `feat: RFC 3339 dates without dependencies`, `feat: progress store`.

### Task 2: Recording submissions and revealing hidden cases

**Files:** Modify `src-tauri/src/execution/report.rs` (`revealed`), `runner.rs` (`run` gains `reveal_hidden: bool`), `execution/commands.rs`.

**Interfaces:** `pub fn run(folder, id, lang, mode, reveal_hidden: bool) -> AppResult<RunReport>`; `case_results(..., mode, reveal_hidden)` — hidden details stripped only when `mode == Submit && !visible && !reveal_hidden`; `report.revealed = reveal_hidden && any case is not visible`. Command `solution_run`: for Submit, `previous = store.failed_count(id)`; run once with `reveal = previous + 1 >= 5` *only if* that run would itself fail — implement as: run with `reveal_hidden = previous >= 4`; if the result's score is 100, set `revealed = false` and strip hidden details again (a passing 5th submission reveals nothing). Then record the submission (Completed / TimedOut only) with title from the exercise and `duration_ms` from the report.
- [ ] **Step 1: Failing tests** (runner, real toolchains, skip if absent): `hidden_cases_stay_hidden_before_five_failures` (reveal_hidden=false → None fields), `hidden_cases_are_revealed_when_asked` (reveal_hidden=true, failing solution → fields present, `revealed` true); unit test on the command's pure helper `fn finalize_reveal(report: &mut RunReport)` → a 100 score clears details of non-visible cases and `revealed`.
- [ ] **Steps 2–4:** RED, implement, GREEN; `cargo test` green; clippy clean.
- [ ] **Step 5: Commit** — `feat: reveal hidden cases after five failed submissions`, `feat: record submissions`.

### Task 3: Export

**Files:** Modify `src-tauri/Cargo.toml` (`tauri-plugin-dialog = "2.8"`), `lib.rs` (`.plugin(tauri_plugin_dialog::init())`), create `src-tauri/src/progress/export.rs`, `progress/commands.rs`.

**Interfaces:** `pub enum ExportFormat { Json, Yaml }` (serde lowercase); `pub fn export_document(p: &Progress, exported_at: &str) -> ExportDocument` (summary as in the contract: `average_best_score` = mean over attempted exercises of their best score, rounded; 0 when none); `pub fn render(doc: &ExportDocument, f: ExportFormat) -> AppResult<String>` (pretty JSON / YAML via serde_saphyr). Commands `progress_get` and `progress_export` (dialog via `app.dialog().file().set_title("Exportar progreso").set_file_name(...).add_filter(...).blocking_save_file()` inside `run_blocking`; `FilePath::into_path()`; write with `write_atomic`). No new capability permissions are needed because the frontend never calls the dialog plugin.
- [ ] **Step 1: Failing tests:** `summary_counts_attempted_and_solved_once_per_exercise`, `average_uses_best_score_per_exercise`, `render_json_and_yaml_have_english_keys` (YAML contains `exported_at:` and `duration_ms:`).
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** — `chore: add tauri-plugin-dialog`, `feat: progress export document`, `feat: progress commands with a native save dialog`.

### Task 4: Statistics and screens (frontend)

**Files:** Create `src/lib/progress-stats.ts` (+ test), `src/screens/ProgressScreen.svelte`; modify `src/lib/types.ts`, `src/lib/api.ts`, `src/components/Sidebar.svelte`, `src/App.svelte`, `src/screens/ExerciseList.svelte`, `src/components/TestResults.svelte`.

**Interfaces:**
- `types.ts`: `Submission`, `Progress`, `ExportFormat`; `RunReport.revealed`.
- `api.ts`: `getProgress()`, `exportProgress(format): Promise<string | null>`.
- `progress-stats.ts` (pure):
  - `exerciseStatus(subs, id): 'solved' | 'attempted' | 'new'` and `bestScore(subs, id): number | null`.
  - `overview(subs, exercises: ExerciseSummary[]) → { solved, total, averageScore, submissions, casesPassedPercent, mainLanguage: Language | null, lastDate: string | null }` (averageScore = mean of best scores of attempted exercises, rounded; casesPassedPercent = Σpassed/Σtotal over all submissions, rounded).
  - `byDifficulty(subs, exercises)` and `byTopic(subs, exercises)` → `{ label, solved, total }[]` (labels in Spanish: Fácil/Media/Difícil; topics sorted `localeCompare('es')`; exercises with errors excluded; submissions of exercises not in the list are ignored here).
  - `history(subs)` → newest first, with `status: 'Resuelto' | 'Parcial'`.
  - `formatDate(iso, now)` → `"Hoy, 10:42"`, `"Ayer, 19:15"`, else `"16 nov"` (Spanish month abbreviations, local time).
- Sidebar: "Ejercicios" and "Mi progreso" links with `aria-current` (design). `App.svelte` view `{ name: 'progress' }`.
- List: status icon (resuelto green check / intentado half circle / sin intentar circle, as the design), "Mejor puntuación" column with the best score, "N de M resueltos"; sorting by score uses the best score (null last).
- `ProgressScreen.svelte` (artboard `Perfil`): header (avatar initial from the configured name if any, else a generic icon; title "Mi progreso"; line "Lenguaje principal: Java · Último envío: hoy"), four cards (Ejercicios resueltos `x / y`, Puntuación media, Envíos realizados, Casos superados `%`), "Por complejidad" and "Por tema" bars, table "Resultados de mis ejercicios" (Ejercicio, Último envío, Lenguaje, Casos, Puntuación, Estado), and an "Exportar" button with a small menu "JSON" / "YAML"; after export, a line "Guardado en <path>" or nothing if cancelled; empty state "Todavía no has enviado ninguna solución."
- Results panel: when `report.revealed`, a notice "Se muestran los casos ocultos porque llevas 5 envíos fallidos en este ejercicio."; the list refreshes statuses when returning from an exercise.
- [ ] **Step 1: Failing tests** for every `progress-stats.ts` function, including `stats_ignore_unknown_exercises_for_topic_bars` and `format_date_today_yesterday_and_older`.
- [ ] **Steps 2–4:** RED, implement, GREEN; `npm run check` 0/0.
- [ ] **Step 5: Commit** — `feat: progress statistics`, `feat: progress client`, `feat: exercise status and best score in the list`, `feat: Mi progreso screen`, `feat: notice when hidden cases are revealed`.

### Task 5: Verification

- [ ] In the running app: submit a failing solution 5 times → the 5th report shows hidden cases with the notice; a passing submit → list shows the solved check and 100; "Mi progreso" numbers match `progress.json`; export JSON and YAML to the scratchpad (and cancel once → nothing written); corrupt `progress.json` by hand → app starts, history empty, `.invalid` file kept. Screenshots against the `Perfil` artboard. Clean test data afterwards (restore the user's previous `progress.json` if any).

---

## Outcome

Verified in the app on 2026-11-19: five failed submissions reveal the hidden cases and a perfect one hides them again; the list shows status and best score; Mi progreso matches the data; JSON and YAML exports are written and cancelling writes nothing; a corrupt `progress.json` is set aside and the student is told where. Found during that check and fixed: the save dialog had no starting folder (empty "Where", Save disabled), so it now opens in Documents.

Deferred minors from the final review:

- A `progress.json` with a future `version` is rewritten without its unknown fields; refuse to write when `version > 1`.
- I/O errors reach the UI in English (e.g. "No space left on device"); wrap them with Spanish context.
- The list's "N de M resueltos" counts invalid exercises; Mi progreso does not. Use one rule.
- `ExerciseList.svelte` repeats the status logic of `progress-stats.ts`.
- The history table has no limit (show the latest 50 and "Ver más"); its "Último envío" header labels one row per submission ("Fecha" reads better).
- Dates older than yesterday omit the year.
- The export menu stays open when focus leaves it with Tab.
