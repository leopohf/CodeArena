<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import CodeEditor from '../components/CodeEditor.svelte'
  import DifficultyBadge from '../components/DifficultyBadge.svelte'
  import TestResults from '../components/TestResults.svelte'
  import {
    getConfig,
    getExercise,
    readSolution,
    cancelRun,
    nextRunId,
    runSolution,
    setLanguage,
    writeSolution,
  } from '../lib/api'
  import { createAutosave, settle, type Autosave, type SaveStatus } from '../lib/autosave'
  import { renderStatement } from '../lib/markdown'
  import { PANEL_MIN, clampPanelHeight, loadPanelHeight, savePanelHeight } from '../lib/panel-size'
  import { actionFor, shortcutContext, shortcutLabel } from '../lib/shortcuts'
  import {
    LANGUAGE_LABEL,
    SOLUTION_FILE,
    type AppErrorPayload,
    type ExerciseDetail,
    type Language,
    type RunMode,
    type RunReport,
  } from '../lib/types'

  let { id, onback }: { id: string; onback: () => void } = $props()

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
  let tab = $state<'cases' | 'terminal'>('cases')
  let terminalLoad = $state<Promise<typeof import('../components/Terminal.svelte')> | null>(null)
  // The panel is always shown; dragging its top edge sets its height.
  let panelHeight = $state(loadPanelHeight(localStorage))
  // Height shared by the editor and the panel, measured from the layout.
  let bodyHeight = $state(0)
  const shownHeight = $derived(bodyHeight > 0 ? clampPanelHeight(panelHeight, bodyHeight) : panelHeight)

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
        exercise = detail
      })
      .catch((e) => {
        loadError = message(e)
      })
  })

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

  async function run(mode: RunMode) {
    if (running || busy || !exercise) return
    notice = null
    running = true
    try {
      // The run uses the file on disk; if saving fails, the save error stays
      // visible in the editor bar and nothing is run.
      if (!(await settle(autosave))) return
      tab = 'cases'
      runError = null
      currentRun = nextRunId()
      report = await runSolution(currentRun, id, language, mode)
    } catch (e) {
      report = null
      runError = message(e)
    } finally {
      running = false
    }
  }

  // Left/Right move between the two tabs, as in any tab list.
  function onTabKeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
    event.preventDefault()
    if (tab === 'cases') openTerminal()
    else tab = 'cases'
    void tick().then(() => document.getElementById(`tab-${tab}`)?.focus())
  }

  function openTerminal() {
    tab = 'terminal'
    terminalLoad ??= import('../components/Terminal.svelte')
  }

  function resizePanel(height: number) {
    panelHeight = clampPanelHeight(height, bodyHeight)
  }

  let drag = $state<{ y: number; height: number } | null>(null)

  function startDrag(event: PointerEvent) {
    if (event.button !== 0) return
    event.preventDefault()
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
    drag = { y: event.clientY, height: shownHeight }
  }

  function moveDrag(event: PointerEvent) {
    if (drag) resizePanel(drag.height + drag.y - event.clientY)
  }

  function endDrag() {
    if (!drag) return
    drag = null
    savePanelHeight(localStorage, panelHeight)
  }

  // Up and Down move the edge, Home and End take it to either limit.
  function onSplitterKeydown(event: KeyboardEvent) {
    const steps: Record<string, number> = {
      ArrowUp: shownHeight + 24,
      ArrowDown: shownHeight - 24,
      Home: bodyHeight,
      End: PANEL_MIN,
    }
    if (!(event.key in steps)) return
    event.preventDefault()
    resizePanel(steps[event.key])
    savePanelHeight(localStorage, panelHeight)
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
          disabled={running || busy}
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
          disabled={running || busy}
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
    <div class="body" bind:clientHeight={bodyHeight}>
      <div class="workspace">
        <section class="statement" aria-label="Enunciado">
          <h2>{exercise.title}</h2>
          <!-- Sanitized by renderStatement (DOMPurify, links made inert). -->
          {@html statementHtml}
        </section>
        <section class="editor" aria-label="Editor de código">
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
          <CodeEditor value={code} {language} onchange={(text) => autosave?.schedule(text)} />
        </section>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="splitter"
        class:dragging={drag !== null}
        role="separator"
        aria-orientation="horizontal"
        aria-label="Altura del panel de resultados y terminal"
        aria-controls="panel"
        aria-valuemin={PANEL_MIN}
        aria-valuemax={Math.max(PANEL_MIN, bodyHeight)}
        aria-valuenow={shownHeight}
        tabindex="0"
        title="Arrastra para cambiar la altura"
        onpointerdown={startDrag}
        onpointermove={moveDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
        onkeydown={onSplitterKeydown}
      ></div>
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
            onclick={() => (tab = 'cases')}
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
            class:active={tab === 'terminal'}
            role="tab"
            id="tab-terminal"
            aria-selected={tab === 'terminal'}
            aria-controls="pane-terminal"
            tabindex={tab === 'terminal' ? 0 : -1}
            onclick={openTerminal}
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
          <TestResults {report} {running} error={runError} />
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
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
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
    flex-wrap: wrap;
  }
  .statement {
    flex: 1 1 480px;
    max-width: 100%;
    min-height: 0;
    height: 100%;
    overflow-y: auto;
    padding: 28px 32px;
    border-right: 1px solid var(--border);
    background: var(--bg-sidebar);
    color: var(--text-soft);
    line-height: 1.6;
  }
  .statement h2 {
    margin: 0 0 10px;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--text);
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
    color: var(--accent);
  }
  .editor {
    flex: 999 1 560px;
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
  /* The panel's top edge; its hit area is taller than the 1 px line. */
  .splitter {
    flex: none;
    position: relative;
    height: 1px;
    background: var(--border);
    cursor: row-resize;
    touch-action: none;
    z-index: 1;
  }
  .splitter::before {
    content: '';
    position: absolute;
    inset: -4px 0;
  }
  .splitter:hover,
  .splitter.dragging,
  .splitter:focus-visible {
    outline: none;
    background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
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
    border-bottom-color: var(--accent);
    color: var(--text);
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
