<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import CodeEditor from '../components/CodeEditor.svelte'
  import DifficultyBadge from '../components/DifficultyBadge.svelte'
  import { getConfig, getExercise, readSolution, setLanguage, writeSolution } from '../lib/api'
  import { createAutosave, settle, type Autosave, type SaveStatus } from '../lib/autosave'
  import { renderStatement } from '../lib/markdown'
  import {
    LANGUAGE_LABEL,
    SOLUTION_FILE,
    type AppErrorPayload,
    type ExerciseDetail,
    type Language,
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
    if (next === language || busy) return
    busy = true
    notice = null
    try {
      if (!(await savedBeforeLeaving())) return
      code = await readSolution(id, next)
      language = next
      startAutosave(next)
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

  onDestroy(() => {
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
        <select bind:this={languageSelect} value={language} onchange={changeLanguage} disabled={busy}>
          {#each Object.entries(LANGUAGE_LABEL) as [value, label] (value)}
            <option {value}>{label}</option>
          {/each}
        </select>
      </label>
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
    <div class="body">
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
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--warn);
  }
</style>
