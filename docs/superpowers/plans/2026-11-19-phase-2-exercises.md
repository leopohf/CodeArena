# Phase 2 — Exercises (format, validation, loading, list) Implementation Plan

> Historical plan (executed). Identifiers, paths, test names and commit messages are kept as they were at the time; the code was translated to English in phase 3 and the on-disk format to English after phase 2.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The app reads the exercises (`ejercicio.yaml`) from the configured folder, validates them, copies the samples on first launch and shows the design's "Listado de ejercicios" (exercise list) screen with search, filters and sorting.

**Architecture:** Rust does everything related to disk and validation (modules `ejercicios/` and `config/`) and exposes two Tauri commands. The frontend receives one summary per exercise and does the filtering/sorting in plain TypeScript (tested with Vitest). The UI follows the design's `Main` artboard.

**Tech Stack:** Rust: `serde-saphyr` 2.2 (YAML), `serde_json` (case values), `thiserror` 2. Dev: `tempfile`. Frontend: Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§5 format, §7.1 list, §10 validation)

## Global Constraints

- Rust edition 2021; no `unwrap()`/`expect()` outside tests and the final `run()`; errors through `AppError`.
- User-visible text and validation messages in Spanish.
- No UI dependencies; colours only through the tokens in `src/styles/tokens.css`; inline SVG icons with `stroke="currentColor"`, `aria-hidden="true"`.
- No animations or transitions.
- Small commits, one per "Commit" step, messages in Spanish with a conventional prefix.
- Verification when closing each task: the `verificar` skill (steps 1–3); in the UI task, also step 4 with a screenshot.

## Review Focus

- A malformed `ejercicio.yaml` (indentation, tab, unknown field) must not prevent loading the others: it shows up in the list as "Con errores" with the reason → test `listar_incluye_ejercicio_roto_con_errores` (Task 3).
- A huge or non-UTF-8 `ejercicio.yaml` → error on that exercise, without blocking or breaking → test `listar_rechaza_yaml_mayor_de_1mb` (Task 3).
- The configured folder does not exist (deleted after the first launch) or is a file → it is recreated with samples if it does not exist; if it is a file, the list shows an understandable error → tests `preparar_carpeta_crea_y_copia_ejemplos`, `preparar_carpeta_falla_si_es_archivo` (Task 5).
- Search ignoring accents and case: "busqueda" finds "Búsqueda binaria" → test `filtra_ignorando_tildes_y_mayusculas` (Task 7).
- Values out of range for the type (`int` 3000000000, `int` 1.5, `long` > 2^53) → validation error with the case's path → tests in Task 1 and Task 2.

---

## Format and contract (reference for all tasks)

`ejercicio.yaml` as in spec §5. Validation rules (Task 2):

| Field | Rule |
|---|---|
| `version` | equal to `1` |
| `titulo`, `tema`, `enunciado` | not empty after `trim` |
| `dificultad` | `facil` \| `media` \| `dificil` (serde error otherwise) |
| `funcion.nombre`, `parametros[].nombre` | `^[A-Za-z_][A-Za-z0-9_]*$` and not a Java or TypeScript reserved word (list in Task 2) |
| `parametros[].nombre` | unique |
| `parametros[].tipo`, `retorno` | valid `TipoDato` |
| `limite_ms` | optional, `100..=10000`; defaults to `2000` |
| `casos[i].entrada` | as many values as parameters, each one accepted by its type |
| `casos[i].esperado` | accepted by `retorno` |
| `casos` | may be empty (exercise "sin casos", without cases) |
| unknown | `deny_unknown_fields` on every struct |

Messages: `"<ruta>: <problema>"`, e.g. `casos[2].entrada[0]: se esperaba int`, `funcion.parametros[1].nombre: «s» repetido`.

JSON contract towards the frontend (`camelCase`):

```ts
type Dificultad = 'facil' | 'media' | 'dificil'
interface ResumenEjercicio {
  id: string            // nombre de la carpeta
  titulo: string        // el id si el YAML no se pudo leer
  tema: string          // '' si no se pudo leer
  dificultad: Dificultad | null
  numCasos: number
  errores: string[]     // vacío = válido
}
interface Config { carpetaEjercicios: string }
interface ErrorApp { tipo: 'io' | 'config' | 'validacion'; mensaje: string }
```

---

### Task 1: `TipoDato` — signature types

**Files:**
- Create: `src-tauri/src/ejercicios/mod.rs`, `src-tauri/src/ejercicios/tipos.rs`
- Modify: `src-tauri/src/lib.rs` (`mod ejercicios;`)

**Interfaces:**
- Produces:
  - `pub enum TipoDato { Int, Long, Double, Boolean, String, Lista(Box<TipoDato>) }` (`Debug, Clone, PartialEq, Eq`)
  - `impl std::str::FromStr for TipoDato` (`Err = String`): accepts `int|long|double|boolean|string` followed by zero or more `[]`; surrounding spaces ignored; anything else → `Err("tipo desconocido «<texto>»")`.
  - `impl std::fmt::Display for TipoDato` → the canonical form (`int[][]`).
  - `pub fn comprobar(&self, v: &serde_json::Value, ruta: &str) -> Result<(), String>` → `Err("<ruta>: se esperaba <tipo>")`; in lists, the path of the failing element (`<ruta>[i]`).
  - `pub const MAX_ENTERO_SEGURO: i64 = 9_007_199_254_740_991;`

Ranges: `Int` = integer in `i32`; `Long` = integer with `|x| <= MAX_ENTERO_SEGURO`; `Double` = any finite number (integers included); a number with decimals is never `Int`/`Long`.

- [ ] **Step 1: Failing tests** (in `tipos.rs`, `#[cfg(test)]`)

```rust
#[test] fn parsea_tipos_simples_y_listas() {
    assert_eq!("int".parse::<TipoDato>().unwrap(), TipoDato::Int);
    assert_eq!(" string[][] ".parse::<TipoDato>().unwrap(),
        TipoDato::Lista(Box::new(TipoDato::Lista(Box::new(TipoDato::String)))));
}
#[test] fn rechaza_tipo_desconocido() {
    assert_eq!("integer".parse::<TipoDato>().unwrap_err(), "tipo desconocido «integer»");
    assert!("int[".parse::<TipoDato>().is_err());
    assert!("[]".parse::<TipoDato>().is_err());
}
#[test] fn display_es_canonico() { assert_eq!(" int [] ".parse::<TipoDato>().map(|t| t.to_string()).ok(), None);
    assert_eq!("int[]".parse::<TipoDato>().unwrap().to_string(), "int[]"); }
#[test] fn int_rechaza_fuera_de_rango_y_decimales() {
    let t = TipoDato::Int;
    assert!(t.comprobar(&json!(2147483647), "x").is_ok());
    assert_eq!(t.comprobar(&json!(3000000000i64), "x").unwrap_err(), "x: se esperaba int");
    assert!(t.comprobar(&json!(1.5), "x").is_err());
}
#[test] fn long_limita_a_entero_seguro() {
    assert!(TipoDato::Long.comprobar(&json!(MAX_ENTERO_SEGURO), "x").is_ok());
    assert!(TipoDato::Long.comprobar(&json!(MAX_ENTERO_SEGURO + 1), "x").is_err());
}
#[test] fn double_acepta_enteros() { assert!(TipoDato::Double.comprobar(&json!(3), "x").is_ok()); }
#[test] fn lista_informa_ruta_del_elemento() {
    let t: TipoDato = "int[][]".parse().unwrap();
    assert_eq!(t.comprobar(&json!([[1],[2,"a"]]), "casos[0].entrada[0]").unwrap_err(),
        "casos[0].entrada[0][1][1]: se esperaba int");
}
#[test] fn string_y_boolean_no_se_confunden() {
    assert!(TipoDato::String.comprobar(&json!(true), "x").is_err());
    assert!(TipoDato::Boolean.comprobar(&json!("true"), "x").is_err());
}
```

(`display_es_canonico`: a space inside `int []` is invalid; only the ends are trimmed.)

- [ ] **Step 2:** `cd src-tauri && cargo test ejercicios::tipos` → FAIL (does not compile: `TipoDato` does not exist).
- [ ] **Step 3:** Implement in `tipos.rs` as described in Interfaces.
- [ ] **Step 4:** `cargo test ejercicios::tipos` → 8 passed.
- [ ] **Step 5: Commit** `feat: tipos de datos de la firma de los ejercicios`

### Task 2: YAML model and validation

**Files:**
- Create: `src-tauri/src/ejercicios/modelo.rs`, `src-tauri/src/ejercicios/validacion.rs`
- Modify: `src-tauri/Cargo.toml` (`serde-saphyr = { version = "2.2", default-features = false, features = ["deserialize", "serialize"] }` — check the feature names in the crate's `Cargo.toml`; if they differ, use the defaults and record the decision)

**Interfaces:**
- Consumes: `TipoDato` (Task 1).
- Produces (`modelo.rs`, all `Debug, Clone, Serialize, Deserialize` with `#[serde(deny_unknown_fields)]`):
  - `pub struct EjercicioYaml { pub version: u32, pub titulo: String, pub tema: String, pub dificultad: Dificultad, pub enunciado: String, pub funcion: Funcion, #[serde(default)] pub limite_ms: Option<u64>, #[serde(default)] pub plantillas: Option<Plantillas>, #[serde(default)] pub casos: Vec<Caso> }`
  - `#[serde(rename_all = "lowercase")] pub enum Dificultad { Facil, Media, Dificil }` (+ `Copy, PartialEq, Eq`)
  - `pub struct Funcion { pub nombre: String, pub parametros: Vec<Parametro>, pub retorno: String }`
  - `pub struct Parametro { pub nombre: String, pub tipo: String }`
  - `pub struct Plantillas { #[serde(default)] pub java: Option<String>, #[serde(default)] pub typescript: Option<String> }`
  - `pub struct Caso { pub entrada: Vec<serde_json::Value>, pub esperado: serde_json::Value, #[serde(default)] pub visible: bool }`
  - `pub fn parsear(texto: &str) -> Result<EjercicioYaml, String>` — `serde_saphyr::from_str`; the error is returned as readable text (the error's Display, which includes line/column).
  - `pub const LIMITE_MS_POR_DEFECTO: u64 = 2000;`
- Produces (`validacion.rs`): `pub fn validar(e: &EjercicioYaml) -> Vec<String>` (empty = valid), with the rules in the table above.

Reserved words (a constant in `validacion.rs`): Java `abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while var record yield true false null`; TypeScript `await debugger delete export function in let of typeof with any number string symbol undefined`. (The union covers both.)

- [ ] **Step 1: Failing tests** — in `validacion.rs`, with a helper `fn base() -> String` that returns a valid YAML (balanced parentheses, `esBalanceada(s: string): boolean`, 2 cases):

```rust
#[test] fn yaml_valido_no_tiene_errores() { assert!(validar(&parsear(&base()).unwrap()).is_empty()); }
#[test] fn campo_desconocido_es_error_de_parseo() {
    let e = parsear(&format!("{}\nautor: yo\n", base())).unwrap_err();
    assert!(e.contains("autor"), "{e}");
}
#[test] fn dificultad_invalida_es_error_de_parseo() { assert!(parsear(&base().replace("dificultad: media", "dificultad: extrema")).is_err()); }
#[test] fn version_distinta_de_1() { assert_eq!(errores(&base().replace("version: 1", "version: 2")), vec!["version: debe ser 1"]); }
#[test] fn titulo_vacio() { assert_eq!(errores(&base().replace("titulo: Paréntesis balanceados", "titulo: \"  \"")), vec!["titulo: no puede estar vacío"]); }
#[test] fn nombre_de_funcion_reservado() { assert_eq!(errores(&base().replace("nombre: esBalanceada", "nombre: class")), vec!["funcion.nombre: «class» es una palabra reservada"]); }
#[test] fn nombre_de_parametro_invalido() { assert_eq!(errores(&base().replace("nombre: s,", "nombre: 2s,")), vec!["funcion.parametros[0].nombre: «2s» no es un identificador válido"]); }
#[test] fn parametros_repetidos() { /* dos parámetros `s` → "funcion.parametros[1].nombre: «s» repetido" */ }
#[test] fn tipo_desconocido() { assert_eq!(errores(&base().replace("retorno: boolean", "retorno: bool")), vec!["funcion.retorno: tipo desconocido «bool»"]); }
#[test] fn limite_fuera_de_rango() { /* limite_ms: 50 → "limite_ms: debe estar entre 100 y 10000" */ }
#[test] fn caso_con_aridad_incorrecta() { /* entrada: ["()", "x"] → "casos[0].entrada: se esperaban 1 valores y hay 2" */ }
#[test] fn caso_con_tipo_incorrecto() { /* esperado: "si" → "casos[0].esperado: se esperaba boolean" */ }
#[test] fn sin_casos_es_valido() { /* casos: [] → sin errores */ }
#[test] fn int_fuera_de_rango_en_caso() { /* firma (n: int) y entrada [3000000000] → "casos[0].entrada[0]: se esperaba int" */ }
```

`base()` must literally contain the substrings the tests replace: `version: 1`, `titulo: Paréntesis balanceados`, `tema: Pilas`, `dificultad: media`, `nombre: esBalanceada`, `- { nombre: s, tipo: string }` and `retorno: boolean`.
(`fn errores(y: &str) -> Vec<String> { validar(&parsear(y).unwrap()) }`.) The tests marked with a comment are written with the same pattern as the ones above and the exact message given.

- [ ] **Step 2:** `cargo test ejercicios::validacion` → FAIL (does not compile).
- [ ] **Step 3:** Add the dependency, implement `modelo.rs` and `validacion.rs`. The order of the messages follows the order of the fields in the table; if a parameter type is invalid, the cases are not checked against that parameter.
- [ ] **Step 4:** `cargo test ejercicios::validacion` → 14 passed.
- [ ] **Step 5: Commit** — two commits: `chore: añade serde-saphyr para leer YAML` (Cargo.toml/Cargo.lock only) and `feat: modelo y validación de ejercicio.yaml`.

### Task 3: `AppError` and loading the folder

**Files:**
- Create: `src-tauri/src/error.rs`, `src-tauri/src/ejercicios/carga.rs`
- Modify: `src-tauri/Cargo.toml` (`thiserror = "2"`; `[dev-dependencies] tempfile = "3"`), `src-tauri/src/lib.rs` (`mod error;`)

**Interfaces:**
- Consumes: `parsear`, `validar`, `Dificultad` (Task 2).
- Produces:
  - `error.rs`: `#[derive(Debug, thiserror::Error)] pub enum AppError { #[error("{0}")] Io(#[from] std::io::Error), #[error("{0}")] Config(String), #[error("{0}")] Validacion(String) }` with a manual `impl Serialize` → `{"tipo":"io"|"config"|"validacion","mensaje":"<Display>"}`. `pub type Resultado<T> = Result<T, AppError>;`
  - `carga.rs`: `#[derive(Debug, Clone, Serialize, PartialEq)] #[serde(rename_all = "camelCase")] pub struct ResumenEjercicio { pub id: String, pub titulo: String, pub tema: String, pub dificultad: Option<Dificultad>, pub num_casos: usize, pub errores: Vec<String> }`
  - `pub const ARCHIVO_EJERCICIO: &str = "ejercicio.yaml";`, `pub const TAMANO_MAXIMO: u64 = 1024 * 1024;`
  - `pub fn listar(carpeta: &Path) -> Resultado<Vec<ResumenEjercicio>>` — goes through the direct subdirectories (ignores those starting with `.` and those without `ejercicio.yaml`), sorts by `id`. I/O error on `carpeta` → `Err`; a problem in one exercise → its `errores` (never `Err`). Reading the file: if it is larger than `TAMANO_MAXIMO` → error `"ejercicio.yaml: supera 1 MB"`; if it is not UTF-8 → `"ejercicio.yaml: no es texto UTF-8"`; parse error → `"ejercicio.yaml: <mensaje de parsear>"`. Non-UTF-8 folder names are skipped.

- [ ] **Step 1: Failing tests** (in `carga.rs`, with `tempfile::tempdir()` and the `base()` helper from Task 2 moved to a `#[cfg(test)] pub(crate) mod fixtures` module in `ejercicios/mod.rs`):

```rust
#[test] fn listar_devuelve_resumen_de_ejercicio_valido() {
    // carpeta/parentesis/ejercicio.yaml = base()
    assert_eq!(listar(dir)?, vec![ResumenEjercicio { id: "parentesis".into(), titulo: "Paréntesis balanceados".into(), tema: "Pilas".into(), dificultad: Some(Dificultad::Media), num_casos: 2, errores: vec![] }]);
}
#[test] fn listar_incluye_ejercicio_roto_con_errores() {
    // a/ejercicio.yaml = base(); b/ejercicio.yaml = "titulo: [sin cerrar"
    // → 2 resúmenes; b: titulo "b", tema "", dificultad None, errores[0] empieza por "ejercicio.yaml: "
}
#[test] fn listar_ignora_ocultas_y_sin_yaml() { /* .git/ejercicio.yaml y notas/ sin yaml → lista vacía */ }
#[test] fn listar_rechaza_yaml_mayor_de_1mb() { /* archivo de 1 MB + 1 byte → errores == ["ejercicio.yaml: supera 1 MB"] */ }
#[test] fn listar_rechaza_yaml_no_utf8() { /* bytes [0xff, 0xfe] → ["ejercicio.yaml: no es texto UTF-8"] */ }
#[test] fn listar_ordena_por_id() { /* b, a → [a, b] */ }
#[test] fn listar_carpeta_inexistente_es_error_io() { assert!(matches!(listar(&dir.join("no")), Err(AppError::Io(_)))); }
#[test] fn app_error_se_serializa_con_tipo_y_mensaje() {
    assert_eq!(serde_json::to_value(AppError::Config("x".into())).unwrap(), json!({"tipo":"config","mensaje":"x"}));
}
#[test] fn resumen_se_serializa_en_camel_case() { /* clave "numCasos" presente, "dificultad": "media" */ }
```

- [ ] **Step 2:** `cargo test ejercicios::carga` → FAIL.
- [ ] **Step 3:** Implement `error.rs` and `carga.rs`.
- [ ] **Step 4:** `cargo test` → all green.
- [ ] **Step 5: Commit** — `feat: tipo de error común serializable` and `feat: carga de ejercicios desde la carpeta del usuario`.

### Task 4: Persistent configuration

**Files:**
- Create: `src-tauri/src/config/mod.rs`
- Modify: `src-tauri/src/lib.rs` (`mod config;`)

**Interfaces:**
- Consumes: `AppError`, `Resultado` (Task 3).
- Produces:
  - `#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)] #[serde(rename_all = "camelCase")] pub struct Config { pub carpeta_ejercicios: PathBuf }` (future fields will be added with `#[serde(default)]`).
  - `pub const ARCHIVO_CONFIG: &str = "config.json";`
  - `pub fn cargar_o_crear(dir_config: &Path, carpeta_por_defecto: PathBuf) -> Resultado<Config>` — if `dir_config/config.json` does not exist, creates the directory and writes it with the default value; if it exists but is not valid JSON, renames it to `config.json.invalido` and creates a new one (the user's configuration is never lost without a trace).
  - `pub fn guardar(dir_config: &Path, c: &Config) -> Resultado<()>` — atomic write: writes `config.json.tmp` and renames it.
  - `pub fn carpeta_por_defecto(home: &Path, documentos: Option<&Path>) -> PathBuf` — Windows (`cfg!(windows)`): `documentos.unwrap_or(home)/CodeArena/ejercicios`; elsewhere: `home/CodeArena/ejercicios`.

- [ ] **Step 1: Failing tests**: `crea_config_por_defecto_si_no_existe`, `lee_config_existente`, `config_corrupta_se_aparta_y_se_recrea` (checks that `config.json.invalido` exists with the original content), `guardar_y_volver_a_cargar_es_identico`, `carpeta_por_defecto_en_unix` (`#[cfg(not(windows))]`: `/h` → `/h/CodeArena/ejercicios`).
- [ ] **Step 2:** `cargo test config` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → green.
- [ ] **Step 5: Commit** `feat: configuración persistente con carpeta de ejercicios`

### Task 5: Sample exercises and preparing the folder

**Files:**
- Create: `src-tauri/ejemplos/<id>/ejercicio.yaml` × 6, `src-tauri/src/ejercicios/ejemplos.rs`
- Modify: `src-tauri/tauri.conf.json` (`bundle.resources: { "ejemplos/": "ejemplos/" }`)

**Interfaces:**
- Consumes: `listar` (Task 3), `AppError`.
- Produces: `pub fn preparar_carpeta(carpeta: &Path, ejemplos: &Path) -> Resultado<bool>` — if `carpeta` does not exist: creates it (with parents) and recursively copies each subfolder of `ejemplos`; returns `true`. If it exists and is a directory: touches nothing, `false`. If it exists and is not a directory: `Err(AppError::Config("la carpeta de ejercicios «<ruta>» no es un directorio"))`.

Samples (all with a Markdown statement with at least one example and constraints, Java and TypeScript templates that compile and return a default value, between 6 and 10 cases, the first 2–3 `visible: true`):

| id | Title | Topic | Difficulty | Signature |
|---|---|---|---|---|
| `suma-de-dos-numeros` | Suma de dos números | Arreglos | facil | `dosSuma(nums: int[], objetivo: int): int[]` |
| `invertir-cadena` | Invertir una cadena | Cadenas | facil | `invertir(s: string): string` |
| `palindromo-valido` | Palíndromo válido | Cadenas | facil | `esPalindromo(s: string): boolean` |
| `busqueda-binaria` | Búsqueda binaria | Búsqueda | facil | `buscar(nums: int[], objetivo: int): int` |
| `parentesis-balanceados` | Paréntesis balanceados | Pilas | media | `esBalanceada(s: string): boolean` |
| `fusionar-intervalos` | Fusionar intervalos | Arreglos | media | `fusionar(intervalos: int[][]): int[][]` |

The `esperado` values are worked out carefully by hand (in phase 4 the harness will check them again).

- [ ] **Step 1: Failing tests**: `ejemplos_incluidos_son_validos` (lists `CARGO_MANIFEST_DIR/ejemplos` with `listar` and requires 6 summaries with empty `errores`), `preparar_carpeta_crea_y_copia_ejemplos`, `preparar_carpeta_no_toca_carpeta_existente` (a pre-existing file stays the same and nothing is copied), `preparar_carpeta_falla_si_es_archivo`.
- [ ] **Step 2:** `cargo test ejemplos` → FAIL.
- [ ] **Step 3:** Write the 6 YAML files and implement `preparar_carpeta`.
- [ ] **Step 4:** `cargo test` → green.
- [ ] **Step 5: Commit** — `feat: seis ejercicios de ejemplo` (YAML) and `feat: copia de ejemplos al preparar la carpeta` (code + tauri.conf).

### Task 6: Tauri commands and startup

**Files:**
- Create: `src-tauri/src/estado.rs`, `src-tauri/src/ejercicios/comandos.rs`, `src-tauri/src/config/comandos.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Tasks 3–5.
- Produces:
  - `pub struct EstadoApp { pub config: std::sync::Mutex<Config> }` managed with `app.manage`.
  - `#[tauri::command] pub fn ejercicios_listar(estado: State<EstadoApp>) -> Resultado<Vec<ResumenEjercicio>>`
  - `#[tauri::command] pub fn config_obtener(estado: State<EstadoApp>) -> Resultado<Config>`
  - `setup` in `run()`: `dir_config = app.path().app_config_dir()`, default from `home_dir()` and `document_dir().ok()`, `cargar_o_crear`, `ejemplos = app.path().resolve("ejemplos", BaseDirectory::Resource)`, `preparar_carpeta` (an error here is logged with `eprintln!` and does not prevent startup: the list will show it), `manage(EstadoApp)`. Register both commands in `invoke_handler`.

- [ ] **Step 1:** Implement (the wiring has no logic of its own; it is covered by the tests of Tasks 3–5 and the verification in Step 2).
- [ ] **Step 2: Verify** with `cargo clippy --all-targets -- -D warnings` and `npm run tauri dev`: after startup, `ls ~/CodeArena/ejercicios` shows the 6 folders and `~/Library/Application Support/app.codearena.desktop/config.json` exists with `carpetaEjercicios`.
- [ ] **Step 3: Commit** `feat: comandos para listar ejercicios y leer la configuración`

### Task 7: List logic in TypeScript

**Files:**
- Create: `src/lib/tipos.ts`, `src/lib/listado.ts`, `src/lib/listado.test.ts`
- Modify: `package.json` (devDependency `vitest`, script `"test": "vitest run"`)

**Interfaces:**
- Produces:
  - `tipos.ts`: the contract types above + `export const ETIQUETA_DIFICULTAD: Record<Dificultad, string> = { facil: 'Fácil', media: 'Media', dificil: 'Difícil' }`.
  - `listado.ts`:
    - `export type Columna = 'titulo' | 'tema' | 'dificultad' | 'puntuacion'`
    - `export interface Filtros { texto: string; tema: string | null; dificultad: Dificultad | null }`
    - `export function normalizar(s: string): string` — lowercase, without diacritics (`NFD` + remove `\p{M}`), `trim`.
    - `export function filtrar(lista: ResumenEjercicio[], f: Filtros): ResumenEjercicio[]` — text against the normalised `titulo` (substring); `tema`/`dificultad` exact; `null` = all.
    - `export function ordenar(lista: ResumenEjercicio[], col: Columna, dir: 'asc' | 'desc'): ResumenEjercicio[]` — sorted copy; `localeCompare(…, 'es')`; difficulty by rank `facil < media < dificil < null`; ties broken by `titulo`; `puntuacion` = tie-break by title until phase 6 (there are no scores yet). Exercises with errors (`errores.length > 0`) always last, in both directions.
    - `export function temas(lista: ResumenEjercicio[]): string[]` — unique, non-empty, sorted with `localeCompare(…, 'es')`.

- [ ] **Step 1: Failing tests** (`listado.test.ts`): `filtra_ignorando_tildes_y_mayusculas` ("BUSQUEDA" → "Búsqueda binaria"), `filtra_por_tema_y_dificultad_combinados`, `filtro_vacio_devuelve_todo`, `ordena_por_dificultad_asc_y_desc`, `ordena_titulos_con_tildes_en_espanol` ("Árboles" before "Búsqueda"), `ejercicios_con_errores_van_al_final_en_ambas_direcciones`, `ordenar_no_muta_la_entrada`, `temas_unicos_ordenados_sin_vacios`.
- [ ] **Step 2:** `npx vitest run` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npm test` → 8 passed; `npm run check` → 0 errors.
- [ ] **Step 5: Commit** — `chore: añade Vitest` and `feat: filtrado y orden del listado de ejercicios`.

### Task 8: "Listado de ejercicios" screen

**Files:**
- Create: `src/lib/api.ts`, `src/componentes/BarraLateral.svelte`, `src/componentes/InsigniaDificultad.svelte`, `src/pantallas/Listado.svelte`
- Modify: `src/App.svelte`

**Interfaces:**
- Consumes: Task 6 commands (`ejercicios_listar`, `config_obtener`), `listado.ts` and `tipos.ts` (Task 7).
- Produces: `api.ts`: `listarEjercicios(): Promise<ResumenEjercicio[]>`, `obtenerConfig(): Promise<Config>` on top of `invoke` from `@tauri-apps/api/core`; a rejection arrives as an `ErrorApp`.

Behaviour (the design's `Main` artboard; sizes and colours taken from there, through tokens):
- `App.svelte`: sidebar (220 px) + content layout. Sidebar with logo (`</>` icon in `--accent` + "CodeArena") and a single active link "Ejercicios". ("Mi progreso" and "Ajustes" are added in the phases that build them.)
- Header: `h1` "Ejercicios", subtitle "Elige un problema, escribe tu solución y pásala por los casos de prueba.", search (`input type="search"` with a hidden `label` "Buscar ejercicio"), selects "Tema" ("Todos" + `temas()`) and "Complejidad" ("Todas", Fácil, Media, Difícil).
- Summary line: "Mostrando N de M ejercicios" and "0 de M resueltos" (progress arrives in phase 6).
- Table: columns Estado (status; "Sin intentar" icon for all), Ejercicio (exercise), Tema (topic), Complejidad (difficulty; `InsigniaDificultad`), Mejor puntuación (best score; "—"). Sortable headers with buttons and `aria-sort`; clicking the active column reverses the direction. Initial order: difficulty ascending.
- Exercise with errors: in the Ejercicio column, the title + a "Con errores" badge (`--err-bg`/`--err-text`) and a "Ver detalles" button (`aria-expanded`) that expands a row with the list of errors in `--font-mono`.
- States: loading ("Cargando ejercicios…"); backend error (the `ErrorApp` message in an `--err-bg` box); empty folder ("No hay ejercicios en <carpetaEjercicios>."); filters with no results ("No hay ejercicios con estos filtros.").
- Rows do not navigate yet (the exercise screen arrives in phase 3).

- [ ] **Step 1:** Implement `api.ts`, the components and the screen.
- [ ] **Step 2: Verify** with the `verificar` skill (steps 1–4): `npm run check`, `npm test`, `cargo test`, and a screenshot of the running app. Compare with the `Main` artboard: 6 exercises, filters that narrow the table, sorting when clicking headers, dark theme. Temporarily add an invalid `~/CodeArena/ejercicios/roto/ejercicio.yaml` folder, reload, capture the expanded "Con errores" row, and delete that folder.
- [ ] **Step 3: Commit** — `feat: cliente tipado de los comandos de ejercicios`, `feat: barra lateral e insignia de dificultad`, `feat: pantalla de listado de ejercicios`.

## Manual checks when closing the phase

1. Delete `~/CodeArena/ejercicios` and start the app: it is recreated with the 6 samples.
2. Type "busqueda" in the search box: "Búsqueda binaria" remains.
3. Filter Tema = Cadenas + Complejidad = Fácil: 2 exercises.
4. Break an `ejercicio.yaml` (remove a `:`) and reopen: "Con errores" appears with line and column; the rest still work.
