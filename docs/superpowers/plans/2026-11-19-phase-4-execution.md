# Phase 4 — Running Test Cases Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** "Ejecutar" runs the visible test cases and "Enviar" runs all of them against the student's Java or TypeScript function, showing per-case results and a score in the design's bottom panel, without ever freezing or crashing the app.

**Architecture:** A new Rust module `execution/` generates a small harness next to a copy of the solution in a temp dir (Java: `CodeArenaRunner.java` with cases as Java literals; TypeScript: `runner.mts` + `cases.json`), compiles/runs it with `javac`+`java` or `node` under a time limit, reads one JSON line per case from a results file, and compares values in Rust. Tools are resolved through the user's login shell because a GUI app does not inherit PATH (here `java` comes from sdkman and `node` from fnm). The frontend adds the Run/Submit buttons and a results panel.

**Tech Stack:** Rust std processes (no new async runtime deps), `tempfile` (moved to normal deps), `serde_json`; Svelte 5. External tools: JDK ≥ 17 (`javac`, `java`), Node.js ≥ 22.18 (native TypeScript type stripping).

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§6 execution, §7.2 exercise screen)

## Global Constraints

- English for code/comments/tests/commits; Spanish for student-facing text (UI, messages in reports).
- No `unwrap`/`expect` outside tests; errors via `AppError` (tool missing or bad request → `AppError::Validation` with a Spanish message).
- The student's code is never run in-process, never on the main thread (commands use `run_blocking`), and every child process is killed on timeout.
- Hidden cases (`visible: false`) never send input/expected/actual to the frontend in this phase (revealing them after 5 failed submissions needs the submission history of phase 6).
- Small commits, English messages, no attribution lines. Close every task with the `verify` skill.

## Review Focus

- An infinite loop or deep recursion in the student's code must end as "Tiempo excedido"/"Error" for that case and leave the app responsive → tests `infinite_loop_times_out_and_later_cases_are_not_run` and `stack_overflow_is_an_error_not_a_crash` (Task 6).
- A solution that prints megabytes must not exhaust memory or hang on a full pipe → test `huge_output_is_truncated` (Task 6).
- Wrong method name / signature in `Solution.java` must produce a clear Spanish hint, not a cryptic error pointing at the generated runner → test `signature_mismatch_explains_expected_signature` (Task 6).
- Strings with quotes, backslashes, newlines and non-ASCII text must reach the student's function unchanged in both languages → tests `java_string_literals_escape_everything` (Task 3) and `strings_round_trip_in_both_languages` (Task 6).
- Running with `node`/`javac` absent, or a Node older than 22.18, must tell the student what to install → tests in Task 2 and `missing_tool_is_reported` (Task 6).

---

## Contracts (shared by all tasks)

**Results protocol** — the harness appends one JSON object per line to the file given as its first argument:

```
{"load_error":"<message>"}                      TypeScript only: import failed or function not exported
{"case":<i>,"value":<json>,"ms":<float>}         case i (0-based, in the order given to the runner) returned
{"case":<i>,"error":"<Type>: <message>","ms":<float>}   case i threw
```

Lines are flushed after each case, so on a timeout the first missing index is the case that was running. The student's `System.out`/`console.log` goes to the process stdout/stderr, never to the results file.

**Report sent to the frontend** (`execution/report.rs`, all `Serialize`, `rename_all = "camelCase"`; enums `rename_all = "snake_case"`):

```rust
pub enum RunMode { Run, Submit }                       // "run" | "submit"; Deserialize too
pub enum Outcome { Completed, CompileError, TimedOut }
pub enum CaseStatus { Passed, Failed, Error, Timeout, NotRun }
pub struct CaseResult {
    pub number: usize,            // 1-based position in exercise.yaml
    pub hidden: bool,
    pub input: Option<String>,    // None for hidden cases; args as compact JSON joined by ", "
    pub expected: Option<String>, // compact JSON; None for hidden
    pub actual: Option<String>,   // compact JSON of the returned value; None for hidden / not returned
    pub status: CaseStatus,
    pub message: Option<String>,  // exception text, timeout note…
    pub ms: Option<f64>,
}
pub struct RunReport {
    pub mode: RunMode,
    pub language: Language,
    pub outcome: Outcome,
    pub compile_output: Option<String>,
    pub cases: Vec<CaseResult>,
    pub passed: usize,
    pub total: usize,
    pub score: Option<u32>,       // Some(round(passed/total*100)) only for Submit
    pub duration_ms: u64,         // wall time of the whole run
    pub output: String,           // student's stdout+stderr, at most 64 KiB
    pub output_truncated: bool,
}
```

**Command:** `solution_run(id: String, language: Language, mode: RunMode) -> AppResult<RunReport>` (async, `run_blocking`). Errors: no cases → `Validation("Este ejercicio no tiene casos de prueba")`; Run with no visible cases → `Validation("Este ejercicio no tiene casos visibles; usa Enviar")`.

**Time limits:** per case `time_limit_ms` (default 2000). Whole run: `limit × cases + 3000 ms` (JVM/Node start-up); Java compile: 30 s. A case that returned but took longer than its limit is `Timeout`.

---

### Task 1: Module skeleton, report types and comparison

**Files:**
- Create: `src-tauri/src/execution/mod.rs`, `report.rs`, `compare.rs`, and empty `tools.rs`, `java.rs`, `typescript.rs`, `runner.rs`, `commands.rs` (each just a `//!` doc line so parallel tasks only edit their own file)
- Modify: `src-tauri/src/lib.rs` (`mod execution;`), `src-tauri/Cargo.toml` (`tempfile = "3"` moves to `[dependencies]`), `src-tauri/src/exercises/model.rs` (re-add `pub const DEFAULT_TIME_LIMIT_MS: u64 = 2000;`)

**Interfaces:**
- Produces: `#[cfg(test)] pub(crate) fn tool_for_tests(name: &str) -> Option<PathBuf>` in `execution/mod.rs` (looks `name` up in the test process's PATH; integration tests in Tasks 3, 4 and 6 use it and, when it returns `None`, print a note and return); the report types above; `pub fn values_match(expected: &Value, actual: &Value, t: &DataType) -> bool` (deep equality; `Double` compares with `|a-b| <= 1e-6 * max(1, |a|, |b|)`, also inside lists; an `Int`/`Long` expected `3` matches actual `3.0` only for `Double`); `pub fn score(passed: usize, total: usize) -> u32` (rounded percent, 0 when total is 0).

- [ ] **Step 1: Failing tests** in `compare.rs`: `exact_values_match`, `int_lists_compare_deeply_and_in_order`, `doubles_use_relative_tolerance` (`0.1+0.2` vs `0.3` matches; `1e9` vs `1e9+1` matches; `1.0` vs `1.01` does not), `double_lists_use_tolerance`, `type_mismatch_never_matches` (`"1"` vs `1`, `null` vs `[]`), `score_rounds_to_nearest` (7/8 → 88, 0/0 → 0, 1/3 → 33). In `report.rs`: `report_serializes_camel_case_and_snake_case_enums` (`outcome: "compile_error"`, `status: "not_run"`, keys `compileOutput`, `durationMs`, `outputTruncated`).
- [ ] **Step 2:** `cargo test execution` → FAIL. **Step 3:** implement. **Step 4:** `cargo test` green; clippy may only warn about not-yet-used items.
- [ ] **Step 5: Commit** — `chore: execution module skeleton`, `feat: run report types and value comparison`.

### Task 2: Tool resolution (`tools.rs`)

**Interfaces:**
- Produces:
  - `pub enum Tool { Javac, Java, Node }` with `fn command(self) -> &'static str`.
  - `pub fn find_in_path(name: &str, path: &OsStr) -> Option<PathBuf>` — first existing file in the PATH list; on Windows also tries `.exe` and `.cmd`.
  - `pub fn parse_login_shell_output(out: &str) -> Option<PathBuf>` — the shell prints `__CODEARENA__<path>`; returns the path after the last marker (shell start-up noise before it is ignored), `None` if empty.
  - `pub fn resolve(tool: Tool) -> AppResult<PathBuf>` — 1) `find_in_path` on the process PATH; 2) on Unix, `$SHELL -ilc 'printf "__CODEARENA__%s" "$(command -v <name>)"'` with stdin null and a 5 s limit; the result is `canonicalize`d (fnm's per-shell dirs are temporary). Results cached in a `OnceLock<Mutex<HashMap<Tool, PathBuf>>>` (successes only). Missing → `Validation` with: Node → `"No se encontró Node.js. Instálalo (versión 22.18 o superior) para ejecutar TypeScript."`; Javac/Java → `"No se encontró un JDK. Instala Java 17 o superior para ejecutar Java."`.
  - `pub fn parse_node_version(s: &str) -> Option<(u32, u32, u32)>` (`"v24.18.0\n"`) and `pub fn node_runs_typescript(v: (u32, u32, u32)) -> bool` (≥ 22.18 on 22.x, ≥ 23.6 on 23.x, any ≥ 24).
  - `pub fn check_node(node: &Path) -> AppResult<()>` — runs `node --version`; too old → `Validation("Tu versión de Node.js (<v>) no ejecuta TypeScript; se necesita 22.18 o superior.")`.
- [ ] **Step 1: Failing tests:** `finds_executable_in_path_list` (temp dirs, a fake executable file; on Unix with mode 0o755), `missing_executable_is_none`, `parses_marker_after_shell_noise` (`"Welcome!\n__CODEARENA__/a/b/node"` → `/a/b/node`; `"__CODEARENA__"` → None), `parses_node_versions`, `node_typescript_support_thresholds` (22.17 false, 22.18 true, 23.5 false, 23.6 true, 24.0 true, 20.x false).
- [ ] **Steps 2–4:** RED, implement, GREEN. **Step 5:** manual check (ledger): `resolve(Tool::Node)` and `resolve(Tool::Javac)` from a test with `env -i HOME=$HOME SHELL=$SHELL PATH=/usr/bin:/bin cargo test -- --ignored resolves_real_tools` (an `#[ignore]` test printing the paths) find fnm's node and sdkman's javac.
- [ ] **Step 6: Commit** `feat: resolve javac, java and node through the login shell`

### Task 3: Java harness generation (`java.rs`)

**Interfaces:**
- Consumes: `DataType`, `FunctionSpec`, `TestCase`, `java_type` (exercises::templates).
- Produces:
  - `pub fn java_literal(v: &Value, t: &DataType) -> AppResult<String>` — `int` `5`; `long` `5L`; `double` `{:?}` of the f64 (always has `.` or `e`, e.g. `3.0`, `1e-7`); `boolean`; `String` double-quoted with `\\`, `\"`, `\n`, `\r`, `\t` and other chars < 0x20 as 3-digit octal escapes (`\001`) — never `\u` escapes (Java decodes them before lexing); non-ASCII kept as is; arrays `new int[]{1, 2}`, nested `new int[][]{new int[]{1}, new int[]{}}`, `new String[]{"a"}`. A value that does not fit the type → `Validation`.
  - `pub fn runner_source(f: &FunctionSpec, cases: &[TestCase]) -> AppResult<String>` — `public class CodeArenaRunner` with one `static Object caseN() throws Throwable { return Solution.<name>(<literals>); }` per case (one method per case keeps each under the JVM's 64 KB method limit), and `main(String[] args)` that, for each case in order, times the call with `System.nanoTime()`, catches `Throwable` (`t.getClass().getSimpleName() + ": " + t.getMessage()`), and appends+flushes the protocol line to `args[0]` (UTF-8). It includes a `static String json(Object o)` serializer for `Integer`, `Long`, `Double` (non-finite → `null`), `Boolean`, `String` (JSON escaping incl. `\uXXXX` for control chars, which is fine at runtime), `int[]`, `long[]`, `double[]`, `boolean[]`, `Object[]` (covers `String[]` and nested arrays) and `null`.
  - `pub const RUNNER_FILE: &str = "CodeArenaRunner.java";`
- [ ] **Step 1: Failing tests:** `java_scalar_literals`, `java_string_literals_escape_everything` (input `"a\"b\\c\nd\te\u{1}ñ"` → `"a\"b\\c\nd\te\001ñ"`), `java_array_literals` (incl. empty and nested), `java_literal_rejects_type_mismatch`, `runner_has_one_method_per_case`, plus an integration test `runner_compiles_and_reports_cases` that writes a tiny `Solution.java` + the generated runner to a temp dir, runs real `javac`/`java` (via `tool_for_tests`; if not found, the test prints a note and returns), and asserts the results file has the expected protocol lines for: a returned `int[]`, a returned `String` with `"` and `ñ`, and an exception case.
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** `feat: generate the Java test harness`

### Task 4: TypeScript harness generation (`typescript.rs`)

**Interfaces:**
- Produces:
  - `pub const RUNNER_FILE: &str = "runner.mts";`, `pub const CASES_FILE: &str = "cases.json";`, `pub const PACKAGE_FILE: &str = "package.json";` (content `{"type":"module"}`).
  - `pub fn runner_source(function_name: &str) -> String` — reads `cases.json` (array of argument arrays) from its own folder, `await import('./solution.ts')` inside try/catch (failure → `load_error` with the error's message, first stack line at most), checks `typeof mod[NAME] === 'function'` (else `load_error`: `solution.ts no exporta la función NAME`), then per case: `performance.now()`, call, `value: v === undefined ? null : v`, catch → `error: "<name>: <message>"`, `appendFileSync` each line. Function name embedded with `JSON.stringify`.
  - `pub fn cases_json(cases: &[TestCase]) -> String` — compact JSON array of each case's `input`.
- Node is run as `node --disable-warning=ExperimentalWarning runner.mts <results>`.
- [ ] **Step 1: Failing tests:** `runner_embeds_function_name_as_json`, `cases_json_is_the_list_of_inputs`, integration `runner_reports_values_errors_and_load_errors` (real `node` via `tool_for_tests`; skip with a note if missing): a returning case, a throwing case, a syntax error in `solution.ts` → one `load_error` line, a module without the export → `load_error` naming the function.
- [ ] **Steps 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** `feat: generate the TypeScript test harness`

### Task 5: Results panel helpers and UI (frontend)

**Files:**
- Create: `src/lib/results.ts`, `src/lib/results.test.ts`, `src/components/TestResults.svelte`
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/screens/ExerciseScreen.svelte`

**Interfaces:**
- Produces: TS mirrors of the report types (`RunMode = 'run' | 'submit'`, `Outcome`, `CaseStatus`, `CaseResult`, `RunReport`); `api.runSolution(id, language, mode): Promise<RunReport>`; `results.ts`: `export const STATUS_LABEL: Record<CaseStatus, string>` (`Superado`, `Fallido`, `Error`, `Tiempo excedido`, `No ejecutado`), `export function summary(r: RunReport): string` (`"7 de 8 casos superados · 34 ms"`; `"1 de 1 caso superado · …"` singular), `export function formatMs(ms: number): string` (`< 1 ms`, `34 ms`, `1,2 s` with a comma decimal).
- Behaviour (artboard `Ejercicio`): header gets "Ejecutar" (secondary, play icon) and "Enviar" (primary, up-arrow icon), both disabled while a run is in progress or while loading; before running they `settle()` the autosave (if it fails, the run is not started and the save error stays visible). A bottom panel (264 px, `--bg-sidebar`) with the tab "Casos de prueba" (the "Terminal" tab arrives in phase 5); toggled by a header button and ⌘J / Ctrl+J; it opens automatically on a run.
  - Before any run: "Pulsa Ejecutar para probar tu solución con los casos visibles."
  - While running: "Ejecutando…".
  - Compile error: "No compila" + `compileOutput` in a mono `pre`.
  - Completed/timed out: left block — for Submit "Puntuación" with the big score `/ 100`; for Run "Casos visibles" with `passed / total`; a bar of one segment per case (`--ok` passed, `--err` otherwise, `--text-faint` not run); `summary()`. Right: table Caso / Entrada / Esperado / Obtenido / Resultado; hidden cases show "Caso oculto" in the Entrada column and `—` for the rest; a `message` shows under the row in mono. Then, if `output` is non-empty, "Salida del programa" with the text (and "(recortada)" when truncated).
  - A command error (`AppErrorPayload`) shows in the panel in the error style.
- [ ] **Step 1: Failing tests** (`results.test.ts`): `summary_pluralises_and_formats_time`, `format_ms_ranges`, `status_labels_are_complete`.
- [ ] **Steps 2–4:** RED, implement helpers, GREEN; implement the component and wiring; `npm run check` 0/0.
- [ ] **Step 5: Commit** — `feat: result helpers`, `feat: test results panel`, `feat: run and submit buttons on the exercise screen`.

### Task 6: Runner and command (`runner.rs`, `commands.rs`)

**Interfaces:**
- Consumes: Tasks 1–4, `exercise_dir`/`load`, `run_blocking`.
- Produces:
  - `pub fn run(folder: &Path, id: &str, lang: Language, mode: RunMode) -> AppResult<RunReport>`: load + validate the exercise; select cases; read the solution file (missing → `Validation("Todavía no hay solución en <file>")`); create a `tempfile::TempDir`; write files; Java: run `javac -encoding UTF-8 -d . Solution.java CodeArenaRunner.java` (30 s) — a non-zero exit is `CompileError`; if any error line mentions `CodeArenaRunner.java`, `compile_output` starts with `"La firma no coincide. Se esperaba en la clase Solution: public static <ret> <name>(<params>)"` followed by the `Solution.java` errors only; output mentioning "Unable to locate a Java Runtime" → the missing-JDK `Validation`; then `java -Dfile.encoding=UTF-8 -Xss8m -cp . CodeArenaRunner <results>`. TypeScript: `check_node`, then node as above; a `load_error` line → `CompileError` with that message.
  - Process handling: `Command` with `stdin(null)`, stdout/stderr piped and drained by two threads into a shared buffer capped at 64 KiB (keep reading and discarding after the cap so the child never blocks), poll `try_wait` every 10 ms until the deadline, then `kill` + `wait`; `Outcome::TimedOut` when killed.
  - Mapping results to `CaseResult`s: returned → compare with `values_match` (`Passed`/`Failed`), but `Timeout` if `ms > limit`; thrown → `Error` with the message; after a kill, the first missing case is `Timeout` (`message: "Superó el límite de <limit> ms"`) and the rest `NotRun`; hidden cases strip input/expected/actual.
  - Command `solution_run` registered in `lib.rs`.
- [ ] **Step 1: Failing integration tests** (temp exercise folders with `exercise.yaml` + solutions; skip with a note if a tool is missing): `java_passing_solution_scores_100`, `ts_passing_solution_scores_100`, `wrong_answer_is_failed_with_actual_value`, `exception_is_an_error_with_message`, `infinite_loop_times_out_and_later_cases_are_not_run` (`time_limit_ms: 300`, 3 cases, loop in case 2), `stack_overflow_is_an_error_not_a_crash`, `huge_output_is_truncated` (prints 5 MB), `signature_mismatch_explains_expected_signature`, `ts_syntax_error_is_a_compile_error`, `run_mode_uses_only_visible_cases`, `submit_hides_hidden_case_details`, `strings_round_trip_in_both_languages` (`"a\"b\\c\nñ"` identity function), `missing_tool_is_reported` (unit-test the message mapping via an injected missing tool, not by uninstalling).
- [ ] **Steps 2–4:** RED, implement, GREEN; clippy clean.
- [ ] **Step 5: Commit** — `feat: run harnesses with time limits and capped output`, `feat: solution_run command`.

### Task 7: End-to-end verification

- [ ] `verify` skill 1–4 in the running app: in "Suma de dos números" write a correct Java solution → Ejecutar (visible cases pass), Enviar (score 100); break it → failures with Obtenido values; add `while(true){}` → Tiempo excedido and the app stays responsive; remove a `}` → "No compila" with javac output; switch to TypeScript and repeat a passing and a failing submit; ⌘J hides/shows the panel. Screenshots compared with the `Ejercicio` artboard. Delete the test solutions afterwards.
- [ ] Startup/RAM unchanged (release build) → append a phase 4 row to `docs/performance.md`; commit `docs: performance after test execution`.
