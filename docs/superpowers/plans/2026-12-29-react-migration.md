# React Migration Implementation Plan

> **Superseded on 2027-01-01** by [`2027-01-01-gpui-migration.md`](2027-01-01-gpui-migration.md): React used more memory. Do not execute it.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace Svelte 5 with React 19 in the frontend, keeping every feature.

**Architecture:** First, tests that describe the uncovered features pass on Svelte. Then each screen is rewritten as `X.tsx` + `X.module.css` on one branch, using the untouched `src/lib/`. The same tests and screenshots judge both versions.

**Tech Stack:** React 19, TypeScript 6, Vite 8, CSS Modules, CodeMirror 6, xterm 6, Vitest, Playwright, Tauri 2.

**Spec:** [`../specs/2026-12-29-react-migration-design.md`](../specs/2026-12-29-react-migration-design.md). Read it too: §5 is the feature list and §6 the translation rules.

---

## Resume here

1. Read the spec, then the status table and the log below.
2. Look at the real state:
   ```bash
   git status --short && git branch --show-current && git log --oneline -8
   git ls-files 'src/*.svelte'      # what is still to port
   gh pr list
   ```
3. Continue at the first unchecked step. If the table and git disagree, git is right: fix the table.
4. At the end of each task tick its steps, update the table, log any deviation, and commit this file with the task.

Only one worktree at a time may use port 1420. A process listening there from another worktree makes the tests judge the wrong code: check with `lsof -i :1420`.

| Phase | Tasks | Branch | Status | PR |
|---|---|---|---|---|
| 0. Safety net on Svelte | 1–5 | `test/react-migration-safety-net` | in progress | — |
| 1–2. Tooling, shell and list | 6–7 | `refactor/react-migration` | pending | — |
| 3. Progress and settings | 8–10 | same | pending | — |
| 4. Exercise | 11–12 | same | pending | — |
| 5. AI generation | 13–14 | same | pending | — |
| 6. Clean-up and release checks | 15–16 | same | pending | — |

**Svelte reference commit** (merge of PR 1, set in Task 6): —

### Measurements

| Build | Startup chunk (gzip) | `.app` | RAM, list | RAM, one terminal | Cold start |
|---|---|---|---|---|---|
| Svelte (Task 5) | 34.3 kB (11.5 kB) · total 90.0 kB (33.6 kB) | 6.8 MB | 75–87 MB | 127–136 MB | 0.63–0.71 s |
| React (Task 16) | — | — | — | — | — |

### Decision and deviation log

| Date | Task | What and why |
|---|---|---|
| 2026-12-29 | — | No `StrictMode`, no ESLint, CSS Modules, npm, two PRs (spec §4) |
| 2026-12-29 | 6 | `e2e/global-setup.ts` opens an exercise, which does not exist in React until Task 12. A temporary Playwright config skips it |
| 2026-12-29 | 5 | `visual/global-setup.ts` warms Vite on `/` (without opening an exercise) so 6 cold WebKit workers do not time out on first load |

## Global Constraints

- Interface text stays in Spanish, exactly as today; code, tests, commits and docs are in English.
- New packages: only `react`, `react-dom`, `@vitejs/plugin-react`, `@types/react`, `@types/react-dom`.
- `src/lib/`, `src/styles/` and `src-tauri/src/` are not modified. In phases 1–6, neither are the tests and fixtures in `e2e/`.
- No `StrictMode`. Default exports for components.
- Keep every `role`, `aria-*`, `id`, `title`, `data-terminal` and class name: tests and `lib/shortcuts.ts` depend on them.
- Every bare tag selector becomes a class in CSS Modules, placed before its variants (spec §6, rules 5 and 6).
- Commits follow Conventional Commits, with no AI attribution. Run the `verify` skill before committing code.
- Port by reading the `.svelte` file, never from memory. Delete it in the commit that adds its `.tsx`.

## Review Focus

1. The shortcut fires twice before the UI updates → only one run starts (Task 4).
2. The student leaves while the shell is still starting → that shell is killed (Task 4).
3. The student types a name and clicks the close button → the name is saved (Task 3).
4. The student leaves during an AI generation → it is cancelled and nothing fails later (Task 2).
5. The case count field is emptied → "Generar" is disabled and nothing is requested (Task 2).

## New files

| File | Responsibility |
|---|---|
| `src/main.tsx` | Entry point |
| `src/App.tsx`, `src/components/*.tsx`, `src/screens/*.tsx` | One per Svelte file, same name |
| `*.module.css` beside each | Its styles |
| `src/components/ErrorBoundary.tsx` | Fallback when a lazy part fails |
| `src/components/useClientSize.ts` | Measured size of an element |
| `e2e/ai.spec.ts`, `e2e/terminal.spec.ts` | New coverage |
| `visual/screens.spec.ts`, `playwright.visual.config.ts` | Temporary screenshot comparison; removed in Task 16 |
| `playwright.migration.config.ts` | Temporary, no global setup; removed in Task 12 |

---

# Phase 0 — Safety net on Svelte (PR 1)

All tests in this phase must **pass on Svelte**. If one fails, the test has misread the current behaviour: correct the test, not the app. To prove a new test can fail, break the behaviour temporarily in the `.svelte` file, see it fail, and restore the file.

### Task 1: Fake backend and selectors

**Files:** Modify `e2e/fixtures/scenario.ts`, `e2e/fixtures/tauri-mock.ts`, `e2e/exercise.spec.ts`, `e2e/exercise-list.spec.ts`

**Interfaces — Produces**, on `Scenario`:
- `aiKeys: AiKeyStatus` (default both `false`)
- `drafts: { exercise: ExerciseDraft; cases: CasesDraft }`
- `picked: Record<string, Partial<Config>>` (default `{}`): what a `config_pick_*` command changes; absent means the dialog was cancelled

- [x] **Step 1: Create the branch** from an updated `main`: `git switch -c test/react-migration-safety-net`
- [x] **Step 2: Add the scenario data.** `drafts.exercise`: title `Contar vocales`, topic `Cadenas`, difficulty `easy`, statement `Cuenta las **vocales**.`, function `countVowels(text: string): int`, both templates non-null, two visible cases (`["hola"]`→`2`, `["xyz"]`→`0`), `discarded: ['Caso 3: tipo incorrecto']`. `drafts.cases`: two cases (`[[1,2],3]`→`[0,1]` visible, `[[5,5],10]`→`[0,1]` hidden), `reference: null`, `discarded: []`
- [x] **Step 3: Add the commands to `handle`**

| Command | Answer |
|---|---|
| `ai_generate_exercise` / `ai_generate_cases` | `s.drafts.exercise` / `s.drafts.cases` |
| `exercise_create` | `'reverse'` (an exercise that exists in `details`) |
| `exercise_add_cases` | adds `args.draft.cases.length` to `s.details[id].numCases`; returns `null` |
| `ai_key_status` | `s.aiKeys` |
| `ai_key_set` / `ai_key_delete` | sets `s.aiKeys[args.provider]` to `true` / `false`; returns `null` |
| `config_pick_*` | `null` without `s.picked[cmd]`; otherwise merges it into `s.config` and returns `s.config` |
| `config_clear_tool_path` | deletes `javaHome` or `nodePath`; returns `s.config` |
| `config_clear_shell` | deletes `appearance.shell`; returns `s.config` |

- [x] **Step 4: Make `ai_cancel` end a delayed generation at once.** In `installTauriMock`:

```ts
const cancelGeneration = new Map<number, () => void>()

// In invoke, instead of the plain delay:
if (delay) {
  const cancelled = await new Promise<boolean>((resolve) => {
    setTimeout(() => resolve(false), delay)
    if (cmd.startsWith('ai_generate_')) {
      cancelGeneration.set(args.generation as number, () => resolve(true))
    }
  })
  if (cancelled) throw { kind: 'cancelled', message: 'Cancelado' }
}

// In handle:
case 'ai_cancel':
  cancelGeneration.get(args.generation as number)?.()
  return null
```

- [x] **Step 5: Make class selectors work with hashed names**

| Now | Becomes |
|---|---|
| `.summary` | `[class*="summary"]` |
| `.message` | `p[class*="message"]` |
| `tbody tr:not(.error-row)` | `tbody tr:not([class*="error-row"])` |
| `.title > :first-child` | `[class*="title"] > :first-child` |

- [x] **Step 6: Verify.** `npm run check` → no errors. `npm run test:e2e` → all pass
- [x] **Step 7: Commit** `test: extend the fake backend and make selectors framework-neutral`

### Task 2: AI generation tests

**Files:** Create `e2e/ai.spec.ts`

**Interfaces — Consumes:** Task 1. The event channel of a call is `call.args.onEvent.channel`; send with `page.evaluate(([id, m]) => window.__mock.send(id, m), …)`. Use `delays` of `60_000` to hold a generation open.

- [x] **Step 1: Write the group `generate exercise`** (`test.describe`)

| Test | Assertions |
|---|---|
| streams the answer and shows the stage | after two `text` events `Hola ` and `mundo`, `getByLabel('Respuesta de la IA')` has text `Hola mundo`; a `validating` stage event shows `Validando…` |
| cancelling returns to the form | `ai_cancel` called with the same `generation`; the `Tema` field keeps its text |
| an error can be retried | with `failures.ai_generate_exercise`, the alert contains its message; after deleting the failure, `Reintentar` reaches the draft; both calls have an equal `request` |
| an untouched draft is discarded without asking | one click on `Descartar` shows the list |
| an edited draft asks first | alert `Has editado el borrador. ¿Descartarlo de todos modos?`; `Seguir editando` hides it; `Sí, descartar` leaves |
| editing changes preview, reason and cases | statement `Nuevo **texto**` shows bold text in the preview; empty title shows `Escribe un título.` and disables `Crear ejercicio`; `Quitar caso 1` leaves one row; unticking the last visible case shows `Al menos un caso debe ser visible.` |
| creates the exercise and opens it | `exercise_create` receives the trimmed edited title and the remaining cases; heading `Invertir cadena` appears |
| leaving cancels the generation (Review Focus 4) | `← Volver a Ejercicios` while generating → one `ai_cancel`; the list is shown |
| the missing-provider warning goes away once configured | warning visible; `Abrir Ajustes › IA` opens that section; save a key and close; warning gone |

- [x] **Step 2: Write the group `generate cases`** (`test.describe`)

| Test | Assertions |
|---|---|
| rejects counts outside 1–20 | for `0`, `21` and empty (Review Focus 5), `Generar` is disabled; `ai_generate_cases` never called |
| adds only the chosen cases | unticking `Añadir caso 1` changes the button to `Añadir 1 caso`; `exercise_add_cases` gets one case; the dialog closes and `exercise_get` was called again |
| Escape closes it in every phase | checked in form, error and review |
| a failed save keeps the dialog | alert shows the message; the button is enabled again |

- [x] **Step 3: Run** `npx playwright test e2e/ai.spec.ts --repeat-each=3` → all pass
- [x] **Step 4: Commit** `test: cover AI generation in the UI`

### Task 3: Settings and progress tests

**Files:** Modify `e2e/settings-progress.spec.ts`

- [x] **Step 1: Write the settings tests**

| Test | Assertions |
|---|---|
| saves the name on blur, also when closing (Review Focus 3) | fill, click `Cerrar ajustes` → one `config_set_name` with the new name |
| changing the folder reloads the list | `picked.config_pick_exercises_folder` set → new path shown and `exercises_list` called twice |
| theme, font and size apply at once | `Claro` → `html[data-theme=light]`; size `18 px` → `--code-size: 18px`; system font → `--font-mono` starts with `ui-monospace` |
| a failed appearance save is reverted | alert shown and `data-theme` back to `dark` |
| chooses and clears the shell | path shown, then `El predeterminado de tu sistema` |
| the AI model is required for compatible servers | choose `openai`, `Guardar` → alert `Indica el modelo.` and no `config_set_ai` |
| tests the connection after saving | `config_set_ai` comes before `ai_test_connection`; status `✓ Conexión correcta` |
| the key leaves the field once saved | field empty, `Clave guardada`, state `Configurada`; `Borrar clave` → `Sin configurar` |
| Tab stays inside the dialog | Shift+Tab from the first control focuses the last one |

- [x] **Step 2: Write the environment tests** (scenario with Java `missing`)

| Test | Assertions |
|---|---|
| Escape closes only the confirmation | `Instalar…` opens the `alertdialog` with `brew install java` and `Cancelar` focused; Escape hides it; dialog `Ajustes` still visible |
| settings cannot close while a script runs | `Ejecutar` → `pty_spawn_script` with `script: 'install', tool: 'java'`; `Cerrar ajustes` disabled; after sending `0` on `onExit` it is enabled and `environment_status` was called again |
| chooses and clears a JDK | `Usar otro JDK…`, then `Quitar ruta elegida` appears; clicking it calls `config_clear_tool_path` with `tool: 'java'` |

- [x] **Step 3: Write the progress tests**

| Test | Assertions |
|---|---|
| the export menu works with the keyboard | opens with `JSON` focused; ArrowDown → `YAML`; ArrowDown → `JSON`; Escape returns focus to `Exportar` |
| a click outside closes the export menu | menu hidden |
| shows the history in pages | 60 submissions → 50 rows and `Ver más (10 restantes)`; click → 60 rows and no button |

- [x] **Step 4: Run** `npx playwright test e2e/settings-progress.spec.ts --repeat-each=3` → all pass
- [x] **Step 5: Commit** `test: cover settings, environment and progress interactions`

### Task 4: Exercise and terminal tests

**Files:** Modify `e2e/exercise.spec.ts`; create `e2e/terminal.spec.ts`

- [x] **Step 1: Write the exercise tests**

| Test | Assertions |
|---|---|
| a failed save blocks leaving and switching language | `failures.solution_write`; type; click `Ejercicios` → alert `Tus cambios todavía no se han guardado. Revisa el error e inténtalo de nuevo.` and still on the exercise; choosing TypeScript leaves the select on `java` |
| leaving at once saves pending code | type, click `Ejercicios` immediately → `solutions['two-sum/java']` contains the text |
| leaving cancels the run | `delays.solution_run = 60_000`; run, leave → one `solution_cancel` with the `run` of `solution_run` |
| two shortcut events start one run (Review Focus 1) | two `keydown` events dispatched on `document.body` in one `page.evaluate` (`metaKey` on Mac, else `ctrlKey`) → one `solution_run` |
| the keyboard resizes and remembers the panels | `ArrowRight` on `Ancho del enunciado` → `aria-valuenow` and `codearena.statementWidth` are both `504`; `ArrowUp` on `Altura del panel de resultados y terminal` → `288` in `codearena.panelHeight` |
| dragging resizes and remembers | drag the vertical line 60 px right in 5 moves → stored `540`; still `540` after reopening the exercise |
| switching language back and forth keeps both solutions | edit Java, switch to TypeScript and back → the edit is there, and `solution_write` was never called with `typescript` |

- [x] **Step 2: Write the terminal tests.** Channels: `args.onOutput.channel` and `args.onExit.channel` of `pty_spawn`. Send output as `new Uint8Array([104, 105]).buffer`, built inside `page.evaluate`

| Test | Assertions |
|---|---|
| draws and acknowledges the output | after sending 2 bytes, `pty_ack` calls add up to `bytes: 2` |
| sends what is typed | type `ls` → joined `pty_write` data is `ls`, with `session: 1` |
| keeps the shell and the editor across tabs | go to `Casos de prueba` and back → one `pty_spawn`, no `pty_kill`; `.cm-content` visible throughout |
| restarts after the shell ends | send `null` on `onExit` → `Reiniciar terminal`; click → second `pty_spawn` |
| kills the shell on leaving | `pty_kill` with `session: 1` |
| kills a shell that was still starting (Review Focus 2) | `delays.pty_spawn = 1000`; leave before it resolves → `pty_kill` once it does |
| tells the backend its new size | resize the panel with the keyboard → a `pty_resize` for the session |

- [x] **Step 3: Run** `npx playwright test e2e/exercise.spec.ts e2e/terminal.spec.ts --repeat-each=3` → all pass
- [x] **Step 4: Commit** `test: cover saving, splitters and the terminal life cycle`

### Task 5: Visual baseline, measurements and PR 1

**Files:** Create `visual/screens.spec.ts`, `playwright.visual.config.ts`; modify `.gitignore`, `tsconfig.e2e.json`

- [x] **Step 1: Write the config.** Copy of `playwright.config.ts` with `testDir: 'visual'`, no `globalSetup` (it needs the exercise screen), `retries: 0`, `snapshotDir: '.visual-baseline'`, and `expect.toHaveScreenshot: { maxDiffPixels: 0, animations: 'disabled', caret: 'hide' }`. Add `.visual-baseline/` to `.gitignore`, and `visual/**/*.ts` and the config to the `include` of `tsconfig.e2e.json`
- [x] **Step 2: Write the spec.** It uses the `app` fixture with `page.clock.setFixedTime(new Date('2026-12-29T12:00:00Z'))` and waits for `document.fonts.ready`. For each theme (`dark`, `light`) and size (1280×768, 900×568) it captures:
  - list; list with the environment warning and error details open; start dialog in timed mode
  - progress; progress with the export menu open
  - settings: four sections; AI with the compatible provider; install confirmation
  - exercise: initial; run result; submit result; compile error; history; viewing an attempt; timed; terminal tab with `.xterm` masked
  - generation: form with warning; review. Cases dialog: form; review
- [x] **Step 3: Create the baseline.** `npx playwright test -c playwright.visual.config.ts --update-snapshots`, then run without the flag twice → all pass both times. If a screen is unstable, fix its cause in the spec, not the threshold
- [x] **Step 4: Measure Svelte.** `npm run build` (startup chunk and gzip), `npm run tauri build -- --bundles app`, `du -sh` of the `.app`, `.claude/skills/verify/measure-ram.sh <app>`, one terminal open, and cold start as `docs/performance.md` describes. Fill in the Measurements table
- [x] **Step 5: Verify and commit** with the `verify` skill: `test: add a visual baseline for the React migration`
- [ ] **Step 6: Open PR 1** with the repository template, after the user agrees to push. Merge once CI is green and threads are resolved

> **The baseline is missing (new clone or machine)?** With port 1420 free:
> ```bash
> git worktree add ../codearena-svelte <Svelte reference commit>
> cd ../codearena-svelte && npm ci
> npx playwright test -c playwright.visual.config.ts --update-snapshots
> cp -R .visual-baseline ../CodeArena/
> cd ../CodeArena && git worktree remove ../codearena-svelte
> ```
> `git worktree remove` refuses if files would be lost; read what it lists before forcing it.

---

# Phases 1–2 — Tooling, shell and list

### Task 6: React tooling and app shell

**Depends on:** PR 1 merged.

**Files:**
- Create: `src/main.tsx`, `src/App.tsx`, `src/App.module.css`, `src/components/{ErrorBoundary,Sidebar,Logo}.tsx`, `src/components/{Sidebar,Logo}.module.css`, `playwright.migration.config.ts`
- Modify: `package.json`, `package-lock.json`, `vite.config.ts`, `tsconfig.app.json`, `index.html`
- Delete: `src/main.ts`, `src/App.svelte`, `src/components/{Sidebar,Logo}.svelte`, `svelte.config.js`

**Interfaces — Produces:**
```ts
// App.tsx
export default function App(props: { initialConfig: Config | null }): ReactNode
// Sidebar.tsx
export type Section = 'list' | 'progress'
export default function Sidebar(props: { current: Section; onNavigate: (to: Section) => void; onSettings: () => void }): ReactNode
// Logo.tsx
export default function Logo(props: { size?: number; label?: string }): ReactNode
// ErrorBoundary.tsx
export default class ErrorBoundary extends Component<{ fallback: ReactNode; children: ReactNode }, { failed: boolean }>
```

- [ ] **Step 1: Branch.** Update `main`, `git switch -c refactor/react-migration`, and write the merge commit of PR 1 as "Svelte reference commit" above
- [ ] **Step 2: Swap the packages**
```bash
npm uninstall svelte @sveltejs/vite-plugin-svelte svelte-check @tsconfig/svelte
npm install react@19 react-dom@19
npm install -D @vitejs/plugin-react@6 @types/react@19 @types/react-dom@19
```
Script `check`: `tsc -p tsconfig.app.json && tsc -p tsconfig.node.json && tsc -p tsconfig.e2e.json`
- [ ] **Step 3: Configure.** In `vite.config.ts`, `import react from '@vitejs/plugin-react'` and `plugins: [react()]`; nothing else changes. `index.html` loads `/src/main.tsx`. `tsconfig.app.json`:
```json
{
  "compilerOptions": {
    "tsBuildInfoFile": "./node_modules/.tmp/tsconfig.app.tsbuildinfo",
    "target": "es2023",
    "lib": ["ES2023", "DOM", "DOM.Iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "types": ["vite/client"],
    "jsx": "react-jsx",
    "strict": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "verbatimModuleSyntax": true,
    "moduleDetection": "force",
    "noEmit": true
  },
  "include": ["src/**/*.ts", "src/**/*.tsx"]
}
```
- [ ] **Step 4: Add `playwright.migration.config.ts`**
```ts
import base from './playwright.config'

// Temporary: global-setup opens an exercise, which React lacks until Task 12.
export default { ...base, globalSetup: undefined }
```
- [ ] **Step 5: Write `src/main.tsx`** in today's order: fonts and styles, `await getConfig().catch(() => null)`, `applyAppearance`, then `createRoot(document.getElementById('app')!).render(<App initialConfig={config} />)`
- [ ] **Step 6: Port `Logo`, `Sidebar` and `ErrorBoundary`.** `Logo` builds its gradient id with `useId()`
- [ ] **Step 7: Port `App`** with state `view`, `settings`, `listVersion`, `settingsClosed`, `banner`, `bannerDismissed`, `config`. The settings shortcut is a `window` listener calling a `useEffectEvent`. Until a screen's own task adds its `lazy` import, its branch renders `null`. The load-error blocks become the `ErrorBoundary` fallbacks, with the same texts. Settings has no message today: its fallback is `null`
- [ ] **Step 8: Verify.** `npm run check` clean, `npm test` passes, `npm run build` ends in `✓ built`. `npx playwright test -c playwright.migration.config.ts -g "sidebar marks"` passes
- [ ] **Step 9: Commit** `refactor: replace the Svelte toolchain and app shell with React`

### Task 7: Exercise list

**Files:** Port `DifficultyBadge`, `StartDialog` (`src/components/`) and `ExerciseList` (`src/screens/`), each `.svelte` → `.tsx` + `.module.css`; modify `src/App.tsx`

**Interfaces — Produces:**
```ts
DifficultyBadge(props: { difficulty: Difficulty })
StartDialog(props: { exercise: ExerciseSummary & { maxMinutes: number }; onStart: (minutes: number | null) => void; onCancel: () => void })
ExerciseList(props: { onOpen: (id: string, minutes: number | null) => void; banner?: string | null; onConfigure?: () => void; onDismiss?: () => void; onGenerate?: () => void })
```

- [ ] **Step 1: Port `DifficultyBadge` and `StartDialog`.** Focus the checked radio in a mount effect
- [ ] **Step 2: Port `ExerciseList`.** Load in a mount effect. Filters use `''` for "Todos"/"Todas" and pass `null` to `filterExercises`. `expanded` is a `Set` replaced on change. The opening button is kept in a ref to return the focus
- [ ] **Step 3: Render it in `App`** with `key={listVersion}`
- [ ] **Step 4: Verify.** `npx playwright test -c playwright.migration.config.ts e2e/exercise-list.spec.ts` → all pass except these three, which need later screens: `opening an exercise shows the start dialog…`, `timed mode offers minutes…`, `the environment warning opens…`
- [ ] **Step 5: Compare** the list and start dialog: `npx playwright test -c playwright.visual.config.ts -g "list|start dialog"`.
- [ ] **Step 6: Commit** `refactor: port the exercise list to React`

---

# Phase 3 — Progress and settings

### Task 8: Progress screen

**Files:** Port `src/screens/ProgressScreen.svelte`; modify `src/App.tsx`

**Interfaces — Produces:** `ProgressScreen(props: { onOpen: (id: string) => void })`

- [ ] **Step 1: Port it.** Opening the menu uses `flushSync` and then focuses the first item. `onfocusout` becomes `onBlur`. The outside click is a `window` listener that ignores the menu and its button. `now` is fixed with `useState(() => new Date())`
- [ ] **Step 2: Verify.** `npx playwright test -c playwright.migration.config.ts e2e/settings-progress.spec.ts -g "progress"` → the `progress` group passes (`saves the name and the progress screen shows it` waits for Task 9); its screenshots match
- [ ] **Step 3: Commit** `refactor: port the progress screen to React`

### Task 9: Settings — general, appearance and AI

**Files:** Port `SettingsModal`, `AppearanceSection`, `AiSection` in `src/components/`; modify `src/App.tsx`

**Interfaces — Produces:**
```ts
export type SettingsSection = 'general' | 'appearance' | 'environment' | 'ai'
SettingsModal(props: { section?: SettingsSection; onClose: () => void; onConfigChange: (config: Config) => void })
AppearanceSection(props: { config: Config; onConfigChange: (config: Config) => void })
AiSection(props: { config: Config; onConfigChange: (config: Config) => void })
```

- [ ] **Step 1: Port `SettingsModal`.** `section` is only the initial value. Its CSS for `input`, `h3`, `nav button` and similar must use classes, or it would restyle the sections inside it. The environment branch renders `null` until Task 10
- [ ] **Step 2: Port `AppearanceSection` and `AiSection`.** The AI form is a draft: it is not re-synced when `config` changes
- [ ] **Step 3: Load it from `App`** with `lazy`, importing `SettingsSection` with `import type` so the chunk stays separate
- [ ] **Step 4: Verify.** `npx playwright test -c playwright.migration.config.ts e2e/settings-progress.spec.ts` → all pass except the environment tests and `switches section`. Screenshots of the three sections match
- [ ] **Step 5: Commit** `refactor: port the settings dialog to React`

### Task 10: Terminal and environment

**Files:** Port `Terminal` and `EnvironmentSection` in `src/components/`; modify `src/components/SettingsModal.tsx`

**Interfaces — Produces:**
```ts
Terminal(props: { target: TerminalTarget; active: boolean; onExit?: (code: number | null) => void })
EnvironmentSection(props: { onBusy: (busy: boolean) => void; onConfigChange: (config: Config) => void })
```

- [ ] **Step 1: Port `Terminal`.** One mount effect creates xterm and cleans everything up. Refs, not state, hold what callbacks and awaits read: `term`, `fit`, `session`, `destroyed`, `writes`, `unacked`, `exited`, and the latest `active` and `onExit`. `exited` also has state, for the restart button. `target` is fixed per mount: callers pass a `key`
- [ ] **Step 2: Keep the order in `start()`.** After `await spawnPty`: if destroyed, kill the session and stop; set `session` only if the process has not already exited; then acknowledge what was drawn meanwhile; then resize if the size changed
- [ ] **Step 3: Port `EnvironmentSection`.** The terminal is `lazy` with its own `Suspense` and `ErrorBoundary`; each run gets a new `key`. Escape in the confirmation calls `preventDefault()`, which `SettingsModal` checks
- [ ] **Step 4: Verify.** `npx playwright test -c playwright.migration.config.ts e2e/settings-progress.spec.ts --repeat-each=3` → all pass; screenshots match
- [ ] **Step 5: Commit** `refactor: port the terminal and environment settings to React`

---

# Phase 4 — Exercise

### Task 11: Parts of the exercise screen

**Files:** Port `Splitter`, `CodeEditor`, `TestResults`, `AttemptHistory` in `src/components/`; create `src/components/useClientSize.ts`

**Interfaces — Produces:**
```ts
Splitter(props: { orientation: 'horizontal' | 'vertical'; resizes: 'before' | 'after'; size: number; min: number; max: number; label: string; controls: string; onResize: (size: number) => void; onCommit: () => void })
export interface CodeEditorHandle { replace(code: string): void; focus(): void }
CodeEditor(props: { ref?: Ref<CodeEditorHandle>; value: string; language: Language; onChange: (code: string) => void })
TestResults(props: { report: RunReport | null; running: boolean; error: string | null; numCases?: number | null; onGenerate?: () => void })
AttemptHistory(props: { attempts: Attempt[] | null; error: string | null; language: Language; onView: (a: Attempt) => void; onRestore: (a: Attempt) => void })
/** Attach `ref` to the element; the size is 0 × 0 until it is mounted. */
useClientSize(): { ref: RefCallback<HTMLElement>; width: number; height: number }
```

- [ ] **Step 1: Port `CodeEditor`.** The view is created in a mount effect. A second effect on `[value, language]` reconfigures the language and replaces the document with the `external` annotation. `Compartment` and `Annotation` are created once per editor. Keep `indentUnit` as it is (spec §1)
- [ ] **Step 2: Port `Splitter`**, with the drag start in a ref
- [ ] **Step 3: Port `TestResults` and `AttemptHistory`.** The selection resets when `attempts` changes
- [ ] **Step 4: Write `useClientSize`.** Measure at once when the element mounts, then observe; disconnect in the ref callback's cleanup. The callback must be stable between renders
- [ ] **Step 5: Verify.** `npm run check` clean. These parts have no screen yet: Task 12 tests them
- [ ] **Step 6: Commit** `refactor: port the exercise screen parts to React`

### Task 12: Exercise screen

**Files:** Port `src/screens/ExerciseScreen.svelte`; modify `src/App.tsx`; delete `playwright.migration.config.ts`

**Interfaces — Consumes:** Tasks 10 and 11. **Produces:** `ExerciseScreen(props: { id: string; minutes?: number | null; onBack: () => void; onSettings: () => void; refresh?: number })`

- [ ] **Step 1: Port loading and saving.** The autosave lives in a ref. A status callback from an older instance is ignored. The unmount cleanup cancels the run in progress and flushes the autosave
- [ ] **Step 2: Port run, submit and countdown.** `running` and `busy` have a ref beside their state, and the guard at the top of `run` reads the refs. The auto-submit effect uses an `autoSubmitted` ref
- [ ] **Step 3: Port the keyboard handling.** The `keydown` listener is on `window` in the **capture** phase and calls a `useEffectEvent`
- [ ] **Step 4: Port the layout.** Each panel's last size is in a ref that `onCommit` saves. The statement is `<h2>` plus a `<div>` with the memoized `renderStatement` HTML. The `h2` rule becomes a class so it does not reach headings in the Markdown
- [ ] **Step 5: Port tabs, attempts and terminal.** The live editor is hidden with `hidden`, not unmounted. The terminal mounts on first use, stays mounted, and has its own `Suspense` and `ErrorBoundary`. Viewing and closing an attempt use `flushSync` before moving the focus. The cases dialog button does nothing until Task 13
- [ ] **Step 6: Load it from `App`** with `lazy` and `key={view.id}`; delete `playwright.migration.config.ts`
- [ ] **Step 7: Verify.** `npm run test:e2e -- --repeat-each=3` → only `e2e/ai.spec.ts` fails. Exercise screenshots match
- [ ] **Step 8: Commit** `refactor: port the exercise screen to React`

---

# Phase 5 — AI generation

### Task 13: Cases dialog

**Files:** Port `GenerationStream` and `CasesDraftDialog` in `src/components/`; modify `src/screens/ExerciseScreen.tsx`

**Interfaces — Produces:**
```ts
GenerationStream(props: { stage: string; text: string; onCancel: () => void })
CasesDraftDialog(props: { id: string; refresh?: number; onClose: () => void; onDone: () => void; onSettings: () => void })
```

- [ ] **Step 1: Port `GenerationStream`**, scrolling to the end in an effect on `[text]`
- [ ] **Step 2: Port `CasesDraftDialog`.** The generation id is a ref: events and results of another generation are ignored. The count is kept as text and converted, so an empty field is invalid. An effect on `[phase]` focuses the dialog. Unmounting cancels the generation
- [ ] **Step 3: Load it from `ExerciseScreen`** with `lazy`, its own `Suspense`, and today's error message with `Cerrar`
- [ ] **Step 4: Verify.** `npx playwright test e2e/ai.spec.ts -g "generate cases"` → passes; screenshots match
- [ ] **Step 5: Commit** `refactor: port the AI cases dialog to React`

### Task 14: Generate exercise screen

**Files:** Port `src/screens/GenerateExerciseScreen.svelte`; modify `src/App.tsx`

**Interfaces — Produces:** `GenerateExerciseScreen(props: { onBack: () => void; onOpen: (id: string) => void; onSettings: () => void; refresh?: number })`

- [ ] **Step 1: Port it.** The editable fields are one `DraftEdit & { difficulty: Difficulty }` object in state. `initial` is `JSON.stringify` of the object built from the received draft, stored together with it. Cases are changed by copying the array and the case
- [ ] **Step 2: Load it from `App`** with `lazy`
- [ ] **Step 3: Verify.** `npm run test:e2e -- --repeat-each=3` → everything passes. `git ls-files 'src/*.svelte'` → empty. All screenshots match
- [ ] **Step 4: Commit** `refactor: port the AI exercise generator to React`

---

# Phase 6 — Clean-up and release checks

### Task 15: Documentation and leftovers

**Files:** Modify `README.md`, `.vscode/extensions.json`, `playwright.config.ts` (comment), `.github/workflows/ci.yml`, `.claude/skills/verify/SKILL.md`, `docs/superpowers/specs/2026-11-19-codearena-design.md`, `src-tauri/icons/app-icon.svg` (comment)

- [ ] **Step 1: Update each file.** README: "React 19", and `npm run check` is a TypeScript type check. VS Code: drop the Svelte extension; if the list is left empty, delete the file. CI: remove `svelte` from the config-file pattern. `verify` skill: `npm run check` succeeds with no output from `tsc`, probes go in `src/App.tsx`, "React frontend". Design document: stack line and the `src/` heading. Icon: `Logo.tsx`
- [ ] **Step 2: Check.** `git grep -il svelte` lists only this plan, its spec, and historical notes
- [ ] **Step 3: Commit** `docs: describe the React frontend`

### Task 16: Final verification and PR 2

**Files:** Modify `docs/performance.md`; delete `visual/`, `playwright.visual.config.ts` and their entries in `.gitignore` and `tsconfig.e2e.json`

- [ ] **Step 1: Full checks.** The `verify` skill, plus `npm run test:e2e -- --repeat-each=3` and the whole visual comparison
- [ ] **Step 2: Nothing else changed.** `git diff --stat <Svelte reference commit> -- src/lib src/styles src-tauri/src e2e` → empty
- [ ] **Step 3: Real app**, with `npm run tauri dev` and with the packaged `.app` (the only one under the CSP):
  - starts without a flash in dark and light
  - types, runs and submits in Java and in TypeScript
  - a terminal prints a 50 MB file while the window still responds
  - changing the theme repaints an open editor and terminal
  - `Ajustes › Entorno` detects the tools and runs the check script
  - after closing the exercise its shell is gone
- [ ] **Step 4: Measure** as in Task 5; fill in the table and add a row to `docs/performance.md`. **Stop and ask the user** if cold start exceeds 1 s or memory rises by more than 10 MB
- [ ] **Step 5: Remove the visual comparison**, once the user has seen any remaining difference
- [ ] **Step 6: Commit** `chore: remove the migration scaffolding and record performance`
- [ ] **Step 7: Open PR 2** with the template, after the user agrees to push. Include the measurements and the accepted differences (spec §7)
