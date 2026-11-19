# Rendimiento

Objetivos (diseño §3): binario < 15 MB · RAM en reposo < 100 MB con una
terminal · arranque en frío < 1 s. Se exigen en macOS; en Windows y Linux se
miden y se informan.

## Mediciones

| Fecha | Fase | Plataforma | Binario | `.app` | RAM en reposo | Arranque |
|---|---|---|---|---|---|---|
| 2026-11-19 | 1 — scaffold | macOS x86_64 | 3,5 MB | 3,8 MB | ≈ 98 MB | 0,79–0,88 s |

### Cómo se midió (fase 1)

- **Binario y `.app`:** `ls -lh` / `du -sh` tras `npm run tauri build -- --bundles app`.
- **RAM:** suma del RSS de `codearena` (52,8 MB) y sus procesos WebKit
  (WebContent 21,3 MB, GPU 14,1 MB, Networking 9,9 MB) 10 s después de abrir
  la app. Es una cota alta: el RSS cuenta páginas de bibliotecas del sistema
  que comparten otros procesos. Todavía no hay terminal abierta (llega en la
  fase 5), así que el margen hasta 100 MB es estrecho y hay que vigilarlo.
- **Arranque:** desde `open -n` hasta que existe la ventana (consultado con
  AppleScript, lo que añade algo de latencia). Se descartó la primera
  ejecución, que esperó el permiso de Accesibilidad del sistema.
