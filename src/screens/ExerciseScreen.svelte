<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import AttemptHistory from '../components/AttemptHistory.svelte'
  import CodeEditor from '../components/CodeEditor.svelte'
  import DifficultyBadge from '../components/DifficultyBadge.svelte'
  import Logo from '../components/Logo.svelte'
  import Splitter from '../components/Splitter.svelte'
  import TestResults from '../components/TestResults.svelte'
  import {
    getConfig,
    getExercise,
    listAttempts,
    readSolution,
    cancelRun,
    nextRunId,
    runSolution,
    setLanguage,
    writeSolution,
  } from '../lib/api'
  import { attemptAction, attemptState, formatAttemptDate } from '../lib/history'
  import { createAutosave, settle, type Autosave, type SaveStatus } from '../lib/autosave'
  import { renderStatement } from '../lib/markdown'
  import { PANEL, STATEMENT, clampSize, loadSize, saveSize, type Split } from '../lib/panel-size'
  import { actionFor, shortcutContext, shortcutLabel } from '../lib/shortcuts'
  import { URGENT_SECONDS, formatClock, remainingSeconds } from '../lib/timed'
  import {
    LANGUAGE_LABEL,
    SOLUTION_FILE,
    type AppErrorPayload,
    type Attempt,
    type ExerciseDetail,
    type Language,
    type RunMode,
    type RunReport,
  } from '../lib/types'

  let {
    id,
    onback,
    onsettings,
    refresh = 0,
    minutes = null,
  }: {
    id: string
    /** Time limit chosen in the start dialog; `null` for no limit. */
    minutes?: number | null
    onback: () => void
    /** Open Settings › IA. */
    onsettings: () => void
    /** Changes when Settings closes. */
    refresh?: number
  } = $props()

  // Loaded on demand: only needed when the student asks for AI cases.
  const loadCasesDialog = () => import('../components/CasesDraftDialog.svelte')
  let casesDialog = $state(false)
  let numCases = $state<number | null>(null)

  function loadNumCases() {
    getExercise(id)
      .then((detail) => (numCases = detail.numCases))
      .catch(() => {})
  }

  function casesAdded() {
    casesDialog = false
    // The last results do not include the new cases.
    report = null
    runError = null
    loadNumCases()
  }

  type Tab = 'cases' | 'history' | 'terminal'
  const TABS: Tab[] = ['cases', 'history', 'terminal']

  function loadAttempts() {
    listAttempts(id)
      .then((list) => {
        attempts = list
        attemptsError = null
      })
      .catch((e) => (attemptsError = message(e)))
  }

  let exercise = $state<ExerciseDetail | null>(null)
  let language = $state<Language>('java')
  let code = $state('')
  let loadError = $state<string | null>(null)
  let status = $state<SaveStatus>('saved')
  let saveError = $state<string | null>(null)
  // Problems that must not hide the editor (switching language, leaving).
  let notice = $state<string | null>(null)
  let busy = $state(false)
  let languageSelect = $state<HTMLSelectElement>()
  // The last run.
  let running = $state(false)
  let report = $state<RunReport | null>(null)
  let runError = $state<string | null>(null)
  // Bottom panel tab. The terminal (xterm) is loaded the first time its tab
  // is opened and then stays mounted, so the shell survives tab switches.
  let tab = $state<Tab>('cases')
  let attempts = $state<Attempt[] | null>(null)
  let attemptsError = $state<string | null>(null)
  // A past attempt shown read-only over the editor, which stays mounted underneath.
  let viewing = $state<Attempt | null>(null)
  let editor = $state<ReturnType<typeof CodeEditor>>()
  let backButton = $state<HTMLButtonElement>()
  let terminalLoad = $state<Promise<typeof import('../components/Terminal.svelte')> | null>(null)
  // The panel is always shown. Dragging its top edge sets its height, and
  // dragging the statement's right edge sets the statement's width.
  let panelHeight = $state(loadSize(PANEL, localStorage))
  let statementWidth = $state(loadSize(STATEMENT, localStorage))
  // Space shared with the editor, measured from the layout.
  let bodyHeight = $state(0)
  let workspaceWidth = $state(0)
  const fitted = (split: Split, size: number, available: number) =>
    available > 0 ? clampSize(split, size, available) : size
  const shownHeight = $derived(fitted(PANEL, panelHeight, bodyHeight))
  const shownWidth = $derived(fitted(STATEMENT, statementWidth, workspaceWidth))

  // Timed mode: the clock starts when the exercise is shown.
  let startedAt = $state<number | null>(null)
  let now = $state(Date.now())
  let autoSubmitted = $state(false)
  const remaining = $derived(
    minutes && startedAt !== null ? remainingSeconds(startedAt, minutes, now) : (minutes ?? 0) * 60,
  )
  const timeUp = $derived(!!minutes && startedAt !== null && remaining === 0)

  $effect(() => {
    if (!minutes || startedAt === null || timeUp) return
    const tick = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(tick)
  })

  // At 00:00 the current code is submitted once, after any run in progress.
  $effect(() => {
    if (timeUp && !autoSubmitted && !running && !busy) {
      autoSubmitted = true
      void run('submit', true)
    }
  })

  const statementHtml = $derived(exercise ? renderStatement(exercise.statement) : '')

  // One autosave per language: pending code always goes to the file it was typed for.
  let autosave: Autosave | null = null

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  function startAutosave(lang: Language) {
    const instance: Autosave = createAutosave(
      (text) => writeSolution(id, lang, text),
      (next, error) => {
        // A previous language's instance may still finish a save; only the
        // current one drives the indicator.
        if (instance !== autosave) return
        status = next
        saveError = error
      },
    )
    autosave = instance
    status = 'saved'
    saveError = null
  }

  /** Pending code reached its file; otherwise the error stays visible. */
  async function savedBeforeLeaving(): Promise<boolean> {
    if (await settle(autosave)) return true
    notice = 'Tus cambios todavía no se han guardado. Revisa el error e inténtalo de nuevo.'
    return false
  }

  // The parent recreates this screen for each exercise ({#key}), so `id` is fixed.
  onMount(() => {
    Promise.all([getExercise(id), getConfig()])
      .then(async ([detail, config]) => {
        // The editor appears only once its solution is loaded, so nothing
        // typed can be overwritten by the load.
        code = await readSolution(id, config.language)
        language = config.language
        startAutosave(config.language)
        numCases = detail.numCases
        exercise = detail
        loadAttempts()
        startedAt = now = Date.now()
      })
      .catch((e) => {
        loadError = message(e)
      })
  })

  async function viewAttempt(a: Attempt) {
    viewing = a
    await tick()
    backButton?.focus()
  }

  async function closeView() {
    viewing = null
    await tick()
    editor?.focus()
  }

  function restoreAttempt(a: Attempt) {
    editor?.replace(a.code)
    void closeView()
  }

  async function changeLanguage(event: Event) {
    const next = (event.currentTarget as HTMLSelectElement).value as Language
    if (next === language || busy || running) {
      if (languageSelect) languageSelect.value = language
      return
    }
    busy = true
    notice = null
    try {
      if (!(await savedBeforeLeaving())) return
      code = await readSolution(id, next)
      language = next
      startAutosave(next)
      // The last results belong to the other language's solution.
      report = null
      runError = null
    } catch (e) {
      notice = `No se pudo abrir la solución en ${LANGUAGE_LABEL[next]}: ${message(e)}`
      return
    } finally {
      busy = false
      // The select shows the language actually open, also after a failure.
      if (languageSelect) languageSelect.value = language
    }
    // Remembering the preference is not essential: a failure only loses the default.
    setLanguage(next).catch(() => {})
  }

  async function back(event: MouseEvent) {
    event.preventDefault()
    notice = null
    if (await savedBeforeLeaving()) onback()
  }

  // The run in progress, cancelled if the student leaves the exercise.
  let currentRun: number | null = null

  async function run(mode: RunMode, auto = false) {
    if (running || busy || !exercise || (timeUp && !auto)) return
    notice = null
    running = true
    try {
      // The run uses the file on disk; if saving fails, the save error stays
      // visible in the editor bar and nothing is run.
      if (!(await settle(autosave))) return
      tab = 'cases'
      runError = null
      currentRun = nextRunId()
      const limitSec = (minutes ?? 0) * 60
      const timed = minutes && startedAt !== null
        ? { usedSec: Math.max(0, limitSec - remainingSeconds(startedAt, minutes, Date.now())), limitSec }
        : null
      report = await runSolution(currentRun, id, language, mode, timed)
    } catch (e) {
      report = null
      runError = message(e)
    } finally {
      running = false
      loadAttempts()
    }
  }

  // Left/Right move between the tabs (wrapping), as in any tab list.
  function onTabKeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
    event.preventDefault()
    const step = event.key === 'ArrowRight' ? 1 : -1
    select(TABS[(TABS.indexOf(tab) + step + TABS.length) % TABS.length])
    void tick().then(() => document.getElementById(`tab-${tab}`)?.focus())
  }

  function select(next: Tab) {
    tab = next
    if (next === 'terminal') terminalLoad ??= import('../components/Terminal.svelte')
  }

  // Captured before the editor sees it: CodeMirror binds Mod-Enter itself.
  function onKeydown(event: KeyboardEvent) {
    const action = actionFor(event, shortcutContext(event))
    if (action === null || action === 'settings') return
    event.preventDefault()
    event.stopPropagation()
    void run(action)
  }

  onMount(() => {
    window.addEventListener('keydown', onKeydown, true)
    return () => window.removeEventListener('keydown', onKeydown, true)
  })

  onDestroy(() => {
    if (running && currentRun !== null) void cancelRun(currentRun).catch(() => {})
    void autosave?.flush()
  })
</script>

<div class="screen">
  <header>
    <Logo size={32} label="CodeArena" />
    <a href="#exercises" class="back" onclick={back}>
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <polyline points="15 18 9 12 15 6" />
      </svg>
      Ejercicios
    </a>
    {#if exercise}
      <div class="heading">
        <h1>{exercise.title}</h1>
        <DifficultyBadge difficulty={exercise.difficulty} />
        <span class="topic">{exercise.topic}</span>
      </div>
      {#if minutes}
        <div
          class="timer"
          class:urgent={remaining <= URGENT_SECONDS}
          role="timer"
          aria-label={timeUp ? 'Tiempo agotado' : `Tiempo restante: ${formatClock(remaining)}`}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <circle cx="12" cy="13" r="8" /><polyline points="12 9 12 13 14.5 14.5" /><line x1="9" y1="2" x2="15" y2="2" />
          </svg>
          <div class="clock">
            <div class="digits">
              <span class="left">{formatClock(remaining)}</span>
              <span class="of">de {formatClock(minutes * 60)}</span>
            </div>
            <div class="track" aria-hidden="true">
              <div class="fill" style:width="{(remaining / (minutes * 60)) * 100}%"></div>
            </div>
          </div>
        </div>
      {/if}
      <label class="language">
        Lenguaje
        <select
          bind:this={languageSelect}
          value={language}
          onchange={changeLanguage}
          disabled={busy || running}
        >
          {#each Object.entries(LANGUAGE_LABEL) as [value, label] (value)}
            <option {value}>{label}</option>
          {/each}
        </select>
      </label>
      <div class="actions">
        <button
          type="button"
          class="button secondary"
          disabled={running || busy || timeUp}
          onclick={() => run('run')}
          title="Ejecutar los casos visibles ({shortcutLabel('run')})"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polygon points="6 4 20 12 6 20 6 4" />
          </svg>
          Ejecutar
        </button>
        <button
          type="button"
          class="button primary"
          disabled={running || busy || timeUp}
          onclick={() => run('submit')}
          title="Enviar con todos los casos ({shortcutLabel('submit')})"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <line x1="12" y1="19" x2="12" y2="5" />
            <polyline points="5 12 12 5 19 12" />
          </svg>
          Enviar
        </button>
      </div>
    {/if}
  </header>

  {#if loadError}
    <p class="notice error" role="alert">No se pudo abrir el ejercicio: {loadError}</p>
  {:else if !exercise}
    <p class="notice">Cargando ejercicio…</p>
  {:else}
    {#if notice}
      <p class="banner" role="alert">{notice}</p>
    {/if}
    {#if timeUp}
      <p class="banner" role="status">Se acabó el tiempo: se envió tu última versión.</p>
    {/if}
    <div class="body" bind:clientHeight={bodyHeight}>
      <div class="workspace" bind:clientWidth={workspaceWidth}>
        <section class="statement" id="statement" style:width="{shownWidth}px" aria-label="Enunciado">
          <h2>{exercise.title}</h2>
          <!-- Sanitized by renderStatement (DOMPurify, links made inert). -->
          {@html statementHtml}
        </section>
        <Splitter
          orientation="vertical"
          resizes="before"
          size={shownWidth}
          min={STATEMENT.min}
          max={workspaceWidth - STATEMENT.editorMin}
          label="Ancho del enunciado"
          controls="statement"
          onresize={(size) => (statementWidth = clampSize(STATEMENT, size, workspaceWidth))}
          oncommit={() => saveSize(STATEMENT, localStorage, statementWidth)}
        />
        <section class="editor" aria-label="Editor de código">
          {#if viewing}
            {@const a = viewing}
            <div class="view-banner">
              <span class="view-info">
                <span class="file">{SOLUTION_FILE[a.language]}</span>
                <span>· Ejecución #{a.number} · {attemptAction(a)} · {formatAttemptDate(a.date)}</span>
                <span class="strong">{a.passed}/{a.total} casos · {attemptState(a)}</span>
                <span class="soft">Solo lectura</span>
              </span>
              <span class="view-actions">
                <button
                  type="button"
                  disabled={a.language !== language}
                  title={a.language !== language
                    ? `Esta ejecución es de ${LANGUAGE_LABEL[a.language]}: cambia el lenguaje del editor para restaurarla.`
                    : undefined}
                  onclick={() => restoreAttempt(a)}
                >
                  Restaurar en el editor
                </button>
                <button type="button" class="back" bind:this={backButton} onclick={closeView}>Volver a mi código</button>
              </span>
            </div>
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div class="view-code mono" role="region" aria-label="Código de la ejecución #{a.number}" tabindex="0">
              {#each a.code.replace(/\n$/, '').split('\n') as line, i}
                <div class="view-line"><span class="num" aria-hidden="true">{i + 1}</span><span class="text">{line}</span></div>
              {/each}
            </div>
          {/if}
          <!-- Hidden, not unmounted: keeps the live code, cursor and undo history. -->
          <div class="live" hidden={!!viewing}>
          <div class="bar">
            <span class="file">{SOLUTION_FILE[language]}</span>
            {#if status === 'error'}
              <span class="save-state error" role="alert">No se pudo guardar: {saveError}</span>
            {:else if status === 'saved'}
              <span class="save-state">Guardado</span>
            {:else}
              <span class="save-state">
                <span class="dot" aria-hidden="true"></span>
                Cambios sin guardar
              </span>
            {/if}
          </div>
          <CodeEditor bind:this={editor} value={code} {language} onchange={(text) => autosave?.schedule(text)} />
          </div>
        </section>
      </div>
      <Splitter
        orientation="horizontal"
        resizes="after"
        size={shownHeight}
        min={PANEL.min}
        max={bodyHeight - PANEL.editorMin}
        label="Altura del panel de resultados y terminal"
        controls="panel"
        onresize={(size) => (panelHeight = clampSize(PANEL, size, bodyHeight))}
        oncommit={() => saveSize(PANEL, localStorage, panelHeight)}
      />
      <section class="panel" id="panel" style:height="{shownHeight}px" aria-label="Panel de resultados">
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div class="toolbar" role="tablist" aria-label="Paneles" onkeydown={onTabKeydown}>
          <button
            type="button"
            class="tab"
            class:active={tab === 'cases'}
            role="tab"
            id="tab-cases"
            aria-selected={tab === 'cases'}
            aria-controls="pane-cases"
            tabindex={tab === 'cases' ? 0 : -1}
            onclick={() => select('cases')}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="m3 7 2 2 4-4" />
              <path d="m3 17 2 2 4-4" />
              <line x1="13" y1="6" x2="21" y2="6" />
              <line x1="13" y1="12" x2="21" y2="12" />
              <line x1="13" y1="18" x2="21" y2="18" />
            </svg>
            Casos de prueba
          </button>
          <button
            type="button"
            class="tab"
            class:active={tab === 'history'}
            role="tab"
            id="tab-history"
            aria-selected={tab === 'history'}
            aria-controls="pane-history"
            tabindex={tab === 'history' ? 0 : -1}
            onclick={() => select('history')}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M3 12a9 9 0 1 0 3-6.7" />
              <polyline points="3 4 3 9 8 9" />
              <polyline points="12 7 12 12 15 14" />
            </svg>
            Historial
            {#if attempts?.length}
              <span class="count" aria-label="{attempts.length} ejecuciones">{attempts.length}</span>
            {/if}
          </button>
          <button
            type="button"
            class="tab"
            class:active={tab === 'terminal'}
            role="tab"
            id="tab-terminal"
            aria-selected={tab === 'terminal'}
            aria-controls="pane-terminal"
            tabindex={tab === 'terminal' ? 0 : -1}
            onclick={() => select('terminal')}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <polyline points="4 17 10 11 4 5" />
              <line x1="12" y1="19" x2="20" y2="19" />
            </svg>
            Terminal
          </button>
        </div>
        <div
          class="pane"
          class:shown={tab === 'cases'}
          role="tabpanel"
          id="pane-cases"
          aria-labelledby="tab-cases"
        >
          <TestResults
            {report}
            {running}
            error={runError}
            {numCases}
            ongenerate={() => (casesDialog = true)}
          />
        </div>
        <div
          class="pane"
          class:shown={tab === 'history'}
          role="tabpanel"
          id="pane-history"
          aria-labelledby="tab-history"
        >
          <AttemptHistory {attempts} error={attemptsError} {language} onview={viewAttempt} onrestore={restoreAttempt} />
        </div>
        {#if terminalLoad}
          <div
            class="pane"
            class:shown={tab === 'terminal'}
            role="tabpanel"
            id="pane-terminal"
            aria-labelledby="tab-terminal"
          >
            {#await terminalLoad then { default: Terminal }}
              <Terminal target={{ kind: 'exercise', id }} active={tab === 'terminal'} />
            {:catch}
              <p class="pane-error" role="alert">No se pudo cargar la terminal.</p>
            {/await}
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>

{#if casesDialog}
  {#await loadCasesDialog() then { default: CasesDraftDialog }}
    <CasesDraftDialog
      {id}
      {refresh}
      onclose={() => (casesDialog = false)}
      ondone={casesAdded}
      {onsettings}
    />
  {:catch}
    <p class="pane-error" role="alert">
      No se pudo cargar el diálogo de casos.
      <button type="button" onclick={() => (casesDialog = false)}>Cerrar</button>
    </p>
  {/await}
{/if}

<style>
  .screen {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  header {
    min-height: 60px;
    padding: 8px 20px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-sidebar);
  }
  .back {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 44px;
    padding: 0 10px;
    border-radius: var(--radius);
    color: var(--text-muted);
    text-decoration: none;
    font-weight: 500;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1 1 260px;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: 17px;
    font-weight: 700;
  }
  .topic {
    color: var(--text-muted);
    font-size: 13px;
  }
  .language {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-muted);
    font-size: 13px;
  }
  .language select {
    min-height: 40px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 14px;
  }
  .timer {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 0 14px;
    border: 1px solid color-mix(in srgb, var(--primary) 45%, transparent);
    border-radius: 10px;
    background: color-mix(in srgb, var(--primary) 10%, transparent);
    color: var(--warn-text);
  }
  .timer.urgent {
    border-color: var(--err);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .clock {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .digits {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .left {
    font-family: var(--font-mono);
    font-size: 18px;
    font-weight: 600;
  }
  .of {
    font-size: 12px;
    opacity: 0.8;
  }
  .track {
    width: 120px;
    height: 4px;
    border-radius: 999px;
    background: color-mix(in srgb, currentColor 20%, transparent);
  }
  .fill {
    height: 100%;
    border-radius: 999px;
    background: var(--primary);
  }
  .urgent .fill {
    background: var(--err);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 16px;
    border: 1px solid transparent;
    border-radius: var(--radius);
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .secondary {
    border-color: var(--border-strong);
    background: var(--surface-raised);
    color: var(--text);
  }
  .primary {
    border-color: var(--primary);
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 700;
  }
  .notice {
    margin: 24px;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text-muted);
  }
  .notice.error {
    background: var(--err-bg);
    color: var(--err-text);
    border-color: transparent;
  }
  .banner {
    margin: 0;
    padding: 10px 20px;
    background: var(--err-bg);
    color: var(--err-text);
    border-bottom: 1px solid var(--border);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .workspace {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .statement {
    flex: none;
    min-height: 0;
    height: 100%;
    overflow-y: auto;
    padding: 28px 32px;
    background: var(--bg-sidebar);
    color: var(--text-soft);
    line-height: 1.6;
  }
  .statement h2 {
    margin: 0 0 10px;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--highlight);
  }
  .statement :global(p) {
    margin: 0 0 14px;
  }
  .statement :global(strong) {
    color: var(--text);
  }
  .statement :global(code) {
    font-family: var(--font-mono);
    font-size: 13px;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--surface-raised);
    color: var(--text);
  }
  .statement :global(pre) {
    margin: 0 0 16px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    overflow-x: auto;
    line-height: 1.7;
  }
  .statement :global(pre code) {
    padding: 0;
    background: transparent;
    color: var(--text-soft);
  }
  .statement :global(ul) {
    margin: 0 0 14px;
    padding-left: 20px;
  }
  .statement :global(.link) {
    color: var(--link);
  }
  .editor {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 16px;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
    color: var(--text-muted);
  }
  .live {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .live[hidden] {
    display: none;
  }
  .view-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 40px;
    padding: 4px 8px 4px 16px;
    border-bottom: 1px solid var(--brand-border);
    background: var(--brand);
    color: var(--on-brand);
    font-size: 13px;
  }
  .view-info,
  .view-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .view-banner .file {
    color: inherit;
  }
  .view-banner .strong {
    font-weight: 600;
  }
  .view-banner .soft {
    opacity: 0.75;
  }
  .view-actions button {
    min-height: 44px;
    padding: 0 12px;
    border: 1px solid color-mix(in srgb, var(--on-brand) 50%, transparent);
    border-radius: 6px;
    background: transparent;
    color: var(--on-brand);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .view-actions button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .view-actions .back {
    border-color: var(--primary);
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 700;
  }
  .view-code {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 16px 0;
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: var(--code-size, 14px);
    line-height: 24px;
  }
  .view-line {
    display: flex;
  }
  .view-line .num {
    width: 52px;
    flex: none;
    box-sizing: border-box;
    padding-right: 12px;
    text-align: right;
    color: var(--text-faint);
    user-select: none;
  }
  .view-line .text {
    white-space: pre;
    color: var(--text);
  }
  .file {
    font-family: var(--font-mono);
    color: var(--text);
  }
  .save-state {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .save-state.error {
    color: var(--err-text);
  }
  .panel {
    flex: none;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-sidebar);
  }
  .toolbar {
    display: flex;
    align-items: stretch;
    gap: 4px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 12px;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }
  .tab.active {
    border-bottom-color: var(--primary);
    color: var(--text);
  }
  .count {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--surface-raised);
    color: var(--text-soft);
    font-size: 11px;
    line-height: 20px;
    text-align: center;
  }
  .pane {
    display: none;
    flex: 1;
    min-height: 0;
  }
  .pane.shown {
    display: block;
  }
  .pane-error {
    margin: 16px 24px;
    padding: 12px 16px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
    font-size: 14px;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--warn);
  }
</style>
