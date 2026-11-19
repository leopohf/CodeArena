---
name: verificar
description: Ejecuta la verificación completa de CodeArena (tipos y build del frontend, cargo check/clippy/test del backend) y opcionalmente arranca la app. Úsala al terminar cada tarea o fase, antes de hacer commit o de declarar algo como terminado.
---

# Verificar CodeArena

Corre los pasos en orden y detente en el primero que falle. Redirige la salida
larga a un archivo (scratchpad o `.superpowers/`) y lee solo la cola.

1. Toolchain de Rust en el PATH de esta shell:
   `source "$HOME/.cargo/env"`
2. Frontend, desde la raíz del repo:
   - `npm run check` → debe terminar con `0 ERRORS 0 WARNINGS`.
   - `npm run build` → debe terminar con `✓ built`.
   - Si existe el script `test` en `package.json`: `npm test`.
3. Backend, en `src-tauri/`:
   - `cargo check` → sin warnings.
   - `cargo clippy --all-targets -- -D warnings` → sin errores.
   - `cargo test` → todas las líneas `test result: ok`.
4. Solo si se pide comprobar la app en marcha:
   - Lanza `npm run tauri dev` en segundo plano con la salida a un log.
   - Espera a que el log contenga `target/debug/codearena` (el log lleva
     códigos ANSI: busca esa subcadena, no la línea completa).
   - Captura solo la ventana de la app (hay permisos de Grabación de pantalla
     y Accesibilidad):
     ```bash
     B=$(osascript -e 'tell application "System Events" to tell (first process whose name is "codearena") to get {position, size} of window 1' | tr -d ' ')
     screencapture -x -R"$B" <scratchpad>/captura.png
     ```
     y léela con Read para revisar la interfaz.
   - DevTools no se puede leer desde la shell. Para comprobar errores de CSP,
     fuentes o estado interno, añade en `src/App.svelte` una sonda **temporal**
     que pinte esos datos en pantalla (p. ej. un listener de
     `securitypolicyviolation`, `document.fonts`), captura, y revierte con
     `git checkout src/App.svelte`. Nunca hagas commit de la sonda.
   - Para interactuar (los clics de AppleScript no llegan al webview), compila
     una vez `swiftc -O .claude/skills/verificar/clic.swift -o <scratchpad>/clic`
     y usa `<scratchpad>/clic X Y`. X e Y son puntos de pantalla: toma el punto
     en la captura, divide entre la escala (ancho de la captura en px / ancho
     de la ventana en puntos, ≈2 en Retina) y suma la posición de la ventana.
     Antes, trae la app al frente:
     `osascript -e 'tell application "System Events" to tell (first process whose name is "codearena") to set frontmost to true'`.
     Para escribir: `osascript -e 'tell application "System Events" to keystroke "texto"'`.
     Los `<select>` nativos no se pueden manejar así: cúbrelos con tests.
   - Si se renombraron o borraron archivos de `src-tauri/ejemplos/`, Tauri no
     limpia las copias viejas de `src-tauri/target/{debug,release}/ejemplos/`
     (y el `.app` las incluiría): borra esas dos carpetas y haz
     `touch src-tauri/tauri.conf.json` para que el build script las regenere.
   - Datos temporales de prueba (p. ej. un ejercicio roto en
     `~/CodeArena/ejercicios/`) se borran al terminar, archivo a archivo.
   - Editar un archivo con la app abierta prueba también la recarga en
     caliente (el log muestra `hmr update`).
   - Al terminar: `pkill -f target/debug/codearena; pkill -f "node.*vite"`.

Informa el resultado de cada paso con la línea de salida que lo demuestra. Si
algo falla, no lo des por bueno: indica el paso, el error y sigue con
superpowers:systematic-debugging.
