---
name: delegar-tarea
description: Delegar una tarea de un plan de docs/superpowers/plans/ a un agente en un worktree aislado y luego integrarla con cherry-pick. Úsala cuando una tarea no comparte archivos con la que estás haciendo y puede avanzar en paralelo.
---

# Delegar una tarea a un worktree

## Cuándo

- La tarea solo consume interfaces que **ya existen en HEAD** (o un contrato
  fijado en el plan) y no toca los archivos que estás editando tú.
- Es lo bastante grande para compensar el arranque en frío del agente.

## Lanzar

`Agent` con `isolation: "worktree"`, `subagent_type: "general-purpose"`.
Modelo: `sonnet` para tareas mecánicas con tests ya especificados; `opus` si
hay que razonar contenido (p. ej. calcular resultados esperados). El prompt
debe incluir:

1. Ruta del plan y **número de tarea**; que lea "Global Constraints", el
   contrato y solo su tarea. Ruta del spec para contexto.
2. Qué existe ya y dónde leer la API real (archivos concretos).
3. TDD estricto: tests con los nombres del plan primero, verlos fallar por el
   motivo correcto, implementar, suite verde.
4. Preparación del worktree: `npm install` (node_modules no se comparte);
   para cargo, `PATH="$HOME/.cargo/bin:$PATH"` (el sandbox puede rechazar
   `source`).
5. Commits exactos del plan, en español, **sin líneas de atribución**, y
   "no modifiques ningún otro archivo".
6. Estilo del código vecino (TS sin punto y coma, comillas simples; Rust con
   comentarios en español, sin `unwrap` fuera de tests).
7. Informe corto: SHAs, rama, línea de resumen de tests, desviaciones.

## Integrar

1. Revisar el código del agente: `git show "<rama>:<ruta>"` (con comillas: en
   zsh `$B:src` aplica el modificador `:s`).
2. `git cherry-pick <sha1> <sha2>` en orden, para conservar los commits pequeños.
3. Reinstalar si cambió `package.json` y correr la skill `verificar`.
4. `git worktree remove --force .claude/worktrees/<agente>` y
   `git branch -D <rama>`.
5. Línea en el ledger del plan: `Task N: complete (commits a..b, por agente en
   worktree, cherry-pick; tests: …)` y las decisiones del agente como `Ruling:`.
