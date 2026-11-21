# Phase 10 — Pending Checks Plan

> **Status: in progress.** Task 4 (Java) done 2026-11-21; Tasks 1–3 (Anthropic) pending, user's decision.
>
> **Origin (2026-11-21, user's decision):** Phase 8 was verified live only with a local Ollama model; the user chose not to spend API credit then. This phase holds the checks that need the user: a real Anthropic run and Java Run from the UI. It changes code only if a check fails.

**Goal:** Confirm that the AI features work end to end against the real Anthropic API, and that a generated exercise runs in Java from the UI.

**Context:** Branch `fase-8-ia`, PR #5 (CI green on macOS, Ubuntu and Windows). Plan of the work being checked: `docs/superpowers/plans/2026-11-20-phase-8-ai.md`. Spec: `docs/superpowers/specs/2026-11-19-codearena-design.md` §9.

## Constraints

- The user types the API key in Settings › IA. It is never pasted into a command line, a file or the chat.
- API calls are billed to the user's Anthropic Console account, separately from any claude.ai subscription. Expected cost of this phase: under 1 USD with `claude-opus-5-5`, a fraction of a cent with `claude-haiku-5-5`. "Probar conexión" spends no tokens.
- Test data (generated exercises, submissions in `progress.json`, the key in the keychain) is removed afterwards, item by item.
- A failure found here gets a fix with a test, a review, and a small commit with no attribution lines.

---

### Task 1: Anthropic connection

- [ ] Settings › IA: provider "Anthropic", model `claude-opus-5-5` (or `claude-haiku-5-5` to keep it cheap), server `https://api.anthropic.com`, "Guardar".
- [ ] Paste the key, "Guardar clave" → "Configurada"; the field is empty again.
- [ ] `grep` `~/Library/Application Support/app.codearena.desktop/config.json` and the dev log for the first 8 characters of the key → no match.
- [ ] "Probar conexión" → "✓ Conexión correcta. Modelo … disponible."
- [ ] Change the model to `claude-no-existe`, "Probar conexión" → the Spanish 404 message ("No se encontró el modelo o la URL base."); restore the model.

### Task 2: New exercise with Anthropic

- [ ] "Nuevo ejercicio con IA", easy topic with a short description → the streamed text appears while the AI answers.
- [ ] The request is accepted. This is the check that matters most: it confirms the API takes the request body (`output_config.format` with the JSON schema, including the nullable `reference` field of the cases schema, `effort`, `fallbacks: "default"` with the `anthropic-beta: server-side-fallback-2026-07-01` header). A 400 here means the schema or a field needs to change; the error text names the field.
- [ ] The review shows a coherent statement, multi-line templates that compile, and cases with expected values; any discarded input has a reason.
- [ ] "Crear ejercicio" → it appears in the list without errors and opens; `reference/reference.ts` (or `reference/Reference.java`) exists.

### Task 3: Generate cases with Anthropic

- [ ] In the new exercise, "Generar casos con IA", 5 cases → accepted (this exercises the cases schema with `reference: null`).
- [ ] "Añadir 5 casos" → `exercise.yaml.bak` exists and "Enviar" counts the new cases.

### Task 4: Java Run from the UI

**Done 2026-11-21 by the user** on the sample "Suma de dos números" (`two-sum`): Run passed, Submit 100, a wrong answer and a syntax error were reported correctly. Test files and the submission were removed afterwards.
- [x] Open the generated exercise (or any sample), switch "Lenguaje" to Java.
- [x] The editor shows `Solution.java` with the template; write a correct solution.
- [x] "Ejecutar" → visible cases pass; "Enviar" → score 100.
- [x] Break the solution on purpose (wrong result) → "Ejecutar" shows the failing case with expected vs obtained; a syntax error shows the compiler message with the line in `Solution.java`.

### Task 5: Cleanup and record

- [ ] Delete the test exercise folder file by file, remove its submissions from `progress.json`, "Borrar clave" (keychain entry gone: `security find-generic-password -s app.codearena.desktop` fails).
- [ ] Record the outcome in this plan and in PR #5 (or a follow-up PR if #5 is already merged).
