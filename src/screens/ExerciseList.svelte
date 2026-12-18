<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import DifficultyBadge from '../components/DifficultyBadge.svelte'
  import StartDialog from '../components/StartDialog.svelte'
  import { getConfig, getProgress, listExercises } from '../lib/api'
  import { filterExercises, sortExercises, topics, type Column } from '../lib/exercise-list'
  import { bestScores, solvedSummary, statusFrom, type ExerciseStatus } from '../lib/progress-stats'
  import type { AppErrorPayload, Difficulty, ExerciseSummary, Submission } from '../lib/types'

  let {
    onopen,
    banner = null,
    onconfigure,
    ondismiss,
    ongenerate,
  }: {
    /** `minutes`: the time limit chosen in the start dialog, `null` for none. */
    onopen: (id: string, minutes: number | null) => void
    /** Missing-environment notice, if any. */
    banner?: string | null
    onconfigure?: () => void
    ondismiss?: () => void
    /** Open "Nuevo ejercicio con IA". */
    ongenerate?: () => void
  } = $props()

  const COLUMNS: { key: Column; label: string; right?: boolean }[] = [
    { key: 'title', label: 'Ejercicio' },
    { key: 'topic', label: 'Tema' },
    { key: 'difficulty', label: 'Complejidad' },
    { key: 'time', label: 'Tiempo máx.' },
    { key: 'score', label: 'Mejor puntuación', right: true },
  ]

  let exercises = $state<ExerciseSummary[] | null>(null)
  let folder = $state('')
  let error = $state<string | null>(null)
  let submissions = $state<Submission[]>([])
  let progressError = $state<string | null>(null)

  let text = $state('')
  let topic = $state<string | null>(null)
  let difficulty = $state<Difficulty | null>(null)
  let column = $state<Column>('difficulty')
  let direction = $state<'asc' | 'desc'>('asc')
  const expanded = new SvelteSet<string>()
  let starting = $state<(ExerciseSummary & { maxMinutes: number }) | null>(null)
  // Focus goes back to the title that opened the start dialog.
  let trigger: HTMLElement | null = null

  function choose(e: ExerciseSummary, button: HTMLElement) {
    if (e.maxMinutes === null) return onopen(e.id, null)
    trigger = button
    starting = { ...e, maxMinutes: e.maxMinutes }
  }

  function cancelStart() {
    starting = null
    trigger?.focus()
  }

  const all = $derived(exercises ?? [])
  const availableTopics = $derived(topics(all))
  const best = $derived(bestScores(submissions))
  const summary = $derived(solvedSummary(submissions, all))
  const visible = $derived(
    sortExercises(filterExercises(all, { text, topic, difficulty }), column, direction, best),
  )

  const STATUS_LABEL: Record<ExerciseStatus, string> = {
    solved: 'Resuelto',
    attempted: 'Intentado',
    new: 'Sin intentar',
  }

  const statusOf = (id: string): ExerciseStatus => statusFrom(best, id)

  Promise.all([listExercises(), getConfig()])
    .then(([list, config]) => {
      exercises = list
      folder = config.exercisesFolder
    })
    .catch((e: AppErrorPayload) => {
      error = e.message ?? String(e)
    })

  // The list is mounted again every time it is shown, so this also refreshes
  // the statuses when coming back from an exercise.
  getProgress()
    .then((p) => {
      submissions = p.submissions
    })
    .catch((e: AppErrorPayload) => {
      progressError = e.message ?? String(e)
    })

  function chooseColumn(key: Column) {
    direction = key === column && direction === 'asc' ? 'desc' : 'asc'
    column = key
  }

  function toggleDetails(id: string) {
    if (expanded.has(id)) expanded.delete(id)
    else expanded.add(id)
  }
</script>

<main>
  <header>
    <div class="headings">
      <h1>Ejercicios</h1>
      <p>Elige un problema, escribe tu solución y pásala por los casos de prueba.</p>
    </div>
    <button type="button" class="generate" onclick={ongenerate}>Nuevo ejercicio con IA</button>
    <div class="filters">
      <label class="field">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <circle cx="11" cy="11" r="7" /><line x1="21" y1="21" x2="16.5" y2="16.5" />
        </svg>
        <span class="visually-hidden">Buscar ejercicio</span>
        <input type="search" placeholder="Buscar ejercicio" bind:value={text} />
      </label>
      <label class="field">
        Tema
        <select bind:value={topic}>
          <option value={null}>Todos</option>
          {#each availableTopics as t (t)}
            <option value={t}>{t}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        Complejidad
        <select bind:value={difficulty}>
          <option value={null}>Todas</option>
          <option value="easy">Fácil</option>
          <option value="medium">Media</option>
          <option value="hard">Difícil</option>
        </select>
      </label>
    </div>
  </header>

  {#if banner}
    <div class="banner" role="status">
      <p>{banner}</p>
      <button type="button" class="banner-action" onclick={onconfigure}>Configurar entorno</button>
      <button type="button" class="banner-close" onclick={ondismiss} aria-label="Cerrar aviso">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <line x1="6" y1="6" x2="18" y2="18" /><line x1="18" y1="6" x2="6" y2="18" />
        </svg>
      </button>
    </div>
  {/if}

  {#if error}
    <p class="notice error" role="alert">No se pudieron cargar los ejercicios: {error}</p>
  {:else if exercises === null}
    <p class="notice">Cargando ejercicios…</p>
  {:else if exercises.length === 0}
    <p class="notice">No hay ejercicios en <code>{folder}</code>.</p>
  {:else}
    <div class="summary">
      <span>Mostrando {visible.length} de {all.length} ejercicios</span>
      <span>{summary.solved} de {summary.total} resueltos</span>
    </div>
    {#if progressError}
      <p class="notice error" role="alert">No se pudo cargar tu progreso: {progressError}</p>
    {/if}

    <div class="table-wrap">
      <table>
        <colgroup>
          <col class="c-status" />
          <col />
          <col class="c-topic" />
          <col class="c-difficulty" />
          <col class="c-time" />
          <col class="c-score" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col" class="status">Estado</th>
            {#each COLUMNS as c (c.key)}
              {@const active = c.key === column}
              <th
                scope="col"
                class:right={c.right}
                aria-sort={active ? (direction === 'asc' ? 'ascending' : 'descending') : 'none'}
              >
                <button type="button" class:active onclick={() => chooseColumn(c.key)}>
                  {c.label}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    {#if !active}
                      <polyline points="7 9 12 4 17 9" /><polyline points="7 15 12 20 17 15" />
                    {:else if direction === 'asc'}
                      <polyline points="6 15 12 9 18 15" />
                    {:else}
                      <polyline points="6 9 12 15 18 9" />
                    {/if}
                  </svg>
                </button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each visible as e, row (e.id)}
            {@const hasErrors = e.errors.length > 0}
            {@const status = statusOf(e.id)}
            <tr>
              <td class="status">
                <svg
                  class={status}
                  width="20"
                  height="20"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  role="img"
                  aria-label={STATUS_LABEL[status]}
                >
                  {#if status === 'solved'}
                    <polyline points="20 6 9 17 4 12" />
                  {:else if status === 'attempted'}
                    <circle cx="12" cy="12" r="8" />
                    <path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor" stroke="none" />
                  {:else}
                    <circle cx="12" cy="12" r="8" />
                  {/if}
                </svg>
              </td>
              <td>
                <div class="title">
                  {#if hasErrors}
                    <span>{e.title}</span>
                  {:else}
                    <button type="button" class="open" onclick={(ev) => choose(e, ev.currentTarget)}>{e.title}</button>
                  {/if}
                  {#if hasErrors}
                    <span class="has-errors">Con errores</span>
                    <button
                      type="button"
                      class="details"
                      aria-expanded={expanded.has(e.id)}
                      aria-controls="errors-{row}"
                      onclick={() => toggleDetails(e.id)}
                    >
                      {expanded.has(e.id) ? 'Ocultar detalles' : 'Ver detalles'}
                    </button>
                  {/if}
                </div>
              </td>
              <td class="soft">{e.topic}</td>
              <td>
                {#if e.difficulty}<DifficultyBadge difficulty={e.difficulty} />{/if}
              </td>
              <td class="mono">{e.maxMinutes === null ? '—' : `${e.maxMinutes} min`}</td>
              <td class="right mono">{best.get(e.id) ?? '—'}</td>
            </tr>
            {#if hasErrors}
              <!-- Always in the DOM so aria-controls points at a real element. -->
              <tr class="error-row" hidden={!expanded.has(e.id)}>
                <td></td>
                <td colspan="5">
                  <ul id="errors-{row}">
                    {#each e.errors as message, i (i)}
                      <li>{message}</li>
                    {/each}
                  </ul>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
      {#if visible.length === 0}
        <p class="empty">No hay ejercicios con estos filtros.</p>
      {/if}
    </div>
  {/if}
</main>

{#if starting}
  {@const id = starting.id}
  <StartDialog exercise={starting} onstart={(minutes) => onopen(id, minutes)} oncancel={cancelStart} />
{/if}

<style>
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 40px 48px;
    display: flex;
    flex-direction: column;
    gap: 28px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .headings {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h1 {
    margin: 0;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .headings p {
    margin: 0;
    color: var(--text-muted);
    font-size: 15px;
  }
  .generate {
    min-height: 44px;
    padding: 0 18px;
    border: 0;
    border-radius: var(--radius);
    background: var(--primary);
    color: var(--on-primary);
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 6px 0 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text-muted);
  }
  .field input {
    width: 200px;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
  }
  .field select {
    min-height: 40px;
    border: 0;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-weight: 600;
  }
  .summary {
    display: flex;
    justify-content: space-between;
    color: var(--text-muted);
  }
  .notice {
    margin: 0;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text-muted);
  }
  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 16px;
    padding: 12px 12px 12px 16px;
    border-radius: var(--radius-lg);
    background: var(--warn-bg);
    color: var(--warn-text);
    font-size: 14px;
  }
  .banner p {
    flex: 1;
    margin: 0;
  }
  .banner button {
    border: none;
    font: inherit;
    cursor: pointer;
  }
  .banner-action {
    min-height: 36px;
    padding: 0 12px;
    border-radius: var(--radius);
    background: var(--warn);
    color: var(--on-accent);
    font-weight: 600;
    white-space: nowrap;
  }
  .banner-close {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: var(--radius);
    background: none;
    color: inherit;
  }
  .notice.error {
    background: var(--err-bg);
    color: var(--err-text);
    border-color: transparent;
  }
  .table-wrap {
    overflow-x: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  /* Fixed widths: expanding a row's errors does not shift the columns. */
  table {
    width: 100%;
    min-width: 960px;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .c-status {
    width: 96px;
  }
  .c-topic {
    width: 200px;
  }
  .c-difficulty {
    width: 180px;
  }
  .c-time {
    width: 150px;
  }
  .c-score {
    width: 220px;
  }
  thead tr {
    text-align: left;
    color: var(--text-muted);
  }
  th {
    padding: 6px 12px;
    font-weight: 600;
    border-bottom: 1px solid var(--border);
  }
  th.status {
    padding: 14px 20px;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  th button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 40px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    cursor: pointer;
  }
  th button svg {
    color: var(--text-faint);
  }
  th button.active {
    background: var(--selected);
    color: var(--text);
  }
  th button.active svg {
    color: var(--accent);
  }
  tbody tr {
    border-bottom: 1px solid var(--divider);
  }
  td {
    padding: 0 20px;
    height: 56px;
  }
  td.status {
    color: var(--text-faint);
  }
  td.status .solved {
    color: var(--ok);
  }
  td.status .attempted {
    color: var(--warn);
  }
  .right {
    text-align: right;
  }
  .soft {
    color: var(--text-muted);
  }
  .mono {
    font-family: var(--font-mono);
    color: var(--text-soft);
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    font-weight: 600;
  }
  .open {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--link);
    font: inherit;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }
  .open:hover {
    color: var(--link-hover);
    text-decoration: underline;
  }
  .has-errors {
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--err-bg);
    color: var(--err-text);
    font-size: 12px;
  }
  .details {
    min-height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: transparent;
    color: var(--text-soft);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .error-row td {
    height: auto;
    padding-bottom: 16px;
  }
  .error-row ul {
    margin: 0;
    padding-left: 18px;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--err-text);
    white-space: pre-wrap;
  }
  .empty {
    margin: 0;
    padding: 32px;
    text-align: center;
    color: var(--text-muted);
  }
</style>
