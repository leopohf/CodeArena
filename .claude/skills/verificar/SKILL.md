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
   - No se pueden hacer capturas de pantalla en esta máquina: pide al usuario
     que confirme lo visual (ventana, tema, errores de CSP en DevTools).
   - Al terminar: `pkill -f target/debug/codearena; pkill -f "node.*vite"`.

Informa el resultado de cada paso con la línea de salida que lo demuestra. Si
algo falla, no lo des por bueno: indica el paso, el error y sigue con
superpowers:systematic-debugging.
