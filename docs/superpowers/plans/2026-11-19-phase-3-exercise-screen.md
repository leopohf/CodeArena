# Phase 3 — Exercise Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Opening an exercise from the list shows the design's exercise screen: header, Markdown statement, and a CodeMirror editor whose content is autosaved as `Solution.java` / `solution.ts` inside the exercise folder.

**Architecture:** First, the existing code is translated to English (pure rename, no behaviour change). Rust gains exercise-id validation, an exercise-detail command, template generation from the signature, and solution read/write commands. The frontend gains a tiny view router in `App.svelte`, a lazily loaded exercise screen (CodeMirror stays out of the startup bundle), a sanitized Markdown renderer and a tested autosave helper.

**Tech Stack:** CodeMirror 6 (`@codemirror/state` 6.7, `view` 6.43, `commands` 6.11, `language` 6.13, `lang-java` 6.0, `lang-javascript` 6.2, `@lezer/highlight` 1.2), `marked` 18, `dompurify` 3.4, Vitest with `jsdom` (dev only).

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§5 format and file names, §7.2 exercise screen, §10 validation)

## Global Constraints

- Everything is in English (identifiers, comments, tests, commits, docs) **except** student-facing text: UI strings, validation/error messages shown in the UI, and exercise content stay in Spanish.
- On-disk names: `exercise.yaml`, `Solution.java`, `solution.ts`; JSON/YAML keys in English.
- Rust 2021; no `unwrap`/`expect` outside tests and the final `run()`; errors via `AppError`.
- No UI libraries; colours only through `src/styles/tokens.css`; inline stroke SVG icons; no animations.
- Startup must not regress: CodeMirror, marked and DOMPurify load only when an exercise is opened (dynamic import).
- Small commits, one per "Commit" step, English conventional messages, no attribution lines.
- Close every task with the `verify` skill (steps 1–3); UI tasks also step 4 with screenshots.

## Review Focus

- A crafted id such as `../x`, `a/b`, `.hidden` or `` reaching the solution commands must be rejected without touching the disk → tests `rejects_traversal_and_hidden_ids` (Task 2) and `write_rejects_invalid_id_without_touching_disk` (Task 4).
- Leaving the screen or switching language right after typing must not lose the last keystrokes → test `flush_saves_pending_code_immediately` (Task 6) and the manual check in Task 8.
- A statement containing `<script>`, `onerror=` or links must not run code nor navigate the webview away → tests in Task 5.
- An exercise without `templates` still opens with a compilable starting solution → tests in Task 3 plus `javac` check in Task 3 Step 5.
- A `Solution.java` that is not UTF-8 or larger than 1 MB is reported, never overwritten → test `read_reports_non_utf8_and_keeps_file` (Task 4).

---

## Task 1: Translate the existing code to English (no behaviour change)

**Files:** everything under `src-tauri/src/`, `src/`, `src-tauri/ejemplos/` (folder rename only), `src-tauri/tauri.conf.json`, `vite.config.ts` comment, `src/styles/*.css` comments.

Pure rename + comment translation. Student-facing strings (UI text, validation messages such as `"title: no puede estar vacío"`, `"la carpeta de ejercicios «…» no existe"`) stay **byte-for-byte** the same. Test *names* and comments are translated; test assertions do not change except where they spell a renamed identifier or IPC key below.

Name map (Rust):

| Old | New |
|---|---|
| module `ejercicios` (+ files `tipos`, `modelo`, `validacion`, `carga`, `ejemplos`, `comandos`) | `exercises` (+ `types`, `model`, `validation`, `loading`, `samples`, `commands`) |
| module `estado`, `EstadoApp`, method `config()` | `state`, `AppState`, `config()` |
| `Resultado<T>` | `AppResult<T>` |
| `AppError::{Io, Config}` + serialized `{"tipo","mensaje"}` | same variants, serialized `{"kind","message"}`; kinds stay `io`/`config` |
| `TipoDato`, `comprobar`, `MAX_ENTERO_SEGURO`, `MAX_DIMENSIONES` | `DataType`, `check`, `MAX_SAFE_INTEGER`, `MAX_DIMENSIONS` |
| `EjercicioYaml` + fields `titulo tema dificultad enunciado funcion limite_ms plantillas casos` | `ExerciseFile` + `title topic difficulty statement function time_limit_ms templates cases` (serde renames become unnecessary except `function`/`returns` as needed) |
| `Dificultad::{Facil, Media, Dificil}` | `Difficulty::{Easy, Medium, Hard}` (`rename_all = "lowercase"`) |
| `Funcion{nombre, parametros, retorno}` | `FunctionSpec{name, parameters, returns}` |
| `Parametro{nombre, tipo}` | `Parameter{name, type_name}` with `#[serde(rename = "type")]` on `type_name` |
| `Plantillas` | `Templates` |
| `Caso{entrada, esperado, visible}` | `TestCase{input, expected, visible}` |
| `parsear`, `describir_error`, `validar`, `problema_de_identificador`, `RESERVADAS`, `LIMITE_MS_MIN/MAX` | `parse`, `describe_error`, `validate`, `identifier_problem`, `RESERVED_WORDS`, `TIME_LIMIT_MS_MIN/MAX` |
| `ResumenEjercicio{id, titulo, tema, dificultad, num_casos, errores}` (IPC camelCase) | `ExerciseSummary{id, title, topic, difficulty, num_cases, errors}` → IPC `id,title,topic,difficulty,numCases,errors` |
| `ARCHIVO_EJERCICIO`, `TAMANO_MAXIMO`, `listar`, `resumir`, `leer` | `EXERCISE_FILE`, `MAX_FILE_SIZE`, `list`, `summarize`, `read_text` |
| `preparar_carpeta`, `ruta_temporal`, `copiar_ejemplos`, `copiar_directorio` | `prepare_folder`, `staging_path`, `copy_samples`, `copy_dir` |
| folder `src-tauri/ejemplos/`, resource `"ejemplos/"` | `src-tauri/samples/`, resource `"samples/"` |
| `Config{carpeta_ejercicios}`, `ARCHIVO_CONFIG`, `cargar_o_crear`, `guardar`, `config_inicial`, `carpeta_por_defecto` | `Config{exercises_folder}`, `CONFIG_FILE`, `load_or_create`, `save`, `initial_config`, `default_folder` |
| commands `ejercicios_listar`, `config_obtener` | `exercises_list`, `config_get` |
| `preparar` in `lib.rs`, `fixtures::base` | `setup_app`, `fixtures::base` |

Name map (frontend):

| Old | New |
|---|---|
| `src/lib/tipos.ts` (`Dificultad`, `ResumenEjercicio`, `Config.exercisesFolder`, `ErrorApp{tipo,mensaje}`, `ETIQUETA_DIFICULTAD`) | `src/lib/types.ts` (`Difficulty`, `ExerciseSummary{numCases, errors, …}`, `Config`, `AppErrorPayload{kind, message}`, `DIFFICULTY_LABEL`) |
| `src/lib/listado.ts` (`Columna`, `Filtros{texto,tema,dificultad}`, `normalizar`, `filtrar`, `ordenar`, `temas`) + test | `src/lib/exercise-list.ts` (`Column = 'title'\|'topic'\|'difficulty'\|'score'`, `Filters{text,topic,difficulty}`, `normalize`, `filterExercises`, `sortExercises`, `topics`) + `exercise-list.test.ts` |
| `src/lib/api.ts` `listarEjercicios`, `obtenerConfig` | `listExercises`, `getConfig` |
| `src/componentes/BarraLateral.svelte`, `InsigniaDificultad.svelte` | `src/components/Sidebar.svelte`, `DifficultyBadge.svelte` |
| `src/pantallas/Listado.svelte` (+ local state names) | `src/screens/ExerciseList.svelte` |

CSS class names in components are translated too (`.titulo` → `.title`, `.con-errores` → `.has-errors`, …).

- [ ] **Step 1:** Rename Rust modules/items per the map (`git mv` for files and `src-tauri/ejemplos` → `src-tauri/samples`); update `tauri.conf.json` resources; translate comments.
- [ ] **Step 2:** `cargo clippy --all-targets -- -D warnings` clean and `cargo test` → 49 passed (same count as before).
- [ ] **Step 3: Commit** `refactor: translate the Rust backend to English`
- [ ] **Step 4:** Rename the frontend per the map; translate comments.
- [ ] **Step 5:** `npm run check` → 0 errors; `npm test` → 8 passed.
- [ ] **Step 6: Commit** `refactor: translate the frontend to English`
- [ ] **Step 7:** Delete stale `src-tauri/target/{debug,release}/ejemplos`, `touch src-tauri/tauri.conf.json`, run `npm run tauri dev`, and confirm the list still shows 6 exercises (screenshot).

## Task 2: Exercise ids and exercise detail

**Files:**
- Create: `src-tauri/src/exercises/detail.rs`
- Modify: `src-tauri/src/exercises/mod.rs`, `src-tauri/src/exercises/commands.rs`, `src-tauri/src/error.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `parse`, `validate`, `EXERCISE_FILE`, `MAX_FILE_SIZE`, `read_text` (make it `pub(crate)`), `AppState`.
- Produces:
  - `AppError::Validation(String)` serialized with kind `"validation"` (frontend `AppErrorPayload.kind` gains `'validation'`).
  - `pub fn exercise_dir(folder: &Path, id: &str) -> AppResult<PathBuf>` — rejects (`AppError::Validation("identificador de ejercicio no válido")`) ids that are empty, `.`/`..`, start with `.`, or contain `/`, `\`, or `\0`; then requires `folder/id/exercise.yaml` to be a file, else `AppError::Validation("no existe el ejercicio «<id>»")`.
  - `pub fn load(folder: &Path, id: &str) -> AppResult<ExerciseFile>` — reads, parses and validates; any problem → `AppError::Validation("<first error>")`.
  - `#[derive(Serialize)] #[serde(rename_all = "camelCase")] pub struct ExerciseDetail { pub id: String, pub title: String, pub topic: String, pub difficulty: Difficulty, pub statement: String }` and `impl ExerciseDetail { pub fn new(id: &str, e: &ExerciseFile) -> Self }`.
  - Command `exercise_get(state, id: String) -> AppResult<ExerciseDetail>`.

- [ ] **Step 1: Failing tests** in `detail.rs`: `rejects_traversal_and_hidden_ids` (`""`, `"."`, `".."`, `"../x"`, `"a/b"`, `"a\\b"`, `".hidden"` all `Err(Validation)`), `rejects_missing_exercise`, `accepts_existing_exercise_with_spaces_in_name` (folder `"mi ejercicio"`), `load_reports_first_validation_error` (version 2 → `"version: debe ser 1"`), `detail_serializes_camel_case` (`difficulty: "medium"`, keys `id,title,topic,difficulty,statement`).
- [ ] **Step 2:** `cargo test exercises::detail` → FAIL (does not compile).
- [ ] **Step 3:** Implement; register `exercise_get`.
- [ ] **Step 4:** `cargo test` → all green; clippy clean.
- [ ] **Step 5: Commit** `feat: exercise detail command with id validation`

## Task 3: Starting templates from the signature

**Files:**
- Create: `src-tauri/src/exercises/templates.rs`

**Interfaces:**
- Consumes: `DataType`, `FunctionSpec`, `ExerciseFile`.
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "lowercase")] pub enum Language { Java, Typescript }` with `pub fn solution_file(self) -> &'static str` → `"Solution.java"` / `"solution.ts"`.
  - `pub fn java_type(t: &DataType) -> String` (`int long double boolean String` + `[]`), `pub fn ts_type(t: &DataType) -> String` (`number boolean string` + `[]`).
  - `pub fn default_template(lang: Language, f: &FunctionSpec) -> AppResult<String>` (types already validated; a parse failure → `AppError::Validation`).
  - `pub fn starting_code(lang: Language, e: &ExerciseFile) -> AppResult<String>` — the file's `templates.<lang>` if present, else `default_template`.

Exact generated text (4-space indent in Java, 2 in TS, trailing newline):

```java
public class Solution {
    public static int[] twoSum(int[] nums, int target) {
        return new int[0];
    }
}
```

```ts
export function twoSum(nums: number[], target: number): number[] {
  return []
}
```

Default return values: Java `0`, `0L`, `0.0`, `false`, `""`, arrays `new <base>[0]` followed by the remaining `[]` (e.g. `new int[0][]`); TS `0`, `false`, `''`, `[]`.

- [ ] **Step 1: Failing tests:** `java_and_ts_type_names`, `java_template_matches_expected_text` (the block above), `ts_template_matches_expected_text`, `java_defaults_per_type` (long → `0L`, double → `0.0`, `string[][]` → `new String[0][]`), `starting_code_prefers_file_template`.
- [ ] **Step 2:** `cargo test exercises::templates` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → green.
- [ ] **Step 5:** Compile-check: write the generated Java for each sample's signature (a throwaway test-only helper or `cargo test -- --nocapture` printing) to the scratchpad and run `javac` on each; all compile. Ledger the result.
- [ ] **Step 6: Commit** `feat: generate starting templates from the function signature`

## Task 4: Solution read/write and language preference

**Files:**
- Create: `src-tauri/src/exercises/solutions.rs`
- Modify: `src-tauri/src/exercises/commands.rs`, `src-tauri/src/config/mod.rs`, `src-tauri/src/config/commands.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `exercise_dir`, `load` (Task 2), `Language`, `starting_code` (Task 3), `MAX_FILE_SIZE`, `read_text`, `save` pattern for atomic writes.
- Produces:
  - `pub fn read_solution(folder: &Path, id: &str, lang: Language) -> AppResult<String>` — if the solution file is missing, writes `starting_code` atomically and returns it; if present, returns its text; >1 MB → `Validation("<file>: supera 1 MB")`; not UTF-8 → `Validation("<file>: no es texto UTF-8")`, file untouched.
  - `pub fn write_solution(folder: &Path, id: &str, lang: Language, code: &str) -> AppResult<()>` — `code.len() > MAX_FILE_SIZE` → `Validation("la solución supera 1 MB")`; atomic write (`<file>.tmp` + rename).
  - Commands `solution_read(state, id, language) -> AppResult<String>`, `solution_write(state, id, language, code) -> AppResult<()>`.
  - `Config` gains `#[serde(default)] pub language: Language` (default `Java`; JSON key `"language"`); command `config_set_language(state, language) -> AppResult<()>` updates memory and persists with `save` (the config dir path is stored in `AppState` as `config_dir: PathBuf`).

- [ ] **Step 1: Failing tests:** `read_creates_solution_from_template_once` (second call returns edited content after a write), `write_then_read_round_trips_unicode`, `read_reports_non_utf8_and_keeps_file`, `read_rejects_files_over_1mb`, `write_rejects_code_over_1mb`, `write_rejects_invalid_id_without_touching_disk` (id `../escape` → no file created anywhere under the temp root), `write_leaves_no_tmp_file`, config: `old_config_without_language_defaults_to_java`.
- [ ] **Step 2:** `cargo test` → new tests FAIL.
- [ ] **Step 3:** Implement and register the three commands.
- [ ] **Step 4:** `cargo test` → green; clippy clean.
- [ ] **Step 5: Commit** — `feat: read and autosave solutions in the exercise folder` and `feat: remember the preferred language in config.json`.

## Task 5: Safe Markdown statement rendering

**Files:**
- Create: `src/lib/markdown.ts`, `src/lib/markdown.test.ts`
- Modify: `package.json` (deps `marked`, `dompurify`; devDep `jsdom`), `vite.config.ts` (`test.environmentMatchGlobs` is not needed: put `// @vitest-environment jsdom` at the top of `markdown.test.ts`)

**Interfaces:**
- Produces: `export function renderStatement(markdown: string): string` — `marked.parse` (sync, GFM) then `DOMPurify.sanitize` with `FORBID_TAGS: ['style', 'form', 'input', 'iframe']`, `FORBID_ATTR: ['style']`, and a hook that turns every `<a>` into a `<span class="link">` keeping its text (the webview must never navigate away; external opening can come later). Images keep only `data:` sources (CSP blocks the rest anyway).

- [ ] **Step 1: Failing tests:** `renders_code_and_emphasis` (`` `s` `` → `<code>s</code>`, `**x**` → `<strong>x</strong>`), `strips_scripts_and_event_handlers` (`<script>`, `<img src=x onerror=alert(1)>` → no `script`, no `onerror`), `links_become_inert_spans` (`[a](https://x.y)` → contains `<span class="link">a</span>`, no `href`), `renders_fenced_code_blocks` (``` ```\nx\n``` ``` → `<pre><code>`).
- [ ] **Step 2:** `npx vitest run src/lib/markdown.test.ts` → FAIL.
- [ ] **Step 3:** Install deps, implement.
- [ ] **Step 4:** `npm test` → green; `npm run check` → 0 errors.
- [ ] **Step 5: Commit** — `chore: add marked, DOMPurify and jsdom` and `feat: sanitized Markdown rendering for statements`.

## Task 6: Autosave helper

**Files:**
- Create: `src/lib/autosave.ts`, `src/lib/autosave.test.ts`

**Interfaces:**
- Produces:
  - `export type SaveStatus = 'saved' | 'pending' | 'saving' | 'error'`
  - `export interface Autosave { schedule(code: string): void; flush(): Promise<void>; readonly status: SaveStatus; readonly error: string | null }`
  - `export function createAutosave(save: (code: string) => Promise<void>, onChange: (status: SaveStatus, error: string | null) => void, delayMs = 600): Autosave` — `schedule` debounces; only the latest code is saved; `flush` saves pending code now (no-op when nothing pending) and awaits any in-flight save; a failed save sets `error` (the rejected value's `message` or `String(e)`) and keeps the code pending so the next `schedule`/`flush` retries; saves never overlap (a schedule during a save runs after it).

- [ ] **Step 1: Failing tests (fake timers):** `debounces_to_one_save_with_latest_code`, `flush_saves_pending_code_immediately`, `flush_without_changes_does_not_save`, `failed_save_reports_error_and_retries_on_flush`, `saves_never_overlap`, `status_sequence_pending_saving_saved`.
- [ ] **Step 2:** `npx vitest run src/lib/autosave.test.ts` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npm test` → green.
- [ ] **Step 5: Commit** `feat: debounced autosave helper`

## Task 7: Exercise screen UI

**Files:**
- Create: `src/components/CodeEditor.svelte`, `src/screens/ExerciseScreen.svelte`
- Modify: `src/App.svelte`, `src/screens/ExerciseList.svelte`, `src/lib/api.ts`, `src/lib/types.ts`, `package.json` (CodeMirror deps)

**Interfaces:**
- Consumes: commands from Tasks 2 and 4, `renderStatement` (Task 5), `createAutosave` (Task 6).
- Produces:
  - `api.ts`: `getExercise(id)`, `readSolution(id, language)`, `writeSolution(id, language, code)`, `setLanguage(language)`; `types.ts`: `Language = 'java' | 'typescript'`, `ExerciseDetail`, `Config.language`.
  - `CodeEditor.svelte` props: `{ value: string; language: Language; onchange: (code: string) => void }`. Creates one `EditorView` on mount, destroys it on unmount; when `value`/`language` props change from outside (language switch) it replaces the document and the language compartment without recreating the view. Extensions: line numbers, history, default + indent-with-tab keymaps, bracket matching, close brackets, highlight active line, `java()` / `javascript({ typescript: true })`, a theme built from CSS variables (`--bg` background, `--text`, `--accent` cursor, `--selected` selection, `--text-faint` gutter), font `var(--font-mono)` 14px / line-height 24px as in the design.
  - `App.svelte`: `view = $state<{ name: 'list' } | { name: 'exercise'; id: string }>`; the exercise screen is loaded with `import('./screens/ExerciseScreen.svelte')` inside `{#await}`.
  - `ExerciseList.svelte`: a valid exercise's title is a `<button>` that opens it (rows with errors are not openable); prop `onopen: (id: string) => void`.

Behaviour (design artboard `Ejercicio`, without the bottom panel, Run/Submit and AI buttons, which arrive in phases 4 and 8):
- Header 60px: back link "Ejercicios" (flushes autosave, then returns to the list), title, `DifficultyBadge`, topic, select "Lenguaje" (Java, TypeScript) bound to `config.language`; changing it flushes, calls `setLanguage`, then loads the other solution.
- Body: left `section aria-label="Enunciado"` (flex 1 1 480px, scrollable, `--bg-sidebar`) with the rendered statement styled like the design (`code` chips, `pre` blocks with border); right `section aria-label="Editor de código"` (flex 999 1 560px) with a 40px bar: file name in mono (`Solution.java`/`solution.ts`) plus a status: dot `--warn` + "Cambios sin guardar" while pending/saving, "Guardado" when saved, `--err-text` "No se pudo guardar: <message>" on error; then the editor filling the rest.
- Loading and error states as in the list screen ("Cargando ejercicio…", error box).
- On unmount, `flush()`.

- [ ] **Step 1:** Install CodeMirror packages; implement `api.ts`/`types.ts` additions, `CodeEditor.svelte`, `ExerciseScreen.svelte`, routing.
- [ ] **Step 2:** `npm run check` → 0 errors; `npm test` → green; `npm run build` → the main chunk does not contain CodeMirror (check `dist/assets`: CodeMirror lives in a separate chunk loaded on demand); record main-chunk size in the ledger.
- [ ] **Step 3: Commit** — `chore: add CodeMirror 6`, `feat: CodeMirror editor component`, `feat: exercise screen with statement and autosaved editor`.

## Task 8: End-to-end verification

- [ ] **Step 1:** `verify` skill steps 1–4. With the app running: open "Suma de dos números" → statement + Java template; type a line; within ~1 s the bar shows "Guardado" and `~/Documents/CodeArena/two-sum/Solution.java` contains it; switch to TypeScript → `solution.ts` created from template; immediately type and press "Ejercicios" → the text is in `solution.ts` (flush on leave); reopen → language and content restored; screenshots of each state compared with the `Ejercicio` artboard.
- [ ] **Step 2:** Measure startup again (3 runs, release build) and record in `docs/rendimiento.md` → rename to `docs/performance.md` (English) in the same commit.
- [ ] **Step 3: Commit** `docs: performance after the exercise screen`

## Manual checks at phase end

1. Open each sample: statement renders with code chips and blocks, no raw Markdown.
2. Edit, close the app with ⌘Q right after typing, reopen: at most the last ~0.6 s of typing may be lost; nothing older.
3. Delete `Solution.java` from Finder while the screen is closed; reopen: recreated from the template.
