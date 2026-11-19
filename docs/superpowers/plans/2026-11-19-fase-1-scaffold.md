# Fase 1 — Scaffold Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Proyecto Tauri 2 + Svelte 5 + TypeScript llamado `codearena` que abre una ventana vacía titulada "CodeArena", con los tokens visuales del diseño, CSP estricta, capabilities mínimas y perfil release optimizado.

**Architecture:** Frontend Svelte 5 plano sobre Vite (sin SvelteKit: menos peso y sin router que no necesitamos aún) en la raíz del repo; backend Rust en `src-tauri/` creado con `tauri init`. Las fuentes se empaquetan localmente (nada de Google Fonts: la CSP no permite red y la app debe funcionar offline).

**Tech Stack:** Rust (rustup, edición 2021), Tauri 2.12, `@tauri-apps/cli` 2.12, Svelte 5, Vite, TypeScript, `@fontsource-variable/inter`, `@fontsource-variable/jetbrains-mono`.

**Spec:** `docs/superpowers/specs/2026-11-19-codearena-design.md`

## Global Constraints

- Nombre de producto: `CodeArena`; paquete/crate: `codearena`; identificador: `app.codearena.desktop`.
- Tauri 2 únicamente (capabilities/permissions; ninguna API de Tauri 1, sin `allowlist`).
- Rust edición 2021.
- Perfil release: `lto = true`, `codegen-units = 1`, `opt-level = "s"`, `strip = true`, `panic = "abort"`.
- Sin librerías de UI; CSS propio con tokens como variables CSS. Tema oscuro por defecto, claro opcional.
- CSP estricta: la UI no hace peticiones de red (la IA se llama desde Rust).
- Commits pequeños: uno por paso "Commit"; mensajes en español con prefijo convencional (`chore:`, `feat:`, `docs:`).
- Trabajar en la rama `diseno-codearena`.

## Review Focus

- Ventana con contenido vacío en tema oscuro: no debe haber destello blanco al arrancar → `body` con fondo del token y `backgroundColor` de la ventana fijado en `tauri.conf.json`.
- La CSP rompe Vite HMR en `tauri dev` si no permite `ws://localhost:*` en desarrollo → usar `devCsp` separada (Task 3, verificado al arrancar `tauri dev` sin errores CSP en consola).
- Fuentes que no cargan por CSP (`font-src`) → verificación manual en Task 4.
- `prefers-color-scheme: light` no debe cambiar el tema: el oscuro es el predeterminado y el claro solo se activa por ajuste (`data-theme="light"`) → verificación manual en Task 4.
- Build release que no cumpla el tamaño: medir y anotar el baseline en Task 5 (no bloqueante en esta fase).

---

### Task 1: Instalar la toolchain de Rust

**Files:** ninguno (entorno de la máquina).

- [ ] **Step 1: Instalar rustup (perfil por defecto, toolchain stable)**

Run: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile default`

- [ ] **Step 2: Verificar**

Run: `source "$HOME/.cargo/env" && rustc --version && cargo --version`
Expected: `rustc 1.9x.x` y `cargo 1.9x.x` (cualquier stable ≥ 1.85).

No hay commit en esta tarea.

### Task 2: Frontend Svelte 5 + TypeScript con Vite

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `tsconfig.app.json`, `tsconfig.node.json`, `svelte.config.js`, `index.html`, `src/main.ts`, `src/App.svelte`, `src/vite-env.d.ts`, `.gitignore`
- Delete (del template): `src/lib/Counter.svelte`, `src/assets/`, `public/vite.svg`, `src/app.css`

- [ ] **Step 1: Generar el template en un directorio temporal y moverlo a la raíz**

Run: `npm create vite@latest codearena -- --template svelte-ts` dentro del scratchpad, copiar su contenido a la raíz del repo (sin sobrescribir `docs/`), y `npm install`.

- [ ] **Step 2: Limpiar el template**

`package.json`: `"name": "codearena"`, `"private": true`, `"version": "0.1.0"`. Borrar los archivos de ejemplo listados arriba. `index.html`: `<html lang="es">`, `<title>CodeArena</title>`, sin favicon de Vite. `App.svelte`: un `<main></main>` vacío. `vite.config.ts`: añadir `clearScreen: false`, `server: { port: 1420, strictPort: true }`, `envPrefix: ['VITE_', 'TAURI_ENV_']`, `build: { target: 'es2022' }`. `.gitignore`: el del template + `src-tauri/target/`.

- [ ] **Step 3: Verificar tipos y build**

Run: `npm run check && npm run build`
Expected: `svelte-check found 0 errors and 0 warnings` y `dist/` generado sin errores.

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "chore: scaffold frontend Svelte 5 + TypeScript con Vite"
```

### Task 3: Backend Tauri 2

**Files:**
- Create: `src-tauri/` (vía `tauri init`): `Cargo.toml`, `build.rs`, `src/main.rs`, `src/lib.rs`, `tauri.conf.json`, `capabilities/default.json`, `icons/`
- Modify: `package.json` (devDependency `@tauri-apps/cli`, script `"tauri": "tauri"`; dependency `@tauri-apps/api`)

**Interfaces:**
- Produces: `codearena_lib::run()` en `src-tauri/src/lib.rs`, llamado desde `main.rs`. Fases siguientes registran comandos en el `tauri::Builder` de `run()`.

- [ ] **Step 1: Instalar CLI y API**

Run: `npm i -D @tauri-apps/cli@^2 && npm i @tauri-apps/api@^2`

- [ ] **Step 2: Inicializar Tauri**

Run: `npx tauri init --ci --app-name CodeArena --window-title CodeArena --frontend-dist ../dist --dev-url http://localhost:1420 --before-dev-command "npm run dev" --before-build-command "npm run build"`

- [ ] **Step 3: Ajustar `src-tauri/Cargo.toml`**

`[package] name = "codearena"`, `edition = "2021"`, `[lib] name = "codearena_lib"`, `crate-type = ["staticlib", "cdylib", "rlib"]`. Quitar `tauri-plugin-log` y cualquier plugin que añada el init. Añadir:

```toml
[profile.release]
lto = true
codegen-units = 1
opt-level = "s"
strip = true
panic = "abort"
```

- [ ] **Step 4: Ajustar `tauri.conf.json`**

- `productName: "CodeArena"`, `version: "0.1.0"`, `identifier: "app.codearena.desktop"`.
- Ventana `main`: `title: "CodeArena"`, `width: 1280`, `height: 800`, `minWidth: 900`, `minHeight: 600`, `backgroundColor: "#0E1014"`.
- `app.security.csp`: `"default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost"`.
- `app.security.devCsp`: igual pero `connect-src ipc: http://ipc.localhost ws://localhost:1420`.
- `app.withGlobalTauri: false`.

(`style-src 'unsafe-inline'` es necesario porque Svelte y xterm.js aplican estilos en línea.)

- [ ] **Step 5: Capabilities mínimas**

`src-tauri/capabilities/default.json`: `identifier: "default"`, `windows: ["main"]`, `permissions: ["core:default"]`. Nada más en esta fase.

- [ ] **Step 6: `lib.rs` sin plugins**

`pub fn run()` construye `tauri::Builder::default()` y llama `.run(tauri::generate_context!())`, terminando con `.expect("error al iniciar CodeArena")`. `main.rs` mantiene `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` y llama `codearena_lib::run()`.

- [ ] **Step 7: Verificar compilación y tests**

Run: `cd src-tauri && cargo check && cargo test`
Expected: compila sin warnings; `test result: ok. 0 passed`.

- [ ] **Step 8: Verificar arranque**

Run: `npm run tauri dev`
Expected: se abre una ventana titulada "CodeArena", fondo oscuro, sin errores CSP en la consola del webview (DevTools con clic derecho → Inspeccionar). Cerrar la ventana termina el proceso.

- [ ] **Step 9: Commit (dos commits)**

```bash
git add package.json package-lock.json && git commit -m "chore: añade CLI y API de Tauri 2"
git add src-tauri && git commit -m "feat: backend Tauri 2 con CSP estricta, capabilities mínimas y perfil release"
```

### Task 4: Tokens visuales y fuentes locales

**Files:**
- Create: `src/styles/tokens.css`, `src/styles/base.css`
- Modify: `src/main.ts` (importar estilos y fuentes), `package.json`

- [ ] **Step 1: Instalar fuentes**

Run: `npm i @fontsource-variable/inter @fontsource-variable/jetbrains-mono`

- [ ] **Step 2: `src/styles/tokens.css`**

Variables en `:root` (oscuro, valores del diseño) y redefinidas en `:root[data-theme="light"]`. Sin `prefers-color-scheme`: el tema lo decide el ajuste.

| Token | Oscuro | Claro |
|---|---|---|
| `--bg` | `#0E1014` | `#F7F8FA` |
| `--bg-sidebar` | `#13161C` | `#EEF0F4` |
| `--surface` | `#161920` | `#FFFFFF` |
| `--surface-raised` | `#1D212A` | `#F1F3F7` |
| `--selected` | `#1F2633` | `#E3EAF6` |
| `--border` | `#2A2F3A` | `#D5DAE3` |
| `--border-strong` | `#343A47` | `#C2C8D3` |
| `--divider` | `#22262F` | `#E4E7EC` |
| `--text` | `#E7E9EE` | `#14171C` |
| `--text-soft` | `#C9CED8` | `#353B47` |
| `--text-muted` | `#A0A8B8` | `#5A6272` |
| `--text-faint` | `#5D6575` | `#8A92A2` |
| `--accent` | `#7AB4FF` | `#1F5FBF` |
| `--on-accent` | `#0E1014` | `#FFFFFF` |
| `--ok` / `--ok-bg` / `--ok-text` | `#4FD18B` / `#143224` / `#6FE0A2` | `#1E8A52` / `#DDF3E6` / `#14663B` |
| `--warn` / `--warn-bg` / `--warn-text` | `#F2B45A` / `#3A2C12` / `#F5C46F` | `#B26A00` / `#FBEBD0` / `#7A4A00` |
| `--err` / `--err-bg` / `--err-text` | `#FF8A7A` / `#3D1A18` / `#FF9C8F` | `#C4372B` / `#FBE0DC` / `#9A2A20` |
| `--terminal-bg` | `#0A0C0F` | `#FFFFFF` |

Más: `--font-ui: "Inter Variable", system-ui, sans-serif`, `--font-mono: "JetBrains Mono Variable", ui-monospace, monospace`, `--radius: 8px`, `--radius-lg: 12px`.

- [ ] **Step 3: `src/styles/base.css`**

`box-sizing: border-box` global; `html, body { margin: 0; height: 100%; background: var(--bg); color: var(--text); font-family: var(--font-ui); font-size: 14px; }`; `#app { height: 100%; }`; `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }`; sin transiciones ni animaciones.

- [ ] **Step 4: Importar en `src/main.ts`**

Importar `@fontsource-variable/inter`, `@fontsource-variable/jetbrains-mono`, `./styles/tokens.css`, `./styles/base.css`, en ese orden.

- [ ] **Step 5: Verificar**

Run: `npm run check && npm run build`, luego `npm run tauri dev`.
Expected: sin errores; en DevTools, `getComputedStyle(document.body).fontFamily` empieza por `"Inter Variable"` y la pestaña Network muestra las `.woff2` cargadas desde `self` sin errores CSP. Con el SO en modo claro, la ventana sigue oscura. `document.documentElement.dataset.theme = 'light'` en la consola cambia a claro.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat: tokens de color del diseño (oscuro/claro) y fuentes locales"
```

### Task 5: Medir el baseline del build release

**Files:**
- Create: `docs/rendimiento.md`

- [ ] **Step 1: Build release**

Run: `npm run tauri build -- --bundles app`
Expected: genera `src-tauri/target/release/bundle/macos/CodeArena.app`.

- [ ] **Step 2: Medir**

- Tamaño del binario: `ls -lh src-tauri/target/release/codearena`
- Tamaño del `.app`: `du -sh src-tauri/target/release/bundle/macos/CodeArena.app`
- RAM en reposo: abrir la app, esperar 10 s y sumar el RSS de `CodeArena` y sus procesos WebKit (`ps -axo rss,comm | grep -Ei 'codearena|WebKit'`). Anotar la cifra como aproximada: los procesos WebKit compartidos pueden contarse de más.
- Arranque: cronometrar a mano desde el lanzamiento hasta que se pinta la ventana, 3 veces.

- [ ] **Step 3: Registrar en `docs/rendimiento.md`**

Una tabla con fecha, fase ("1 — scaffold"), plataforma (macOS x86_64), las medidas y los objetivos (binario < 15 MB, RAM < 100 MB, arranque < 1 s).

- [ ] **Step 4: Commit**

```bash
git add docs/rendimiento.md && git commit -m "docs: baseline de rendimiento tras el scaffold"
```

## Pruebas manuales al cerrar la fase

1. `npm run tauri dev` abre la ventana "CodeArena" en oscuro, sin destello blanco.
2. Cerrar la ventana termina el proceso (`ps` sin `codearena`).
3. `npm run tauri build -- --bundles app` produce el `.app` y este arranca.
