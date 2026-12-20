# Timed mode and run history — Plan

Date: 2026-12-17
Status: done (2026-12-19)
Branch: `feat/timed-mode-history`
Design: https://claude.ai/artifact/Y6Z1osZkpDSbqVZfWqFAPi
(artboards: Listado de ejercicios, Diálogo · comenzar ejercicio,
Ejercicio · casos de prueba, Ejercicio · historial de ejecuciones)
Tracking: GitHub Project board "CodeArena"
(https://github.com/users/leopohf/projects/3). Parent issue #17; work items
1-6 are #11-#16.

## 1. Description

Two features from the updated UI design:

- **Timed mode.** Each exercise has a maximum time. When the student opens an
  exercise they choose "no time limit" or "with a time limit" (a few minute
  options up to the maximum). In timed mode the exercise header shows a
  countdown; when it reaches zero the last version of the code is submitted.
- **Run history.** Every Run and Submit is recorded with its code. A new
  "Historial" tab in the bottom panel lists the attempts; selecting one shows its
  per-case result, score, time used (if timed) and a note, and lets the student
  view that attempt's code read-only or restore it into the editor.

## 2. Context

Gap analysis of the design against `main` (45f9724):

| Design element                                   | State in the app          |
| ------------------------------------------------ | ------------------------- |
| Exercise list: search, topic and level filters   | Done (`ExerciseList`)     |
| Sortable columns with `aria-sort`                | Done                      |
| "Tiempo máx." column                             | **Missing**               |
| Start dialog (free / timed, minute options)      | **Missing**               |
| Countdown timer in the exercise header           | **Missing**               |
| Bottom panel: Casos de prueba / Terminal tabs    | Done                      |
| Bottom panel: Historial tab                      | **Missing**               |
| View an attempt's code read-only / restore it    | **Missing**               |
| Progress screen (summary, by level, by topic)    | Done (`ProgressScreen`)   |
| Logo and palette                                 | Done (#8)                 |
| "Asistente IA" chat panel                        | Out of scope (see §4)     |

Relevant code today:

- `src-tauri/src/exercises/model.rs` — `ExerciseFile` has `time_limit_ms`, which
  is the **execution** timeout per run, not the student's solving time. The new
  maximum is a different field.
- `src-tauri/src/progress/store.rs` — `Submission` records only Submits, without
  code, per-case results or timing. The history needs a richer record.
- `src/screens/ExerciseScreen.svelte` — bottom panel tabs are
  `'cases' | 'terminal'`; `run(mode)` drives Run and Submit.
- `src/lib/exercise-list.ts` — `Column` type and sorting.

## 3. Goals

1. A student can solve an exercise against the clock, and the app submits their
   last version when time runs out.
2. A student can see every attempt on an exercise, compare results, and recover
   the code of any attempt.
3. Match the design's look using the existing components and palette.
4. Keep the app's non-functional bar (binary size, RAM, startup) and its
   accessibility level (keyboard, `aria-*`, 44 px targets).

## 4. Non-goals

- The "Asistente IA" chat panel. It is in the design but the product spec
  (`docs/superpowers/specs/2026-11-19-codearena-design.md` §2) lists it as a
  non-goal. It needs its own decision and plan.
- Pausing the timer, or resuming a timed attempt after closing the app.
- Leaderboards or comparing times between students.
- Changing the existing Progress screen beyond what the history needs.

## 5. Decisions

- **D1. Where the maximum time comes from.** New optional YAML field
  `max_minutes`. When absent, a default by difficulty: Easy 15, Medium 30,
  Hard 45. Existing exercise folders keep working without edits.
- **D2. Minute options in the dialog.** As in the design: up to three steps
  from `5, 10, 15, 20, 30, 45, 60` below the maximum, plus the maximum itself.
- **D3. Time out.** At 00:00 the app runs a Submit with the editor's current
  code, then locks Run/Submit for that timed attempt. Urgent style at ≤ 5 min.
- **D4. History storage.** Attempts are stored per exercise in their own file,
  `attempts.json`, next to `progress.json`, capped at the 50 most recent per
  exercise to bound disk use. Existing `Submission` records stay as they are
  (export format unchanged).

## 6. Work items

Order: 1 → 2 → 3 for timed mode; 4 → 5 → 6 for history. Item 3 feeds the time
used into item 4's records, so 4 lands after 3 or stores the field as optional.

### 1. Exercise maximum time + "Tiempo máx." column (#11)
- [x] `max_minutes` (optional) in `ExerciseFile`, validated (1–180), default by
      difficulty (D1); exposed in the exercise summary (the list is where the dialog opens).
- [x] "Tiempo máx." column in the list, sortable, monospace `N min`.
- [x] Sample exercises and AI-generated exercises still load and save.
- Acceptance: the list shows the column; sorting by it works asc/desc; an
  exercise without the field shows its difficulty default.

### 2. Start dialog (free vs timed) (#12)
- [x] Opening an exercise from the list shows the dialog: title, level, topic,
      two radio cards, minute options (D2), Cancel / "Comenzar · N min".
- [x] Accessible modal: `role="dialog"`, focus trap, Esc closes, focus returns.
- [x] Choice passed to the exercise screen.
- Acceptance: free mode opens the exercise as today; timed mode opens it with
  the selected limit; Cancel keeps the student on the list.

### 3. Countdown timer in the exercise header (#13)
- [x] `mm:ss de mm:ss` with a progress bar, `role="timer"` with an
      `aria-label`; urgent style at ≤ 5 min.
- [x] Auto-submit at 00:00 and lock Run/Submit (D3).
- [x] Hidden in free mode.
- Acceptance: unit test for the countdown logic; UI test that time out
  triggers a Submit.

### 4. Run history backend (#14)
- [x] Record per attempt: number, date, action (Run/Submit), language,
      per-case pass/fail, score, execution time, error message, code snapshot,
      time used and limit when timed.
- [x] Tauri command to list an exercise's attempts; cap at 50 (D4).
- [x] Corrupt or missing history file does not lose progress (same recovery as
      `progress`).
- Acceptance: Rust tests for record, list, cap and recovery.

### 5. "Historial" tab in the bottom panel (#15)
- [x] Third tab with a count badge; keyboard navigation as the other tabs.
- [x] Attempt list (#, date, action, cases, points, time, result pill) and a
      detail pane: score, state, time used, per-case chips, note.
- [x] Empty state when there are no attempts.
- Acceptance: UI test selecting an attempt updates the detail.

### 6. View and restore an attempt's code (#16)
- [x] "Ver código de esta ejecución" shows the code read-only in the editor
      area with a banner (attempt, action, date, cases, state, "Solo lectura").
- [x] "Volver a mi código" returns to the live editor untouched.
- [x] "Restaurar en el editor" replaces the editor content (undoable, saved by
      autosave).
- [ ] Optional: highlight the error line when the attempt failed with one.
      Skipped: attempts carry no line number, and parsing compiler output would be guesswork.
- Acceptance: UI test for view → back and view → restore.

## 7. Risks

- **Disk growth** from code snapshots: bounded by the 50-attempt cap (D4).
- **Timer drift** when the window sleeps: compute remaining time from a start
  timestamp, not by counting ticks.
- **Auto-submit while a run is in progress**: cancel or wait for the current
  run before submitting; covered by item 3's tests.
- **Confusion between `time_limit_ms` and `max_minutes`**: document both in the
  exercise format docs.

## 8. Done when

All six items are merged, `/verify` passes, and the four design artboards
listed at the top are matched in the running app.

## 9. Outcome

Merged: #18 (item 1), #19 (item 2), #21 (item 3), #22 (item 4), #23 (item 5),
#26 (item 6), plus #25 for the list column widths bug found on the way (#24).
Verified on `main` with `/verify` and in the native app. Follow-up polish: #27.
