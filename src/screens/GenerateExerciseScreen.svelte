<script lang="ts">
  import { onDestroy } from 'svelte'
  import DifficultyBadge from '../components/DifficultyBadge.svelte'
  import GenerationStream from '../components/GenerationStream.svelte'
  import {
    aiCancel,
    aiKeyStatus,
    createExercise,
    generateExercise,
    getConfig,
  } from '../lib/api'
  import {
    aiConfigured,
    canSave,
    newGenerationId,
    showValue,
    stageLabel,
  } from '../lib/generation'
  import { renderStatement } from '../lib/markdown'
  import {
    DIFFICULTY_LABEL,
    type AppErrorPayload,
    type Difficulty,
    type ExerciseDraft,
    type GenerateRequest,
    type GenerationStage,
    type TestCase,
  } from '../lib/types'

  let {
    onback,
    onopen,
    onsettings,
    refresh = 0,
  }: {
    onback: () => void
    onopen: (id: string) => void
    /** Open Settings › IA. */
    onsettings: () => void
    /** Changes when Settings closes, to check the provider again. */
    refresh?: number
  } = $props()

  const MAX_DESCRIPTION = 1000

  type Phase = 'form' | 'generating' | 'review' | 'error'
  let phase = $state<Phase>('form')
  let configured = $state<boolean | null>(null)

  let topicInput = $state('')
  let difficultyInput = $state<Difficulty>('medium')
  let description = $state('')

  let stage = $state<GenerationStage>('requesting')
  let streamed = $state('')
  let error = $state<string | null>(null)
  let current: number | null = null
  let lastRequest: GenerateRequest | null = null

  let draft = $state<ExerciseDraft | null>(null)
  let title = $state('')
  let topic = $state('')
  let difficulty = $state<Difficulty>('medium')
  let statement = $state('')
  let cases = $state<TestCase[]>([])
  let initial = ''
  let creating = $state(false)
  let createError = $state<string | null>(null)
  let confirmDiscard = $state(false)

  const reason = $derived(canSave({ title, topic, statement, cases }))
  const edited = $derived(draft !== null && snapshot() !== initial)
  const preview = $derived(renderStatement(statement))
  const fn = $derived(draft?.exercise.function)
  const signature = $derived(
    fn ? `${fn.name}(${fn.parameters.map((p) => `${p.name}: ${p.type}`).join(', ')}): ${fn.returns}` : '',
  )

  function snapshot(): string {
    return JSON.stringify({ title, topic, difficulty, statement, cases })
  }

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  $effect(() => {
    void refresh
    Promise.all([getConfig(), aiKeyStatus()])
      .then(([config, keys]) => (configured = aiConfigured(config.ai, keys)))
      .catch(() => (configured = true))
  })

  onDestroy(() => {
    if (current !== null) aiCancel(current).catch(() => {})
  })

  async function run(request: GenerateRequest) {
    lastRequest = request
    const generation = newGenerationId()
    current = generation
    streamed = ''
    stage = 'requesting'
    error = null
    phase = 'generating'
    try {
      const result = await generateExercise(generation, request, (event) => {
        if (current !== generation) return
        if (event.kind === 'text') streamed += event.text
        else stage = event.stage
      })
      if (current !== generation) return
      current = null
      draft = result
      const e = result.exercise
      title = e.title
      topic = e.topic
      difficulty = e.difficulty
      statement = e.statement
      cases = e.cases.map((c) => ({ ...c }))
      initial = snapshot()
      createError = null
      confirmDiscard = false
      phase = 'review'
    } catch (e) {
      if (current !== generation) return
      current = null
      if ((e as AppErrorPayload)?.kind === 'cancelled') {
        phase = 'form'
        return
      }
      error = message(e)
      phase = 'error'
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault()
    const text = topicInput.trim()
    if (!text) return
    const note = description.trim()
    run({
      topic: text,
      difficulty: difficultyInput,
      ...(note ? { description: note } : {}),
    })
  }

  function cancel() {
    if (current !== null) aiCancel(current).catch(() => {})
  }

  async function create() {
    if (!draft || reason || creating) return
    creating = true
    createError = null
    try {
      const id = await createExercise({
        ...draft,
        exercise: {
          ...draft.exercise,
          title: title.trim(),
          topic: topic.trim(),
          difficulty,
          statement,
          cases: cases.map((c) => ({ ...c })),
        },
      })
      onopen(id)
    } catch (e) {
      createError = message(e)
      creating = false
    }
  }

  function discard() {
    if (edited && !confirmDiscard) {
      confirmDiscard = true
      return
    }
    onback()
  }

  function removeCase(i: number) {
    cases.splice(i, 1)
  }
</script>

<main>
  <header>
    <button type="button" class="back" onclick={phase === 'review' ? discard : onback}>← Volver a Ejercicios</button>
    <h1>Nuevo ejercicio con IA</h1>
  </header>

  {#if configured === false && phase === 'form'}
    <div class="warn" role="status">
      <p>
        Para generar ejercicios conecta tu propio proveedor de IA: añade tu API key (o un modelo
        local compatible con OpenAI) en Ajustes › IA.
      </p>
      <button type="button" onclick={onsettings}>Abrir Ajustes › IA</button>
    </div>
  {/if}

  {#if phase === 'form'}
    <form onsubmit={submit}>
      <label>
        Tema
        <input type="text" maxlength="60" bind:value={topicInput} placeholder="Pilas, recursión, cadenas…" required />
      </label>
      <label>
        Complejidad
        <select bind:value={difficultyInput}>
          {#each Object.entries(DIFFICULTY_LABEL) as [value, label] (value)}
            <option {value}>{label}</option>
          {/each}
        </select>
      </label>
      <label>
        Descripción (opcional)
        <textarea
          rows="5"
          maxlength={MAX_DESCRIPTION}
          bind:value={description}
          placeholder="Qué debe pedir el ejercicio, ejemplos, restricciones…"
        ></textarea>
        <span class="counter">{description.length} / {MAX_DESCRIPTION}</span>
      </label>
      <div class="actions">
        <button type="submit" class="primary" disabled={!topicInput.trim()}>Generar</button>
      </div>
    </form>
  {:else if phase === 'generating'}
    <GenerationStream stage={stageLabel(stage)} text={streamed} oncancel={cancel} />
  {:else if phase === 'error'}
    <div class="error" role="alert">
      <p>{error}</p>
      <div class="actions">
        <button type="button" onclick={() => (phase = 'form')}>Volver al formulario</button>
        <button
          type="button"
          class="primary"
          onclick={() => lastRequest && run(lastRequest)}
        >
          Reintentar
        </button>
        {#if configured === false}
          <button type="button" onclick={onsettings}>Abrir Ajustes › IA</button>
        {/if}
      </div>
    </div>
  {:else if draft}
    <section class="review">
      {#if draft.discarded.length > 0}
        <div class="warn" role="status">
          <div>
            <p>Se descartaron {draft.discarded.length} entradas:</p>
            <ul>
              {#each draft.discarded as d, i (i)}<li>{d}</li>{/each}
            </ul>
          </div>
        </div>
      {/if}

      <div class="grid">
        <label>
          Título
          <input type="text" bind:value={title} />
        </label>
        <label>
          Tema
          <input type="text" bind:value={topic} />
        </label>
        <label>
          Complejidad
          <span class="inline">
            <select bind:value={difficulty}>
              {#each Object.entries(DIFFICULTY_LABEL) as [value, label] (value)}
                <option {value}>{label}</option>
              {/each}
            </select>
            <DifficultyBadge {difficulty} />
          </span>
        </label>
      </div>

      <div class="statement-edit">
        <label>
          Enunciado (Markdown)
          <textarea rows="14" bind:value={statement}></textarea>
        </label>
        <div class="preview">
          <span class="caption">Vista previa</span>
          <!-- Sanitized by renderStatement (DOMPurify, links made inert). -->
          {@html preview}
        </div>
      </div>

      <div class="readonly">
        <span class="caption">Firma</span>
        <code>{signature}</code>
        {#each [['Plantilla Java', draft.exercise.templates?.java], ['Plantilla TypeScript', draft.exercise.templates?.typescript]] as [label, code] (label)}
          {#if code}
            <span class="caption">{label}</span>
            <pre>{code}</pre>
          {/if}
        {/each}
      </div>

      <div class="cases">
        <span class="caption">Casos de prueba</span>
        <table>
          <thead>
            <tr>
              <th scope="col">Entrada</th>
              <th scope="col">Esperado</th>
              <th scope="col">Visible</th>
              <th scope="col"><span class="visually-hidden">Quitar</span></th>
            </tr>
          </thead>
          <tbody>
            {#each cases as c, i (i)}
              <tr>
                <td class="mono">{c.input.map(showValue).join(', ')}</td>
                <td class="mono">{showValue(c.expected)}</td>
                <td>
                  <input type="checkbox" bind:checked={c.visible} aria-label="Caso {i + 1} visible" />
                </td>
                <td>
                  <button type="button" class="small" onclick={() => removeCase(i)} aria-label="Quitar caso {i + 1}">
                    Quitar
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      {#if createError}
        <p class="error-text" role="alert">{createError}</p>
      {/if}
      {#if reason}
        <p class="hint">{reason}</p>
      {/if}
      {#if confirmDiscard}
        <p class="hint" role="alert">Has editado el borrador. ¿Descartarlo de todos modos?</p>
      {/if}
      <div class="actions">
        {#if createError}
          <button type="button" onclick={create} disabled={creating}>Reintentar</button>
        {/if}
        <button type="button" onclick={discard}>
          {confirmDiscard ? 'Sí, descartar' : 'Descartar'}
        </button>
        {#if confirmDiscard}
          <button type="button" onclick={() => (confirmDiscard = false)}>Seguir editando</button>
        {/if}
        <button type="button" class="primary" onclick={create} disabled={!!reason || creating}>
          {creating ? 'Creando…' : 'Crear ejercicio'}
        </button>
      </div>
    </section>
  {/if}
</main>

<style>
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 40px 48px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  h1 {
    margin: 8px 0 0;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  header {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  form,
  .review {
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 960px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-weight: 600;
    font-size: 14px;
  }
  input[type='text'],
  select,
  textarea {
    min-height: 40px;
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-weight: 400;
  }
  textarea {
    resize: vertical;
  }
  .counter {
    align-self: flex-end;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-muted);
  }
  .grid {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr;
    gap: 16px;
  }
  .inline {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .statement-edit {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .preview {
    max-height: 420px;
    overflow: auto;
    padding: 12px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .preview :global(pre) {
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--terminal-bg);
    overflow-x: auto;
  }
  .caption {
    display: block;
    margin-bottom: 6px;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .readonly {
    display: flex;
    flex-direction: column;
  }
  .readonly code,
  .readonly pre,
  .mono {
    font-family: var(--font-mono);
    font-size: 13px;
  }
  .readonly pre {
    margin: 0 0 12px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--terminal-bg);
    overflow: auto;
    max-height: 240px;
  }
  .readonly code {
    margin-bottom: 12px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    border: 1px solid var(--border);
    background: var(--surface);
  }
  th {
    padding: 8px 12px;
    text-align: left;
    font-size: 12px;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
  }
  td {
    padding: 6px 12px;
    border-bottom: 1px solid var(--divider);
    overflow-wrap: anywhere;
  }
  .warn {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    border-radius: var(--radius-lg);
    background: var(--warn-bg);
    color: var(--warn-text);
    font-size: 14px;
  }
  .warn p {
    margin: 0;
    flex: 1;
  }
  .warn ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }
  .warn > button {
    min-height: 36px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius);
    background: var(--warn);
    color: var(--on-accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .error {
    padding: 16px 20px;
    border-radius: var(--radius-lg);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .error p,
  .error-text {
    margin: 0 0 12px;
  }
  .error-text {
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: 14px;
  }
  .actions {
    display: flex;
    gap: 12px;
    justify-content: flex-end;
    flex-wrap: wrap;
  }
  button {
    min-height: 40px;
    padding: 0 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  button.primary {
    border-color: transparent;
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 600;
  }
  button.small {
    min-height: 32px;
    padding: 0 10px;
    font-size: 13px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .back {
    border: none;
    background: none;
    padding: 0;
    color: var(--text-muted);
  }
  .back:hover {
    color: var(--text);
  }
</style>
