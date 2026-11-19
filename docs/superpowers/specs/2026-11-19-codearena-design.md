# CodeArena — Diseño

Fecha: 2026-11-19
Estado: borrador para aprobación

## 1. Intención

CodeArena es una aplicación de escritorio (Windows, macOS, Linux) para que
**estudiantes practiquen programación resolviendo ejercicios** en su propio
computador. El estudiante elige un ejercicio, escribe una función en **Java o
TypeScript**, la prueba contra casos de prueba y ve su progreso. Puede generar
ejercicios nuevos y casos de prueba con IA. Tiene una terminal real integrada
para experimentar.

La aplicación debe ser **ligera** en ejecución y en interfaz.

Origen: hay una especificación técnica previa (terminal + chat IA) y un diseño
de UI (canvas "Ejercita"). El diseño de UI define el **producto**; la
especificación técnica define el **stack, la calidad y los requisitos no
funcionales**. Donde chocan, manda lo decidido en este documento.

Diseño UI: https://claude.ai/artifact/Y6Z1osZkpDSbqVZfWqFAPi
(pantallas: Listado de ejercicios, Ejercicio · casos de prueba,
Ejercicio · terminal, Perfil del usuario).

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos**
- Cargar ejercicios desde una carpeta local del usuario (formato YAML).
- Resolver ejercicios "por función" en Java y TypeScript, con editor integrado.
- Ejecutar (casos visibles) y Enviar (todos los casos, puntuación, registro).
- Terminal real (PTY) integrada en la pantalla del ejercicio.
- Progreso local del estudiante, exportable a JSON o YAML.
- Generar con IA: ejercicios nuevos y casos de prueba.
- Verificar e instalar el entorno (JDK, Node.js) mediante scripts.

**No-objetivos (por ahora)**
- Chat con asistente IA (el botón "Asistente IA" del diseño no se muestra; el
  layout deja sitio para añadirlo después).
- Servidor, cuentas de usuario, profesores, sincronización.
- Otros lenguajes distintos de Java y TypeScript.
- Varias pestañas de terminal en la interfaz (el backend sí soporta varias
  sesiones).

**Anti-objetivos** (fallaría aunque "funcione")
- Una app pesada: binario > 15 MB, > 100 MB de RAM en reposo, arranque > 1 s.
- Que un bucle infinito o una solución lenta del estudiante cuelgue la app.
- Que la API key llegue al frontend o aparezca en logs.
- Que la IA modifique la carpeta del usuario sin que vea y confirme el resultado.
- Ejecutar cualquier comando (instalación, etc.) sin confirmación explícita.

## 3. Restricciones

- **Stack (de la especificación):** Tauri 2 (capabilities/permissions, nada de
  APIs de Tauri 1), Rust edición 2021 + `tokio`, Svelte 5 + TypeScript + Vite,
  CSS propio. `@xterm/xterm` + `addon-fit` + `addon-webgl` (fallback canvas),
  `portable-pty`, `reqwest` (streaming SSE), `serde`/`serde_json`, `keyring`.
- **Añadidos necesarios:** `serde_yaml` (o equivalente mantenido, ver §11) para
  ejercicios y exportación; CodeMirror 6 como editor; `marked` + `DOMPurify`
  para renderizar el enunciado en Markdown; `tauri-plugin-dialog` para elegir
  carpeta y guardar exportaciones.
- **Perfil release:** `lto = true`, `codegen-units = 1`, `opt-level = "s"`,
  `strip = true`, `panic = "abort"`.
- **Rendimiento:** binario < 15 MB, RAM en reposo < 100 MB con una terminal,
  arranque en frío < 1 s, la terminal soporta salidas grandes (cat de 50 MB)
  sin bloquear la UI.
- *(Decisión del diseñador)* Los objetivos de RAM y arranque se miden y
  exigen en macOS (máquina de desarrollo); en Windows (WebView2, más pesado)
  y Linux se miden y se informan, sin ser bloqueantes.
- **Entorno del estudiante:** la app NO incluye JDK ni Node (romperían el
  límite de tamaño). Requisitos: JDK ≥ 17 y Node.js ≥ 22.18 (ejecuta `.ts`
  nativamente por "type stripping", sin `tsx` ni `tsc`).
- **Máquina de desarrollo:** macOS; Rust aún no está instalado (hay que
  instalar `rustup` en la fase 1). Node 24 disponible.

## 4. Enfoques considerados (ejecución de soluciones)

| Enfoque | Ventajas | Inconvenientes |
|---|---|---|
| **A. Arnés generado por la app** (elegido) | Solo requiere JDK y Node; rápido; poco código; control total de tiempos y resultados | Hay que traducir tipos a Java/TS |
| B. Frameworks reales (JUnit, Vitest) | Mensajes de error familiares | Descarga dependencias, segundos por ejecución, requiere internet; contrario a "ligero" |
| C. Ejecutar dentro de la terminal visible | Ninguna relevante | Mezcla salidas, sin tiempos ni cortes fiables (descartado) |

El usuario eligió **A**. También eligió evaluación **por función** (frente a
stdin/stdout): el estudiante implementa una función con firma fija.

## 5. Formato de ejercicio

Cada ejercicio es una **carpeta** dentro de la carpeta de ejercicios del
usuario. El nombre de la carpeta es el `id` del ejercicio.

Todo lo que se guarda en disco (nombres de archivo, claves y valores de
formato, configuración, progreso, exportaciones) está **en inglés** (decisión
del usuario). El contenido para el estudiante (títulos, enunciados) y la
interfaz, en español.

```
<exercises-folder>/
  balanced-parentheses/
    exercise.yaml       ← definición
    Solution.java       ← solución del estudiante en Java (creada desde plantilla)
    solution.ts         ← solución del estudiante en TypeScript
```

`exercise.yaml`:

```yaml
version: 1
title: Paréntesis balanceados
topic: Pilas
difficulty: medium           # easy | medium | hard
statement: |
  Dada una cadena `s` que contiene solo `( ) [ ] { }`, devuelve `true`
  si está balanceada.
  ...                        # Markdown (con ejemplos y restricciones)
function:
  name: esBalanceada
  parameters:
    - { name: s, type: string }
  returns: boolean
time_limit_ms: 2000          # por caso; opcional, por defecto 2000
templates:                   # opcional; si falta, se genera desde la firma
  java: |
    public class Solution {
        public static boolean esBalanceada(String s) {
            return false;
        }
    }
  typescript: |
    export function esBalanceada(s: string): boolean {
      return false;
    }
cases:
  - input: ["()"]            # lista de argumentos, en orden
    expected: true
    visible: true            # visibles: Ejecutar; todos: Enviar
  - input: ["((("]
    expected: false
```

**Tipos soportados** (firma de la función):

| Tipo YAML | Java | TypeScript | JSON |
|---|---|---|---|
| `int` | `int` | `number` | número entero (32 bits) |
| `long` | `long` | `number` | número entero (53 bits seguros) |
| `double` | `double` | `number` | número (comparación con tolerancia 1e-6) |
| `boolean` | `boolean` | `boolean` | booleano |
| `string` | `String` | `string` | cadena |
| `T[]` (anidable: `int[][]`) | `T[]` | `T[]` | lista |

Sin objetos/mapas, `null`, árboles ni listas enlazadas en v1.

**Validación:** al cargar, cada `exercise.yaml` se valida (campos
obligatorios, tipos conocidos, que cada caso tenga tantos argumentos como
parámetros y valores compatibles con sus tipos). Un ejercicio inválido aparece
en el listado marcado como "con errores", con el motivo, sin romper el resto.

**Ejercicios de ejemplo:** la app incluye ~6 ejercicios (fácil y media) como
recursos. En el primer arranque se copian a la carpeta por defecto
`<Documentos>/CodeArena` (en macOS `~/Documents/CodeArena`; decisión del
usuario): cada ejercicio, con su solución, es una subcarpeta directa. La
carpeta es configurable en Ajustes.

## 6. Ejecución (arnés generado)

Flujo al pulsar **Ejecutar** (casos `visible: true`) o **Enviar** (todos):

1. Rust guarda el editor en disco (`Solution.java` / `solution.ts`).
2. Crea un directorio temporal, copia la solución y genera el arnés:
   - **TypeScript:** `runner.mts` que importa `./solution.ts`, recorre los
     casos (embebidos como JSON), mide el tiempo de cada uno con
     `performance.now()`, captura excepciones y escribe un resultado JSON por
     caso. Se ejecuta con `node runner.mts`.
   - **Java:** `CodeArenaRunner.java` con los argumentos de cada caso como
     **literales Java** generados (sin parser JSON en Java), y un serializador
     mínimo de resultados a JSON generado por la app. `javac` + `java`.
3. Los resultados se escriben en un **archivo de resultados** (ruta pasada por
   argumento), de modo que lo que el estudiante imprima (`System.out`,
   `console.log`) no se mezcle; esa salida se muestra aparte como "Salida".
4. **La comparación la hace Rust**, no el arnés: compara el valor obtenido
   (JSON) con `esperado` según el tipo de retorno (igualdad profunda; `double`
   con tolerancia).
5. **Límites:** un solo proceso para todos los casos. Rust aplica un tiempo
   total (`time_limit_ms × nº casos` + margen de compilación/arranque) y mata el
   árbol de procesos si se excede. Casos sin resultado → "Tiempo excedido"
   (el que estaba en curso) y "No ejecutado" (los siguientes). Salida
   capturada limitada (p. ej. 1 MB) para evitar desbordes.
6. **Resultados por caso:** Superado / Fallido (esperado vs obtenido) /
   Error (excepción con mensaje) / Tiempo excedido / No ejecutado. Errores de
   compilación de Java se muestran completos.
   **Casos ocultos (decisión del usuario):** muestran solo su resultado
   ("Caso oculto · Fallido"), sin entrada, esperado ni obtenido, hasta que el
   estudiante acumula **5 envíos fallidos** (puntuación < 100) en ese
   ejercicio; a partir de ahí se revelan completos. *(Decisión del
   diseñador: el contador es por ejercicio, sumando ambos lenguajes.)* El
   backend no envía los datos ocultos al frontend mientras no se revelen.
7. **Puntuación** (solo Enviar): `round(superados / total × 100)`. Se registra
   el envío en el progreso.

Limitación aceptada: Node con "type stripping" no comprueba tipos ni admite
sintaxis TS no borrable (`enum`, `namespace`). Se documenta en la ayuda; una
comprobación con `tsc` queda como mejora futura.

## 7. Pantallas (según el diseño)

Paleta, tipografías (Inter, JetBrains Mono) y componentes del diseño. Tema
oscuro por defecto, tema claro opcional. Tokens de color como variables CSS.

1. **Listado de ejercicios** (`Main`): barra lateral (Ejercicios, Mi progreso,
   Ajustes); búsqueda; filtros por tema y complejidad; tabla ordenable (estado,
   ejercicio, tema, complejidad, mejor puntuación); "X de Y resueltos".
   Botón **"Nuevo ejercicio con IA"**. Todos los ejercicios admiten Java y
   TypeScript (decisión del usuario). *(Decisión del diseñador)* Estado:
   resuelto (100 en cualquiera de los dos lenguajes), intentado, sin
   intentar; "Mejor puntuación" = la mejor entre ambos lenguajes; el historial
   registra el lenguaje de cada envío.
2. **Ejercicio** (`Ejercicio`): cabecera (volver, título, dificultad, tema,
   selector Java/TypeScript, Ejecutar, Enviar); izquierda enunciado Markdown;
   derecha editor CodeMirror con guardado automático; panel inferior con
   pestañas **Casos de prueba** (puntuación, barra de casos, tabla
   entrada/esperado/obtenido/resultado, salida del programa) y **Terminal**.
   Si el ejercicio no tiene casos, el panel ofrece **"Generar casos con IA"**.
   El panel inferior se puede ocultar con Ctrl/Cmd+J y redimensionar.
3. **Mi progreso** (`Perfil`): nombre (configurable en Ajustes), lenguaje más
   usado, último envío; tarjetas (resueltos, puntuación media, envíos, % de
   casos superados); barras por complejidad y por tema; historial de envíos.
   Botón **Exportar** (JSON o YAML).
4. **Ajustes** (modal): carpeta de ejercicios, nombre, tema, fuente
   monoespaciada y tamaño, shell, rutas de JDK/Node (opcional, para forzar),
   IA (proveedor, modelo, URL base, temperatura, API key → llavero).
5. **Entorno** (sección de Ajustes y aviso en el arranque): estado de JDK y
   Node; si falta algo, "Instalar…" muestra el comando y pide confirmación.

## 8. Módulos

```
src-tauri/src/
  lib.rs / main.rs   setup, registro de comandos, estado
  error.rs           AppError (thiserror), serializable al frontend
  config/            ajustes en JSON (directorio de config de la app)
  ejercicios/        carga, validación y escritura de exercise.yaml; plantillas
  ejecucion/         generación de arnés Java/TS, procesos, timeouts, comparación
  progreso/          registro de envíos (progress.json en el directorio de datos), exportación
  pty/               PtyManager (sesiones por ID, Channel<Vec<u8>>, lotes ~8 ms/16 KB)
  entorno/           detección de JDK/Node y ejecución de scripts de instalación
  ai/                trait AiProvider (streaming) + Anthropic + compatible OpenAI;
                     generación de ejercicios y de casos
src/ (Svelte 5)
  lib/ pantallas, componentes, stores, wrappers tipados de comandos
scripts/
  check.sh / install.sh      macOS (Homebrew) y Linux (apt/dnf)
  check.ps1 / install.ps1    Windows (winget)
```

**Terminal:** se abre al activar la pestaña Terminal, con `cwd` = carpeta del
ejercicio y la shell por defecto ($SHELL / pwsh o powershell.exe). Al salir del
ejercicio o cerrar la ventana se mata el proceso y se liberan recursos.

**Progreso** (`progress.json`): lista de envíos `{exercise, title, date,
language, passed, total, score, duration_ms}`. Las estadísticas se
calculan a partir de él. Exportar = este registro + resumen calculado, en JSON
o YAML, a la ruta que elija el usuario.

## 9. IA (solo generación)

- `AiProvider` con método de streaming; implementaciones **Anthropic** y
  **compatible con OpenAI** (incluye Ollama). Proveedor, modelo, URL base y
  temperatura configurables; API key solo en Rust vía `keyring`.
- **Esperados verificados (decisión del usuario):** la IA **no** escribe los
  valores esperados. Genera las **entradas** y una **solución de referencia**;
  la app ejecuta la referencia con el arnés de §6 y los resultados obtenidos
  se convierten en `esperado`. Si la referencia falla (error, tiempo
  excedido) en alguna entrada, esa entrada se descarta y se avisa.
  La referencia se guarda en la carpeta del ejercicio como
  `reference/Reference.java` o `reference/reference.ts` *(decisión del
  diseñador: un solo lenguaje, TypeScript si Node está disponible, si no
  Java)*; el estudiante podría leerla, se acepta.
- **Nuevo ejercicio:** formulario (tema, dificultad, descripción opcional).
  La IA devuelve enunciado, firma, plantillas para **ambos lenguajes**,
  entradas y referencia (se muestra en streaming). La app valida con el mismo
  validador de §5, ejecuta la referencia para obtener los esperados y
  muestra todo para revisión (editable). Al confirmar se crea la carpeta. Si
  no valida, se muestra el error y se puede reintentar.
- **Generar casos:** para un ejercicio existente, la IA propone entradas
  nuevas; los esperados salen de la referencia del ejercicio (si no tiene, la
  IA genera también la referencia). Se muestran para revisión y al confirmar
  se añaden a `exercise.yaml`.
- Cancelación de una generación en curso.
- No se registran en logs la API key ni el contenido completo de los prompts.

## 10. Seguridad

- Capabilities mínimas de Tauri 2: solo los comandos propios y el plugin de
  diálogo.
- **CSP estricta.** Desviación de la especificación: como todas las llamadas a
  la IA las hace Rust (`reqwest`), el webview **no necesita** `connect-src` a
  endpoints de IA; la CSP solo permite IPC de Tauri. Es más estricto que lo
  pedido.
- Validación de todo lo que llega del frontend: IDs de ejercicio sin `..` ni
  separadores, rutas dentro de la carpeta de ejercicios, tamaños máximos,
  dimensiones de terminal acotadas.
- El código del estudiante se ejecuta con sus propios permisos (es su
  máquina); se protege la app con timeouts y límites de salida, no con sandbox.
- Scripts de instalación: nunca sin confirmación; se muestra el comando exacto.
  *(Decisión del diseñador)* Tras confirmar, el script se ejecuta **en la
  terminal integrada**: el usuario ve cada paso y escribe ahí su contraseña
  si `sudo`/UAC la piden; la app nunca maneja contraseñas. Si en macOS no hay
  Homebrew, el script no lo instala por su cuenta: muestra el comando oficial
  de instalación de Homebrew y las alternativas (instaladores de Adoptium y
  nodejs.org).

## 11. Decisiones dejadas al implementador

- Crate YAML concreto (`serde_yaml` está archivado; valorar `serde_yml` u otro
  mantenido) — elegir uno mantenido y justificarlo.
- Nombres exactos de comandos Tauri y estructura interna de módulos.
- Detalles visuales no cubiertos por el diseño (modal de Ajustes, pantalla de
  generación con IA, estado vacío), siguiendo los tokens del diseño.
- Contenido de los ~6 ejercicios de ejemplo.
- Tests unitarios en Rust para la lógica no trivial: validación de YAML,
  generación de literales Java, comparación de resultados, parseo de SSE,
  agrupado de salida del PTY.

## 12. Fases (sustituyen al plan de la especificación)

Cada fase termina con código, comandos para ejecutar, lista de pruebas
manuales y tests; se detiene para revisión.

1. **Scaffold:** instalar Rust; Tauri 2 + Svelte 5 + TS; ventana "CodeArena";
   tokens de diseño; perfil release.
2. **Ejercicios:** formato YAML, validador, carga de carpeta, ejemplos,
   pantalla Listado.
3. **Pantalla de ejercicio:** enunciado Markdown + editor CodeMirror, guardado
   de la solución en la carpeta del ejercicio.
4. **Ejecución:** arnés TS y Java, Ejecutar/Enviar, panel Casos de prueba.
5. **Terminal:** PTY + xterm en el panel inferior.
6. **Progreso:** registro de envíos, Mi progreso, exportación JSON/YAML.
7. **Entorno:** scripts check/install y su integración.
8. **IA:** proveedores, llavero, ajustes, generar ejercicio y casos.
9. **Pulido y build:** tema claro, atajos, empaquetado para las tres
   plataformas con GitHub Actions (macOS, Windows, Linux), **sin firma de
   código por ahora** (decisión del usuario), dejando la configuración lista
   para añadirla; verificación de criterios de rendimiento.

## 13. Identidad

- Nombre: **CodeArena** (`codearena`).
- Identificador: **`app.codearena.desktop`** *(inventado a petición del
  usuario, no ligado a GitHub; cambiarlo después implica que el SO trate la
  app como otra distinta: nueva carpeta de config/datos y nueva entrada en el
  llavero)*.
