# React migration — design

> **Superseded on 2027-01-01** by [`2027-01-01-gpui-migration-design.md`](2027-01-01-gpui-migration-design.md): React used more memory. Section 5 is still the feature inventory.

Date: 2026-12-29 · Status: awaiting review ·
Plan: [`../plans/2026-12-29-react-migration.md`](../plans/2026-12-29-react-migration.md)

## 1. Intent

Replace Svelte 5 with React 19 in the frontend of CodeArena. The user asked
for the change of framework and that **every existing feature is kept**. The
reason for choosing React was not stated.

### Goals

- Every screen, text, shortcut, focus rule and saved preference works as today.
- The app looks the same in both themes.
- `main` always holds a complete, working app.
- The work can stop and resume in any session.

### Non-goals

- Redesign or new features.
- Changes to `src/lib/`, `src/styles/`, the Rust backend or its commands.
- ESLint, React Compiler, a router, a state library, a UI kit, component unit tests.
- Fixing existing bugs. One is known: after switching language the editor keeps
  the indentation of the first one (`indentUnit` in `CodeEditor.svelte` is not
  in a compartment). It is kept, and deserves its own ticket.

### Anti-goals

- Weakening an existing test to make it pass.
- Losing a student's code, or leaving a shell, run or AI generation alive after
  its screen closes.

## 2. Current state

- 20 Svelte files: `src/App.svelte`, 15 in `src/components/`, 4 in
  `src/screens/`; plus the entry point `src/main.ts`.
- `src/lib/` is plain TypeScript with Vitest tests and no Svelte import.
- Playwright tests (`e2e/`) drive the UI in WebKit and Chromium with a fake
  backend. They check behaviour, not Svelte, so they judge the migration.
- They do not cover AI generation, most settings, the splitters, or the
  terminal's life cycle.

## 3. Approaches

| Approach | Trade-off |
|---|---|
| **Screen by screen on one branch (chosen)** | Reviewable commits and tests going green per screen. The branch is incomplete until the end, so it merges as one PR |
| Svelte and React side by side on `main` | Small PRs, but ships both runtimes and needs bridge code that is thrown away |
| Rewrite everything, then test | Least ceremony; faults surface together at the end, when they are hardest to locate |

Tests for the uncovered features come first, written and passing **against
Svelte**. Without them "every feature is kept" could not be checked.

## 4. Decisions

| Topic | Decision |
|---|---|
| Runtime packages | `react`, `react-dom` 19.3 or later in 19.x |
| Dev packages | `@vitejs/plugin-react` 6.x (supports Vite 8), `@types/react`, `@types/react-dom` |
| Removed | `svelte`, `@sveltejs/vite-plugin-svelte`, `svelte-check`, `@tsconfig/svelte` |
| Styles | One `X.module.css` beside each component, with today's rules |
| State | `useState`, `useRef`; props keep their meaning, `onfoo` becomes `onFoo` |
| Components | Default exports, same file names with `.tsx` |
| `StrictMode` | Off: it runs effects twice in development, which would open two shells and break the tests that count calls |
| Lazy loading | The same chunks as today: settings, exercise, generation, cases dialog, terminal |
| Package manager | npm, as on `main` |
| Delivery | PR 1: tests, still on Svelte. PR 2: the whole migration |

Open PR #10 (pnpm) changes `package.json`, the lockfile and CI. Whichever
merges second has to rebase.

`src-tauri/tauri.conf.json` does not change. React's dev plugin adds an inline
script that the CSP would block, but on desktop Tauri loads the Vite URL
directly (`PROXY_DEV_SERVER` is mobile only in tauri 2.12), so the CSP applies
only to the built app, which has no such script.

## 5. What must be kept

### 5.1 By file

| File | Behaviour |
|---|---|
| `src/main.ts` | Loads the config and applies the theme **before** mounting: no flash. Still mounts when the config fails |
| `App` | Views list, progress, exercise, generate. Settings shortcut outside the exercise. Environment check after first paint and after closing settings; dismissible warning. List reloads when the folder changes. Follows the OS theme. Message and way back when a screen fails to load |
| `Sidebar` | Current section marked with `aria-current`; settings button with its shortcut in the tooltip |
| `Logo` | Unique gradient id per instance; `img` role only with a label |
| `DifficultyBadge` | Label and colour per difficulty |
| `ExerciseList` | Text, topic and difficulty filters; sorting with `aria-sort`; status, best score, maximum time; exercises with errors do not open and show details; loading, empty and error states |
| `StartDialog` | Free or timed; minute choices; focus trap; Escape, backdrop and Cancel return the focus to the title |
| `ProgressScreen` | Name, statistics, bars; history in pages of 50; export menu with arrows, Escape, Tab out and outside click; recovered-history notice |
| `SettingsModal` | Four sections; focus trap that skips the terminal; cannot close while a script runs; folder; name saved on blur and Enter |
| `AppearanceSection` | Theme, font and size applied at once and reverted if saving fails; shell picker |
| `AiSection` | Provider, model, URL, temperature, key (cleared from the field once sent), connection test that saves first |
| `EnvironmentSection` | Tool status, custom paths, install confirmation with the exact command, script terminal, re-check when it ends |
| `Terminal` | Shell per exercise or script; ordered and chunked writes; acknowledgements; resize; theme and font changes; restart; kill on unmount, also if the shell was still starting; WebGL and Unicode 11 optional |
| `ExerciseScreen` | Autosave per language; leaving and switching language wait for the save and are refused if it fails; run and submit; shortcuts captured before CodeMirror; countdown and single auto-submit; tabs with arrow keys; resizable panels; read-only view and restore of past attempts; cancels the run and flushes the code on unmount |
| `CodeEditor` | Loading a document is not reported as an edit; restore is one undoable step; syntax colours, completion, focus |
| `Splitter` | Pointer drag, arrows, Home, End; ARIA values; size remembered |
| `TestResults` | Live announcement; compile error; hidden cases; revealed notice; program output; empty state |
| `AttemptHistory` | Newest selected by default and again after each run; detail, chips, note, view and restore |
| `GenerationStream` | Stage and streamed text, following the end |
| `CasesDraftDialog` | Count 1–20; generate, cancel, retry; choose cases; add; Escape works in every phase |
| `GenerateExerciseScreen` | Form, stream, retry, editable draft with preview, remove cases, discard asks only when edited, create and open |

### 5.2 By backend command

Every command in `src/lib/api.ts` keeps its caller.

| Caller | Commands |
|---|---|
| `main`, several screens | `config_get` |
| `App` | `environment_status` |
| `ExerciseList` | `exercises_list`, `progress_get` |
| `ProgressScreen` | `progress_get`, `exercises_list`, `progress_export` |
| `ExerciseScreen` | `exercise_get`, `solution_read`, `solution_write`, `solution_run`, `solution_cancel`, `attempts_list`, `config_set_language` |
| `SettingsModal` | `config_pick_exercises_folder`, `config_set_name` |
| `AppearanceSection` | `config_set_appearance`, `config_pick_shell`, `config_clear_shell` |
| `AiSection` | `ai_key_status`, `ai_key_set`, `ai_key_delete`, `config_set_ai`, `ai_test_connection` |
| `EnvironmentSection` | `environment_status`, `environment_install_command`, `config_pick_java_home`, `config_pick_node`, `config_clear_tool_path` |
| `Terminal` | `pty_spawn`, `pty_spawn_script`, `pty_write`, `pty_resize`, `pty_ack`, `pty_kill` |
| `CasesDraftDialog` | `ai_generate_cases`, `ai_cancel`, `ai_key_status`, `exercise_add_cases` |
| `GenerateExerciseScreen` | `ai_generate_exercise`, `ai_cancel`, `ai_key_status`, `exercise_create` |

## 6. Translation rules

| Svelte | React |
|---|---|
| `{#await import()}` with `{:catch}` | `lazy` + `Suspense fallback={null}` inside one shared `ErrorBoundary` |
| `{#key x}` | `key={x}` |
| `await tick()` then focus | in a handler, `flushSync(() => setX(…))` then focus; in an effect, focus directly |
| `bind:clientWidth/clientHeight` | `useClientSize()` (`ResizeObserver` plus an initial measure) |
| `bind:this` on a component | `ref` prop + `useImperativeHandle` |
| `<svelte:window on…>` | `useEffect` listener calling a `useEffectEvent` |
| `onDestroy` | effect cleanup reading refs |
| `{@html x}` | `dangerouslySetInnerHTML`, only with the output of `renderStatement`, memoized |
| `onchange` / `oninput` on text fields | `onChange` |
| `onfocusout` | `onBlur` (it bubbles in React) |

### Where a literal translation breaks something

1. **Stale state after `await`.** Svelte reads the current value; a React
   closure keeps the one of its render. These live in refs: the autosave, the
   run in progress and its id, the generation id, and in `Terminal` `active`,
   `session`, `exited` and `onExit`.
2. **`Splitter` calls `onResize` and then `onCommit` in the same event.** The
   last size must be in a ref, or the previous one is saved.
3. **`GenerateExerciseScreen` takes its `initial` snapshot right after setting
   state.** It must be computed from the received draft, or every draft looks
   edited.
4. **Mutations** (`cases.splice`, `bind:checked={c.visible}`, `picked[i]`,
   `SvelteSet`) become copies. Streaming uses the updater form of `setState`.
5. **CSS scope.** Svelte also scopes bare tags; CSS Modules do not, so
   `button { … }` would restyle the whole app. Every bare tag selector becomes
   a class. This includes `.statement h2`: today it reaches the title but not
   an `h2` inside the rendered Markdown. Only `:global(…)` rules stay
   descendant selectors.
6. **CSS priority.** In Svelte `.primary` beats `button`. Once both are classes
   the later rule wins, so base rules go before their variants.
7. **The terminal needs its own `Suspense`.** Sharing the screen's would hide
   the editor while it loads.
8. **The editor and the terminal are hidden, never unmounted,** when viewing an
   attempt or changing tab: undo history, cursor and shell survive.
9. **`{@html}` needs its own element** beside the `<h2>`.
10. **`<option value={null}>`** does not exist: use `''` and map it to `null`.
    `topics()` never returns an empty topic.
11. **Whitespace.** JSX drops line breaks between elements; where Svelte showed
    a space, write `{' '}`.
12. **Auto-submit at 00:00** happens once, after any run in progress.

## 7. Accepted differences

- `lazy` remembers a failed import. Svelte tried again when the screen was
  reopened; now the app must be restarted. The files are bundled in the app,
  so this is not expected to happen.
- A crash while rendering a lazy screen now shows its "could not load" message.

## 8. Cost

React's runtime joins the startup chunk (54.9 kB, 21.1 kB gzip, as measured in
phase 3) and will use some memory. One open terminal already measured
108–112 MB against a 100 MB target (`docs/performance.md`). Both builds are
measured on the same machine. **Stop and ask the user before merging** if cold
start exceeds 1 s or memory rises beyond the ±10 MB seen between builds.

## 9. Acceptance

- `npm run check`, `npm test`, `npm run build` and `npm run test:e2e` pass, and
  the e2e also pass with `--repeat-each=3`.
- PR 2 changes nothing in `src/lib/`, `src/styles/`, `src-tauri/src/` or the
  tests and fixtures in `e2e/`.
- Screenshots match the Svelte ones; each difference is fixed or approved by
  the user.
- The packaged app starts without a flash, runs Java and TypeScript solutions,
  and its terminal handles large output.
- No Svelte dependency or file remains; other mentions are historical.
