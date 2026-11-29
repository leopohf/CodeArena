<script lang="ts">
  import { tick } from 'svelte'
  import { exportProgress, getConfig, getProgress, listExercises } from '../lib/api'
  import {
    byDifficulty,
    byTopic,
    formatDate,
    formatDay,
    history,
    overview,
    type BarRow,
  } from '../lib/progress-stats'
  import {
    LANGUAGE_LABEL,
    type AppErrorPayload,
    type ExerciseSummary,
    type ExportFormat,
    type Submission,
  } from '../lib/types'

  let { onopen }: { onopen: (id: string) => void } = $props()

  let submissions = $state<Submission[] | null>(null)
  let recoveredFrom = $state<string | null>(null)
  let name = $state<string | null>(null)
  let exercises = $state<ExerciseSummary[]>([])
  let error = $state<string | null>(null)
  const now = new Date()

  const subs = $derived(submissions ?? [])
  const stats = $derived(overview(subs, exercises))
  const difficultyRows = $derived(byDifficulty(subs, exercises))
  const topicRows = $derived(byTopic(subs, exercises))
  const rows = $derived(history(subs))
  // Thousands of submissions would make a slow table: newest first, in pages.
  const PAGE = 50
  let shown = $state(PAGE)
  const visibleRows = $derived(rows.slice(0, shown))
  const openable = $derived(new Set(exercises.filter((e) => e.errors.length === 0).map((e) => e.id)))

  const DIFFICULTY_FILL: Record<string, string> = {
    Fácil: 'var(--ok)',
    Media: 'var(--warn)',
    Difícil: 'var(--err)',
  }

  Promise.all([getProgress(), listExercises(), getConfig()])
    .then(([progress, list, config]) => {
      name = config.name ?? null
      exercises = list
      submissions = progress.submissions
      recoveredFrom = progress.recovered_from
    })
    .catch((e: AppErrorPayload) => {
      error = e.message ?? String(e)
    })

  // Export menu.
  let menuOpen = $state(false)
  let exporting = $state(false)
  let exportResult = $state<{ ok: boolean; text: string } | null>(null)
  let menuButton = $state<HTMLButtonElement>()
  let menu = $state<HTMLDivElement>()

  async function toggleMenu() {
    menuOpen = !menuOpen
    if (menuOpen) {
      await tick()
      menu?.querySelector('button')?.focus()
    }
  }

  function closeMenu() {
    menuOpen = false
    menuButton?.focus()
  }

  function onMenuKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault()
      closeMenu()
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      const items = [...(menu?.querySelectorAll('button') ?? [])]
      const i = items.indexOf(document.activeElement as HTMLButtonElement)
      const next = event.key === 'ArrowDown' ? i + 1 : i - 1
      items[(next + items.length) % items.length]?.focus()
    }
  }

  function onWindowClick(event: MouseEvent) {
    if (!menuOpen) return
    const target = event.target as Node
    if (!menu?.contains(target) && !menuButton?.contains(target)) menuOpen = false
  }

  async function exportAs(format: ExportFormat) {
    closeMenu()
    exporting = true
    exportResult = null
    try {
      const path = await exportProgress(format)
      if (path !== null) exportResult = { ok: true, text: `Guardado en ${path}` }
    } catch (e) {
      const payload = e as AppErrorPayload
      exportResult = { ok: false, text: payload?.message ?? String(e) }
    } finally {
      exporting = false
    }
  }

  function barLabel(r: BarRow): string {
    return `${r.label}: ${r.solved} de ${r.total} resueltos`
  }

  function percent(r: BarRow): number {
    return r.total === 0 ? 0 : (r.solved / r.total) * 100
  }
</script>

<svelte:window onclick={onWindowClick} />

<main>
  <header>
    <div class="identity">
      <div class="avatar" aria-hidden="true">
        {#if name}
          <span class="initial">{name.charAt(0).toLocaleUpperCase('es')}</span>
        {:else}
          <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="8" r="4" /><path d="M4 21a8 8 0 0 1 16 0" />
          </svg>
        {/if}
      </div>
      <div class="headings">
        <h1>{name ?? 'Mi progreso'}</h1>
        {#if stats.mainLanguage && stats.lastDate}
          <p>
            Lenguaje principal: {LANGUAGE_LABEL[stats.mainLanguage]} · Último envío: {formatDay(stats.lastDate, now)}
          </p>
        {/if}
      </div>
    </div>
    <div class="export">
      <button
        bind:this={menuButton}
        type="button"
        class="export-button"
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        aria-controls="export-menu"
        disabled={exporting}
        onclick={toggleMenu}
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><polyline points="7 10 12 15 17 10" /><line x1="12" y1="15" x2="12" y2="3" />
        </svg>
        {exporting ? 'Exportando…' : 'Exportar'}
      </button>
      {#if menuOpen}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div
          bind:this={menu}
          id="export-menu"
          class="menu"
          role="menu"
          aria-label="Formato de exportación"
          onkeydown={onMenuKeydown}
          onfocusout={(e) => {
            // Tab out of the menu closes it, like Escape or a click outside.
            const next = e.relatedTarget as Node | null
            if (next && !menu?.contains(next) && !menuButton?.contains(next)) menuOpen = false
          }}
        >
          <button type="button" role="menuitem" onclick={() => exportAs('json')}>JSON</button>
          <button type="button" role="menuitem" onclick={() => exportAs('yaml')}>YAML</button>
        </div>
      {/if}
    </div>
  </header>

  {#if exportResult}
    <p class="export-result" class:error={!exportResult.ok} role={exportResult.ok ? 'status' : 'alert'}>
      {exportResult.text}
    </p>
  {/if}

  {#if recoveredFrom}
    <p class="notice error" role="alert">
      Tu historial anterior estaba dañado y no se pudo leer. Se guardó una copia en {recoveredFrom}.
    </p>
  {/if}

  {#if error}
    <p class="notice error" role="alert">No se pudo cargar tu progreso: {error}</p>
  {:else if submissions === null}
    <p class="notice">Cargando progreso…</p>
  {:else if submissions.length === 0}
    <p class="notice">Todavía no has enviado ninguna solución.</p>
  {:else}
    <div class="cards">
      <div class="card">
        <span class="label">Ejercicios resueltos</span>
        <p class="value">{stats.solved}<span class="of"> / {stats.total}</span></p>
      </div>
      <div class="card">
        <span class="label">Puntuación media</span>
        <p class="value">{stats.averageScore}</p>
      </div>
      <div class="card">
        <span class="label">Envíos realizados</span>
        <p class="value">{stats.submissions}</p>
      </div>
      <div class="card">
        <span class="label">Casos superados</span>
        <p class="value">{stats.casesPassedPercent}<span class="of">%</span></p>
      </div>
    </div>

    <div class="panels">
      <section class="panel" aria-labelledby="by-difficulty">
        <h2 id="by-difficulty">Por complejidad</h2>
        <div class="difficulty-rows">
          {#each difficultyRows as r (r.label)}
            <div class="difficulty-row">
              <div class="row-head">
                <span>{r.label}</span>
                <span class="mono">{r.solved}/{r.total}</span>
              </div>
              <div class="track thick" role="img" aria-label={barLabel(r)}>
                <div class="fill" style:width="{percent(r)}%" style:background={DIFFICULTY_FILL[r.label]}></div>
              </div>
            </div>
          {/each}
        </div>
      </section>

      <section class="panel" aria-labelledby="by-topic">
        <h2 id="by-topic">Por tema</h2>
        {#if topicRows.length === 0}
          <p class="soft">No hay temas.</p>
        {:else}
          <div class="topic-rows">
            {#each topicRows as r (r.label)}
              <div class="topic-row">
                <span class="topic">{r.label}</span>
                <div class="track" role="img" aria-label={barLabel(r)}>
                  <div class="fill accent" style:width="{percent(r)}%"></div>
                </div>
                <span class="mono right">{r.solved}/{r.total}</span>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    </div>

    <section class="results" aria-labelledby="results-title">
      <h2 id="results-title">Resultados de mis ejercicios</h2>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Ejercicio</th>
              <th scope="col">Fecha</th>
              <th scope="col">Lenguaje</th>
              <th scope="col">Casos</th>
              <th scope="col" class="right">Puntuación</th>
              <th scope="col">Estado</th>
            </tr>
          </thead>
          <tbody>
            {#each visibleRows as r, i (i)}
              <tr>
                <td>
                  {#if openable.has(r.exercise)}
                    <button type="button" class="link" onclick={() => onopen(r.exercise)}>{r.title}</button>
                  {:else}
                    <span class="title">{r.title}</span>
                  {/if}
                </td>
                <td class="soft">{formatDate(r.date, now)}</td>
                <td class="soft">{LANGUAGE_LABEL[r.language]}</td>
                <td class="mono">{r.passed}/{r.total}</td>
                <td class="mono right">{r.score}</td>
                <td>
                  <span class="pill" class:solved={r.status === 'Resuelto'}>{r.status}</span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if rows.length > shown}
        <button type="button" class="more" onclick={() => (shown += PAGE)}>
          Ver más ({rows.length - shown} restantes)
        </button>
      {/if}
    </section>
  {/if}
</main>

<style>
  .more {
    display: block;
    margin: 12px auto 0;
    min-height: 40px;
    padding: 0 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface-raised);
    color: var(--text);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }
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
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .identity {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .avatar {
    width: 72px;
    height: 72px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--brand-alt);
    color: var(--on-brand-alt);
    font-size: 28px;
    font-weight: 700;
  }
  .initial {
    font-size: 28px;
    font-weight: 700;
    color: var(--on-brand-alt);
  }
  .headings {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .headings p {
    margin: 0;
    font-size: 14px;
    color: var(--text-muted);
  }
  .export {
    position: relative;
  }
  .export-button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .export-button:disabled {
    color: var(--text-muted);
    cursor: default;
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 10;
    min-width: 140px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface-raised);
  }
  .menu button {
    min-height: 40px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--selected);
  }
  .export-result {
    margin: -12px 0 0;
    color: var(--ok-text);
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .export-result.error {
    color: var(--err-text);
  }
  .notice {
    margin: 0;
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
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 16px;
  }
  .card,
  .panel {
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  .label {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .value {
    margin: 8px 0 0;
    font-size: 34px;
    font-weight: 700;
    line-height: 1.1;
  }
  .of {
    font-size: 18px;
    font-weight: 500;
    color: var(--text-muted);
  }
  .panels {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 16px;
  }
  h2 {
    margin: 0 0 16px;
    font-size: 16px;
    font-weight: 600;
  }
  .difficulty-rows,
  .topic-rows {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .row-head {
    display: flex;
    justify-content: space-between;
    margin-bottom: 8px;
    font-size: 14px;
  }
  .topic-row {
    display: grid;
    grid-template-columns: 170px 1fr 44px;
    align-items: center;
    gap: 12px;
    font-size: 14px;
  }
  .topic {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .track {
    height: 8px;
    border-radius: 999px;
    background: var(--surface-raised);
    overflow: hidden;
  }
  .track.thick {
    height: 10px;
  }
  .fill {
    height: 100%;
    border-radius: 999px;
  }
  .fill.accent {
    background: var(--accent);
  }
  .mono {
    font-family: var(--font-mono);
    color: var(--text-soft);
  }
  .right {
    text-align: right;
  }
  .soft {
    color: var(--text-muted);
  }
  .results h2 {
    margin-bottom: 12px;
  }
  .table-wrap {
    overflow-x: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  table {
    width: 100%;
    min-width: 720px;
    border-collapse: collapse;
  }
  th {
    padding: 14px 20px;
    border-bottom: 1px solid var(--border);
    text-align: left;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  th.right {
    text-align: right;
  }
  tbody tr {
    border-bottom: 1px solid var(--divider);
  }
  tbody tr:last-child {
    border-bottom: 0;
  }
  td {
    height: 52px;
    padding: 0 20px;
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--link);
    font: inherit;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }
  .link:hover {
    color: var(--link-hover);
    text-decoration: underline;
  }
  .title {
    font-weight: 600;
  }
  .pill {
    display: inline-block;
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--warn-bg);
    color: var(--warn-text);
    font-size: 12px;
    font-weight: 600;
  }
  .pill.solved {
    background: var(--ok-bg);
    color: var(--ok-text);
  }
</style>
