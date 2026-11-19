# Fase 2 — Ejercicios (formato, validación, carga, listado) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** La app lee los ejercicios (`ejercicio.yaml`) de la carpeta configurada, los valida, copia los ejemplos en el primer arranque y muestra la pantalla "Listado de ejercicios" del diseño con búsqueda, filtros y orden.

**Architecture:** Rust hace todo lo de disco y validación (módulos `ejercicios/` y `config/`) y expone dos comandos Tauri. El frontend recibe un resumen por ejercicio y hace filtrado/orden en TypeScript puro (probado con Vitest). La UI sigue el artboard `Main` del diseño.

**Tech Stack:** Rust: `serde-saphyr` 2.2 (YAML), `serde_json` (valores de casos), `thiserror` 2. Dev: `tempfile`. Frontend: Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md` (§5 formato, §7.1 listado, §10 validación)

## Global Constraints

- Rust edición 2021; nada de `unwrap()`/`expect()` fuera de tests y del `run()` final; errores con `AppError`.
- Textos visibles al usuario y mensajes de validación en español.
- Sin dependencias de UI; colores solo vía tokens de `src/styles/tokens.css`; iconos SVG en línea con `stroke="currentColor"`, `aria-hidden="true"`.
- Sin animaciones ni transiciones.
- Commits pequeños, uno por paso "Commit", mensajes en español con prefijo convencional.
- Verificación al cerrar cada tarea: skill `verificar` (pasos 1–3); en la tarea de UI, también el paso 4 con captura.

## Review Focus

- Un `ejercicio.yaml` mal formado (indentación, tabulador, campo desconocido) no debe impedir cargar los demás: aparece en el listado "Con errores" con el motivo → test `listar_incluye_ejercicio_roto_con_errores` (Task 3).
- `ejercicio.yaml` enorme o que no es UTF-8 → error en ese ejercicio, sin bloquear ni romper → test `listar_rechaza_yaml_mayor_de_1mb` (Task 3).
- La carpeta configurada no existe (borrada tras el primer arranque) o es un archivo → se recrea con ejemplos si no existe; si es un archivo, el listado muestra un error comprensible → tests `preparar_carpeta_crea_y_copia_ejemplos`, `preparar_carpeta_falla_si_es_archivo` (Task 5).
- Búsqueda sin tildes ni mayúsculas: "busqueda" encuentra "Búsqueda binaria" → test `filtra_ignorando_tildes_y_mayusculas` (Task 7).
- Valores fuera de rango para el tipo (`int` 3000000000, `int` 1.5, `long` > 2^53) → error de validación con la ruta del caso → tests en Task 1 y Task 2.

---

## Formato y contrato (referencia para todas las tareas)

`ejercicio.yaml` según spec §5. Reglas de validación (Task 2):

| Campo | Regla |
|---|---|
| `version` | igual a `1` |
| `titulo`, `tema`, `enunciado` | no vacíos tras `trim` |
| `dificultad` | `facil` \| `media` \| `dificil` (error de serde si no) |
| `funcion.nombre`, `parametros[].nombre` | `^[A-Za-z_][A-Za-z0-9_]*$` y no palabra reservada de Java ni TypeScript (lista en Task 2) |
| `parametros[].nombre` | únicos |
| `parametros[].tipo`, `retorno` | `TipoDato` válido |
| `limite_ms` | opcional, `100..=10000`; por defecto `2000` |
| `casos[i].entrada` | tantos valores como parámetros, cada uno admitido por su tipo |
| `casos[i].esperado` | admitido por `retorno` |
| `casos` | puede estar vacío (ejercicio "sin casos") |
| desconocidos | `deny_unknown_fields` en todas las structs |

Mensajes: `"<ruta>: <problema>"`, p. ej. `casos[2].entrada[0]: se esperaba int`, `funcion.parametros[1].nombre: «s» repetido`.

Contrato JSON hacia el frontend (`camelCase`):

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

### Task 1: `TipoDato` — tipos de la firma

**Files:**
- Create: `src-tauri/src/ejercicios/mod.rs`, `src-tauri/src/ejercicios/tipos.rs`
- Modify: `src-tauri/src/lib.rs` (`mod ejercicios;`)

**Interfaces:**
- Produces:
  - `pub enum TipoDato { Int, Long, Double, Boolean, String, Lista(Box<TipoDato>) }` (`Debug, Clone, PartialEq, Eq`)
  - `impl std::str::FromStr for TipoDato` (`Err = String`): acepta `int|long|double|boolean|string` seguido de cero o más `[]`; espacios alrededor ignorados; cualquier otra cosa → `Err("tipo desconocido «<texto>»")`.
  - `impl std::fmt::Display for TipoDato` → la forma canónica (`int[][]`).
  - `pub fn comprobar(&self, v: &serde_json::Value, ruta: &str) -> Result<(), String>` → `Err("<ruta>: se esperaba <tipo>")`; en listas, la ruta del elemento que falla (`<ruta>[i]`).
  - `pub const MAX_ENTERO_SEGURO: i64 = 9_007_199_254_740_991;`

Rangos: `Int` = entero en `i32`; `Long` = entero con `|x| <= MAX_ENTERO_SEGURO`; `Double` = cualquier número finito (enteros incluidos); un número con decimales nunca es `Int`/`Long`.

- [ ] **Step 1: Tests que fallan** (en `tipos.rs`, `#[cfg(test)]`)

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

(`display_es_canonico`: un espacio dentro de `int []` es inválido; solo se recortan los extremos.)

- [ ] **Step 2:** `cd src-tauri && cargo test ejercicios::tipos` → FAIL (no compila: `TipoDato` no existe).
- [ ] **Step 3:** Implementar en `tipos.rs` según Interfaces.
- [ ] **Step 4:** `cargo test ejercicios::tipos` → 8 passed.
- [ ] **Step 5: Commit** `feat: tipos de datos de la firma de los ejercicios`

### Task 2: Modelo YAML y validación

**Files:**
- Create: `src-tauri/src/ejercicios/modelo.rs`, `src-tauri/src/ejercicios/validacion.rs`
- Modify: `src-tauri/Cargo.toml` (`serde-saphyr = { version = "2.2", default-features = false, features = ["deserialize", "serialize"] }` — comprobar los nombres de features en el `Cargo.toml` del crate; si difieren, usar los defaults y registrar la decisión)

**Interfaces:**
- Consumes: `TipoDato` (Task 1).
- Produces (`modelo.rs`, todas `Debug, Clone, Serialize, Deserialize` con `#[serde(deny_unknown_fields)]`):
  - `pub struct EjercicioYaml { pub version: u32, pub titulo: String, pub tema: String, pub dificultad: Dificultad, pub enunciado: String, pub funcion: Funcion, #[serde(default)] pub limite_ms: Option<u64>, #[serde(default)] pub plantillas: Option<Plantillas>, #[serde(default)] pub casos: Vec<Caso> }`
  - `#[serde(rename_all = "lowercase")] pub enum Dificultad { Facil, Media, Dificil }` (+ `Copy, PartialEq, Eq`)
  - `pub struct Funcion { pub nombre: String, pub parametros: Vec<Parametro>, pub retorno: String }`
  - `pub struct Parametro { pub nombre: String, pub tipo: String }`
  - `pub struct Plantillas { #[serde(default)] pub java: Option<String>, #[serde(default)] pub typescript: Option<String> }`
  - `pub struct Caso { pub entrada: Vec<serde_json::Value>, pub esperado: serde_json::Value, #[serde(default)] pub visible: bool }`
  - `pub fn parsear(texto: &str) -> Result<EjercicioYaml, String>` — `serde_saphyr::from_str`; el error se devuelve como texto legible (Display del error, que incluye línea/columna).
  - `pub const LIMITE_MS_POR_DEFECTO: u64 = 2000;`
- Produces (`validacion.rs`): `pub fn validar(e: &EjercicioYaml) -> Vec<String>` (vacío = válido), reglas de la tabla de arriba.

Palabras reservadas (constante en `validacion.rs`): Java `abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while var record yield true false null`; TypeScript `await debugger delete export function in let of typeof with any number string symbol undefined`. (La unión cubre ambas.)

- [ ] **Step 1: Tests que fallan** — en `validacion.rs`, con un helper `fn base() -> String` que devuelve un YAML válido (paréntesis balanceados, `esBalanceada(s: string): boolean`, 2 casos):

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

`base()` debe contener literalmente las subcadenas que los tests reemplazan: `version: 1`, `titulo: Paréntesis balanceados`, `tema: Pilas`, `dificultad: media`, `nombre: esBalanceada`, `- { nombre: s, tipo: string }` y `retorno: boolean`.
(`fn errores(y: &str) -> Vec<String> { validar(&parsear(y).unwrap()) }`.) Los tests marcados con comentario se escriben con el mismo patrón que los de arriba y el mensaje exacto indicado.

- [ ] **Step 2:** `cargo test ejercicios::validacion` → FAIL (no compila).
- [ ] **Step 3:** Añadir la dependencia, implementar `modelo.rs` y `validacion.rs`. El orden de los mensajes sigue el orden de los campos en la tabla; si un tipo de parámetro es inválido, no se comprueban los casos contra ese parámetro.
- [ ] **Step 4:** `cargo test ejercicios::validacion` → 14 passed.
- [ ] **Step 5: Commit** — dos commits: `chore: añade serde-saphyr para leer YAML` (solo Cargo.toml/Cargo.lock) y `feat: modelo y validación de ejercicio.yaml`.

### Task 3: `AppError` y carga de la carpeta

**Files:**
- Create: `src-tauri/src/error.rs`, `src-tauri/src/ejercicios/carga.rs`
- Modify: `src-tauri/Cargo.toml` (`thiserror = "2"`; `[dev-dependencies] tempfile = "3"`), `src-tauri/src/lib.rs` (`mod error;`)

**Interfaces:**
- Consumes: `parsear`, `validar`, `Dificultad` (Task 2).
- Produces:
  - `error.rs`: `#[derive(Debug, thiserror::Error)] pub enum AppError { #[error("{0}")] Io(#[from] std::io::Error), #[error("{0}")] Config(String), #[error("{0}")] Validacion(String) }` con `impl Serialize` manual → `{"tipo":"io"|"config"|"validacion","mensaje":"<Display>"}`. `pub type Resultado<T> = Result<T, AppError>;`
  - `carga.rs`: `#[derive(Debug, Clone, Serialize, PartialEq)] #[serde(rename_all = "camelCase")] pub struct ResumenEjercicio { pub id: String, pub titulo: String, pub tema: String, pub dificultad: Option<Dificultad>, pub num_casos: usize, pub errores: Vec<String> }`
  - `pub const ARCHIVO_EJERCICIO: &str = "ejercicio.yaml";`, `pub const TAMANO_MAXIMO: u64 = 1024 * 1024;`
  - `pub fn listar(carpeta: &Path) -> Resultado<Vec<ResumenEjercicio>>` — recorre los subdirectorios directos (ignora los que empiezan por `.` y los que no tienen `ejercicio.yaml`), ordena por `id`. Error de E/S en `carpeta` → `Err`; problema de un ejercicio → su `errores` (nunca `Err`). Lectura del archivo: si pesa más de `TAMANO_MAXIMO` → error `"ejercicio.yaml: supera 1 MB"`; si no es UTF-8 → `"ejercicio.yaml: no es texto UTF-8"`; error de parseo → `"ejercicio.yaml: <mensaje de parsear>"`. Nombres de carpeta no UTF-8 se omiten.

- [ ] **Step 1: Tests que fallan** (en `carga.rs`, con `tempfile::tempdir()` y el helper `base()` de Task 2 movido a un módulo `#[cfg(test)] pub(crate) mod fixtures` en `ejercicios/mod.rs`):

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
- [ ] **Step 3:** Implementar `error.rs` y `carga.rs`.
- [ ] **Step 4:** `cargo test` → todo verde.
- [ ] **Step 5: Commit** — `feat: tipo de error común serializable` y `feat: carga de ejercicios desde la carpeta del usuario`.

### Task 4: Configuración persistente

**Files:**
- Create: `src-tauri/src/config/mod.rs`
- Modify: `src-tauri/src/lib.rs` (`mod config;`)

**Interfaces:**
- Consumes: `AppError`, `Resultado` (Task 3).
- Produces:
  - `#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)] #[serde(rename_all = "camelCase")] pub struct Config { pub carpeta_ejercicios: PathBuf }` (campos futuros se añadirán con `#[serde(default)]`).
  - `pub const ARCHIVO_CONFIG: &str = "config.json";`
  - `pub fn cargar_o_crear(dir_config: &Path, carpeta_por_defecto: PathBuf) -> Resultado<Config>` — si no existe `dir_config/config.json`, crea el directorio y lo escribe con el valor por defecto; si existe pero no es JSON válido, lo renombra a `config.json.invalido` y crea uno nuevo (no se pierde la configuración del usuario sin rastro).
  - `pub fn guardar(dir_config: &Path, c: &Config) -> Resultado<()>` — escritura atómica: escribe `config.json.tmp` y renombra.
  - `pub fn carpeta_por_defecto(home: &Path, documentos: Option<&Path>) -> PathBuf` — Windows (`cfg!(windows)`): `documentos.unwrap_or(home)/CodeArena/ejercicios`; resto: `home/CodeArena/ejercicios`.

- [ ] **Step 1: Tests que fallan**: `crea_config_por_defecto_si_no_existe`, `lee_config_existente`, `config_corrupta_se_aparta_y_se_recrea` (comprueba que existe `config.json.invalido` con el contenido original), `guardar_y_volver_a_cargar_es_identico`, `carpeta_por_defecto_en_unix` (`#[cfg(not(windows))]`: `/h` → `/h/CodeArena/ejercicios`).
- [ ] **Step 2:** `cargo test config` → FAIL.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test` → verde.
- [ ] **Step 5: Commit** `feat: configuración persistente con carpeta de ejercicios`

### Task 5: Ejercicios de ejemplo y preparación de la carpeta

**Files:**
- Create: `src-tauri/ejemplos/<id>/ejercicio.yaml` × 6, `src-tauri/src/ejercicios/ejemplos.rs`
- Modify: `src-tauri/tauri.conf.json` (`bundle.resources: { "ejemplos/": "ejemplos/" }`)

**Interfaces:**
- Consumes: `listar` (Task 3), `AppError`.
- Produces: `pub fn preparar_carpeta(carpeta: &Path, ejemplos: &Path) -> Resultado<bool>` — si `carpeta` no existe: la crea (con padres) y copia recursivamente cada subcarpeta de `ejemplos`; devuelve `true`. Si existe y es directorio: no toca nada, `false`. Si existe y no es directorio: `Err(AppError::Config("la carpeta de ejercicios «<ruta>» no es un directorio"))`.

Ejemplos (todos con enunciado en Markdown con al menos un ejemplo y restricciones, plantillas Java y TypeScript que compilan y devuelven un valor por defecto, entre 6 y 10 casos, los 2–3 primeros `visible: true`):

| id | Título | Tema | Dificultad | Firma |
|---|---|---|---|---|
| `suma-de-dos-numeros` | Suma de dos números | Arreglos | facil | `dosSuma(nums: int[], objetivo: int): int[]` |
| `invertir-cadena` | Invertir una cadena | Cadenas | facil | `invertir(s: string): string` |
| `palindromo-valido` | Palíndromo válido | Cadenas | facil | `esPalindromo(s: string): boolean` |
| `busqueda-binaria` | Búsqueda binaria | Búsqueda | facil | `buscar(nums: int[], objetivo: int): int` |
| `parentesis-balanceados` | Paréntesis balanceados | Pilas | media | `esBalanceada(s: string): boolean` |
| `fusionar-intervalos` | Fusionar intervalos | Arreglos | media | `fusionar(intervalos: int[][]): int[][]` |

Los `esperado` se calculan a mano con cuidado (en la fase 4 el arnés los volverá a comprobar).

- [ ] **Step 1: Tests que fallan**: `ejemplos_incluidos_son_validos` (lista `CARGO_MANIFEST_DIR/ejemplos` con `listar` y exige 6 resúmenes con `errores` vacío), `preparar_carpeta_crea_y_copia_ejemplos`, `preparar_carpeta_no_toca_carpeta_existente` (un archivo previo sigue igual y no se copia nada), `preparar_carpeta_falla_si_es_archivo`.
- [ ] **Step 2:** `cargo test ejemplos` → FAIL.
- [ ] **Step 3:** Escribir los 6 YAML e implementar `preparar_carpeta`.
- [ ] **Step 4:** `cargo test` → verde.
- [ ] **Step 5: Commit** — `feat: seis ejercicios de ejemplo` (YAML) y `feat: copia de ejemplos al preparar la carpeta` (código + tauri.conf).

### Task 6: Comandos Tauri y arranque

**Files:**
- Create: `src-tauri/src/estado.rs`, `src-tauri/src/ejercicios/comandos.rs`, `src-tauri/src/config/comandos.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Tasks 3–5.
- Produces:
  - `pub struct EstadoApp { pub config: std::sync::Mutex<Config> }` gestionado con `app.manage`.
  - `#[tauri::command] pub fn ejercicios_listar(estado: State<EstadoApp>) -> Resultado<Vec<ResumenEjercicio>>`
  - `#[tauri::command] pub fn config_obtener(estado: State<EstadoApp>) -> Resultado<Config>`
  - `setup` en `run()`: `dir_config = app.path().app_config_dir()`, defecto con `home_dir()` y `document_dir().ok()`, `cargar_o_crear`, `ejemplos = app.path().resolve("ejemplos", BaseDirectory::Resource)`, `preparar_carpeta` (un error aquí se registra con `eprintln!` y no impide arrancar: el listado lo mostrará), `manage(EstadoApp)`. Registrar ambos comandos en `invoke_handler`.

- [ ] **Step 1:** Implementar (el cableado no tiene lógica propia; la cubren los tests de Tasks 3–5 y la verificación del Step 2).
- [ ] **Step 2: Verificar** con `cargo clippy --all-targets -- -D warnings` y `npm run tauri dev`: tras arrancar, `ls ~/CodeArena/ejercicios` muestra las 6 carpetas y existe `~/Library/Application Support/app.codearena.desktop/config.json` con `carpetaEjercicios`.
- [ ] **Step 3: Commit** `feat: comandos para listar ejercicios y leer la configuración`

### Task 7: Lógica del listado en TypeScript

**Files:**
- Create: `src/lib/tipos.ts`, `src/lib/listado.ts`, `src/lib/listado.test.ts`
- Modify: `package.json` (devDependency `vitest`, script `"test": "vitest run"`)

**Interfaces:**
- Produces:
  - `tipos.ts`: los tipos del contrato de arriba + `export const ETIQUETA_DIFICULTAD: Record<Dificultad, string> = { facil: 'Fácil', media: 'Media', dificil: 'Difícil' }`.
  - `listado.ts`:
    - `export type Columna = 'titulo' | 'tema' | 'dificultad' | 'puntuacion'`
    - `export interface Filtros { texto: string; tema: string | null; dificultad: Dificultad | null }`
    - `export function normalizar(s: string): string` — minúsculas, sin diacríticos (`NFD` + quitar `\p{M}`), `trim`.
    - `export function filtrar(lista: ResumenEjercicio[], f: Filtros): ResumenEjercicio[]` — texto contra `titulo` normalizado (subcadena); `tema`/`dificultad` exactos; `null` = todos.
    - `export function ordenar(lista: ResumenEjercicio[], col: Columna, dir: 'asc' | 'desc'): ResumenEjercicio[]` — copia ordenada; `localeCompare(…, 'es')`; dificultad por rango `facil < media < dificil < null`; desempate por `titulo`; `puntuacion` = desempate por título hasta la fase 6 (todavía no hay puntuaciones). Con errores (`errores.length > 0`) siempre al final, en ambas direcciones.
    - `export function temas(lista: ResumenEjercicio[]): string[]` — únicos, no vacíos, ordenados con `localeCompare(…, 'es')`.

- [ ] **Step 1: Tests que fallan** (`listado.test.ts`): `filtra_ignorando_tildes_y_mayusculas` ("BUSQUEDA" → "Búsqueda binaria"), `filtra_por_tema_y_dificultad_combinados`, `filtro_vacio_devuelve_todo`, `ordena_por_dificultad_asc_y_desc`, `ordena_titulos_con_tildes_en_espanol` ("Árboles" antes que "Búsqueda"), `ejercicios_con_errores_van_al_final_en_ambas_direcciones`, `ordenar_no_muta_la_entrada`, `temas_unicos_ordenados_sin_vacios`.
- [ ] **Step 2:** `npx vitest run` → FAIL.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `npm test` → 8 passed; `npm run check` → 0 errores.
- [ ] **Step 5: Commit** — `chore: añade Vitest` y `feat: filtrado y orden del listado de ejercicios`.

### Task 8: Pantalla "Listado de ejercicios"

**Files:**
- Create: `src/lib/api.ts`, `src/componentes/BarraLateral.svelte`, `src/componentes/InsigniaDificultad.svelte`, `src/pantallas/Listado.svelte`
- Modify: `src/App.svelte`

**Interfaces:**
- Consumes: comandos de Task 6 (`ejercicios_listar`, `config_obtener`), `listado.ts` y `tipos.ts` (Task 7).
- Produces: `api.ts`: `listarEjercicios(): Promise<ResumenEjercicio[]>`, `obtenerConfig(): Promise<Config>` sobre `invoke` de `@tauri-apps/api/core`; un rechazo llega como `ErrorApp`.

Comportamiento (artboard `Main` del diseño; medidas y colores de allí, vía tokens):
- `App.svelte`: layout barra lateral (220 px) + contenido. Barra lateral con logo (icono `</>` en `--accent` + "CodeArena") y un único enlace activo "Ejercicios". ("Mi progreso" y "Ajustes" se añaden en las fases que los construyen.)
- Cabecera: `h1` "Ejercicios", subtítulo "Elige un problema, escribe tu solución y pásala por los casos de prueba.", búsqueda (`input type="search"` con `label` oculto "Buscar ejercicio"), selects "Tema" ("Todos" + `temas()`) y "Complejidad" ("Todas", Fácil, Media, Difícil).
- Línea de resumen: "Mostrando N de M ejercicios" y "0 de M resueltos" (el progreso llega en la fase 6).
- Tabla: columnas Estado (icono "Sin intentar" para todos), Ejercicio, Tema, Complejidad (`InsigniaDificultad`), Mejor puntuación ("—"). Cabeceras ordenables con botones y `aria-sort`; clic en la columna activa invierte la dirección. Orden inicial: dificultad ascendente.
- Ejercicio con errores: en la columna Ejercicio, el título + insignia "Con errores" (`--err-bg`/`--err-text`) y un botón "Ver detalles" (`aria-expanded`) que despliega una fila con la lista de errores en `--font-mono`.
- Estados: cargando ("Cargando ejercicios…"); error de backend (mensaje de `ErrorApp` en un recuadro `--err-bg`); carpeta vacía ("No hay ejercicios en <carpetaEjercicios>."); filtros sin resultados ("No hay ejercicios con estos filtros.").
- Las filas no navegan todavía (la pantalla del ejercicio llega en la fase 3).

- [ ] **Step 1:** Implementar `api.ts`, componentes y pantalla.
- [ ] **Step 2: Verificar** con la skill `verificar` (pasos 1–4): `npm run check`, `npm test`, `cargo test`, y captura de la app en marcha. Comparar con el artboard `Main`: 6 ejercicios, filtros que reducen la tabla, orden al pulsar cabeceras, tema oscuro. Añadir temporalmente una carpeta `~/CodeArena/ejercicios/roto/ejercicio.yaml` inválida, recargar, capturar la fila "Con errores" desplegada, y borrar esa carpeta.
- [ ] **Step 3: Commit** — `feat: cliente tipado de los comandos de ejercicios`, `feat: barra lateral e insignia de dificultad`, `feat: pantalla de listado de ejercicios`.

## Pruebas manuales al cerrar la fase

1. Borrar `~/CodeArena/ejercicios` y arrancar: se recrea con los 6 ejemplos.
2. Escribir "busqueda" en la búsqueda: queda "Búsqueda binaria".
3. Filtro Tema = Cadenas + Complejidad = Fácil: 2 ejercicios.
4. Romper un `ejercicio.yaml` (quitar un `:`) y reabrir: aparece "Con errores" con línea y columna; el resto sigue.
