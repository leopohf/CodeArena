<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import GenerationStream from './GenerationStream.svelte'
  import { addCases, aiCancel, aiKeyStatus, generateCases, getConfig } from '../lib/api'
  import { aiConfigured, newGenerationId, showValue, stageLabel } from '../lib/generation'
  import type {
    AppErrorPayload,
    CasesDraft,
    GenerationStage,
    TestCase,
  } from '../lib/types'

  let {
    id,
    onclose,
    ondone,
    onsettings,
    refresh = 0,
  }: {
    id: string
    /** Changes when Settings closes, to check the provider again. */
    refresh?: number
    onclose: () => void
    /** The cases were added: the caller refreshes the case count. */
    ondone: () => void
    /** Open Settings › IA. */
    onsettings: () => void
  } = $props()

  type Phase = 'form' | 'generating' | 'review' | 'error'
  let phase = $state<Phase>('form')
  let configured = $state<boolean | null>(null)
  let count = $state(5)
  let stage = $state<GenerationStage>('requesting')
  let streamed = $state('')
  let error = $state<string | null>(null)
  let draft = $state<CasesDraft | null>(null)
  let picked = $state<boolean[]>([])
  let saving = $state(false)
  let saveError = $state<string | null>(null)
  let current: number | null = null
  let dialog = $state<HTMLDivElement>()

  const chosen = $derived(picked.filter(Boolean).length)
  const validCount = $derived(Number.isInteger(count) && count >= 1 && count <= 20)

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  onMount(() => dialog?.focus())

  // A phase switch removes the focused button; bring focus back to the dialog
  // so Escape keeps working.
  $effect(() => {
    void phase
    tick().then(() => dialog?.focus())
  })

  $effect(() => {
    void refresh
    Promise.all([getConfig(), aiKeyStatus()])
      .then(([config, keys]) => (configured = aiConfigured(config.ai, keys)))
      .catch(() => (configured = true))
  })

  onDestroy(() => {
    if (current !== null) aiCancel(current).catch(() => {})
  })

  async function run() {
    if (!validCount) return
    const generation = newGenerationId()
    current = generation
    streamed = ''
    stage = 'requesting'
    error = null
    phase = 'generating'
    try {
      const result = await generateCases(generation, id, count, (event) => {
        if (current !== generation) return
        if (event.kind === 'text') streamed += event.text
        else stage = event.stage
      })
      if (current !== generation) return
      current = null
      draft = result
      picked = result.cases.map(() => true)
      saveError = null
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

  function cancel() {
    if (current !== null) aiCancel(current).catch(() => {})
  }

  async function add() {
    if (!draft || chosen === 0 || saving) return
    saving = true
    saveError = null
    const cases: TestCase[] = draft.cases.filter((_, i) => picked[i]).map((c) => ({ ...c }))
    try {
      await addCases(id, { ...draft, cases })
      ondone()
    } catch (e) {
      saveError = message(e)
      saving = false
    }
  }

  function close() {
    if (saving) return
    cancel()
    onclose()
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      close()
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && close()}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="cases-title"
    tabindex="-1"
    bind:this={dialog}
    {onkeydown}
  >
    <h2 id="cases-title">Generar casos con IA</h2>

    {#if configured === false && phase !== 'generating'}
      <div class="warn" role="status">
        <p>
          Conecta tu proveedor de IA (API key o modelo local compatible con OpenAI) en Ajustes › IA.
        </p>
        <button type="button" onclick={onsettings}>Abrir Ajustes › IA</button>
      </div>
    {/if}

    {#if phase === 'form'}
      <form
        onsubmit={(e) => {
          e.preventDefault()
          run()
        }}
      >
        <label>
          Número de casos (1–20)
          <input type="number" min="1" max="20" step="1" bind:value={count} />
        </label>
        <div class="actions">
          <button type="button" onclick={close}>Cerrar</button>
          <button type="submit" class="primary" disabled={!validCount}>Generar</button>
        </div>
      </form>
    {:else if phase === 'generating'}
      <GenerationStream stage={stageLabel(stage)} text={streamed} oncancel={cancel} />
    {:else if phase === 'error'}
      <p class="error" role="alert">{error}</p>
      <div class="actions">
        <button type="button" onclick={close}>Cerrar</button>
        <button type="button" class="primary" onclick={run}>Reintentar</button>
      </div>
    {:else if draft}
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
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col"><span class="visually-hidden">Añadir</span></th>
              <th scope="col">Entrada</th>
              <th scope="col">Esperado</th>
              <th scope="col">Visibilidad</th>
            </tr>
          </thead>
          <tbody>
            {#each draft.cases as c, i (i)}
              <tr>
                <td><input type="checkbox" bind:checked={picked[i]} aria-label="Añadir caso {i + 1}" /></td>
                <td class="mono">{c.input.map(showValue).join(', ')}</td>
                <td class="mono">{showValue(c.expected)}</td>
                <td>{c.visible ? 'Visible' : 'Oculto'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="hint">Se reescribirá exercise.yaml (se guarda una copia en exercise.yaml.bak).</p>
      {#if saveError}
        <p class="error" role="alert">{saveError}</p>
      {/if}
      <div class="actions">
        <button type="button" onclick={close} disabled={saving}>Cancelar</button>
        <button type="button" class="primary" onclick={add} disabled={chosen === 0 || saving}>
          {saving ? 'Añadiendo…' : `Añadir ${chosen} ${chosen === 1 ? 'caso' : 'casos'}`}
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgb(0 0 0 / 0.55);
  }
  .dialog {
    width: min(720px, 100%);
    max-height: 100%;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px 24px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 24px 64px rgb(0 0 0 / 0.45);
  }
  .dialog:focus {
    outline: none;
  }
  h2 {
    margin: 0;
    font-size: 18px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-weight: 600;
    font-size: 14px;
  }
  input[type='number'] {
    width: 120px;
    min-height: 40px;
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }
  .table-wrap {
    overflow: auto;
    max-height: 340px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  table {
    width: 100%;
    border-collapse: collapse;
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
  .mono {
    font-family: var(--font-mono);
    font-size: 13px;
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: 14px;
  }
  .error {
    margin: 0;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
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
  .actions {
    display: flex;
    gap: 12px;
    justify-content: flex-end;
  }
  .actions button {
    min-height: 40px;
    padding: 0 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  .actions button.primary {
    border-color: transparent;
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 600;
  }
  .actions button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
