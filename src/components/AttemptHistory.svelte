<script lang="ts">
  import { attemptAction as action, attemptState, formatAttemptDate, type AttemptState } from '../lib/history'
  import { STATUS_LABEL, formatMs } from '../lib/results'
  import { formatClock } from '../lib/timed'
  import { LANGUAGE_LABEL, type Attempt, type Language } from '../lib/types'

  let {
    attempts,
    error,
    language,
    onview,
    onrestore,
  }: {
    attempts: Attempt[] | null
    error: string | null
    language: Language
    onview: (a: Attempt) => void
    onrestore: (a: Attempt) => void
  } = $props()

  // The student's pick; null follows the newest attempt, also after a new run.
  let picked = $state<number | null>(null)
  $effect(() => {
    void attempts?.[0]?.number
    picked = null
  })
  const sel = $derived(attempts?.find((a) => a.number === picked) ?? attempts?.[0])

  const pill: Record<AttemptState, string> = { Error: 'err', Superado: 'ok', Parcial: 'warn', Fallido: 'err' }
  const limitLabel = (a: Attempt) => `${Math.round((a.timeLimitSec ?? 0) / 60)}m`

  function clock(a: Attempt): string {
    if (a.timeUsedSec === null || a.timeLimitSec === null) return 'Intento sin límite de tiempo'
    const used = formatClock(a.timeUsedSec)
    const of = `${used} de ${formatClock(a.timeLimitSec)} (con tiempo límite)`
    return attemptState(a) === 'Superado' ? `Resuelto en ${of}` : `Tiempo empleado hasta esta ejecución: ${of}`
  }
</script>

{#if error}
  <p class="empty error" role="alert">No se pudo cargar el historial: {error}</p>
{:else if !attempts}
  <p class="empty">Cargando historial…</p>
{:else if !sel}
  <p class="empty">Todavía no hay ejecuciones de este ejercicio.</p>
{:else}
  <div class="history">
    <div class="list">
      <div class="row head" aria-hidden="true">
        <span>#</span><span>Fecha</span><span>Acción</span><span>Casos</span><span>Puntos</span><span>Tiempo</span><span>Resultado</span>
      </div>
      <ul aria-label="Historial de ejecuciones">
        {#each attempts as a (a.number)}
          {@const state = attemptState(a)}
          <li>
            <button type="button" class="row" class:picked={a === sel} aria-pressed={a === sel} onclick={() => (picked = a.number)}>
              <span class="mono muted">#{a.number}</span>
              <span>{formatAttemptDate(a.date)}</span>
              <span>{action(a)}</span>
              <span class="mono">{a.passed}/{a.total}</span>
              <span class="mono strong">{a.score}</span>
              {#if a.timeUsedSec !== null}
                <span class="mono timed">{formatClock(a.timeUsedSec)} / {limitLabel(a)}</span>
              {:else}
                <span class="muted small">Sin límite</span>
              {/if}
              <span><span class="pill {pill[state]}">{state}</span></span>
            </button>
          </li>
        {/each}
      </ul>
    </div>
    <div class="detail" aria-live="polite">
      <div class="title">
        <h3>Ejecución #{sel.number} · {action(sel)}</h3>
        <span class="muted small">{formatAttemptDate(sel.date)} · {LANGUAGE_LABEL[sel.language]} · {formatMs(sel.durationMs)}</span>
      </div>
      <div class="score">
        <span class="big">{sel.score}<span class="of"> / 100</span></span>
        <span class="pill {pill[attemptState(sel)]}">{attemptState(sel)}</span>
      </div>
      <p class="clock" class:timed={sel.timeUsedSec !== null}>{clock(sel)}</p>
      <ul class="chips" aria-label="Resultado por caso">
        {#each sel.cases as c (c.number)}
          <li
            class:ok={c.status === 'passed'}
            class:idle={c.status === 'not_run'}
            aria-label="Caso {c.number}: {STATUS_LABEL[c.status].toLowerCase()}"
          >
            {c.number}
          </li>
        {/each}
      </ul>
      {#if sel.note}
        <p class="note mono">{sel.note}</p>
      {/if}
      {#if sel.language !== language}
        <p class="muted small">Esta ejecución es de {LANGUAGE_LABEL[sel.language]}: cambia el lenguaje del editor para restaurarla.</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn" onclick={() => onview(sel)}>Ver código de esta ejecución</button>
        <button type="button" class="btn" disabled={sel.language !== language} onclick={() => onrestore(sel)}>
          Restaurar en el editor
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .empty {
    margin: 16px 24px;
    color: var(--text-muted);
  }
  .empty.error {
    padding: 12px 16px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .history {
    height: 100%;
    display: flex;
    flex-wrap: wrap;
    overflow: auto;
  }
  /* Each column scrolls on its own: a long list must not push the detail away. */
  .list,
  .detail {
    max-height: 100%;
  }
  .list {
    flex: 999 1 560px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .list ul {
    padding: 0 8px 8px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row {
    width: 100%;
    min-height: 44px;
    display: grid;
    grid-template-columns: 44px 96px 80px 52px 52px 104px minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }
  .row.picked {
    background: var(--selected);
    border-color: var(--brand-border);
  }
  .head {
    min-height: 32px;
    padding: 0 16px;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .muted {
    color: var(--text-muted);
  }
  .small {
    font-size: 12px;
  }
  .strong {
    font-weight: 600;
  }
  .timed {
    color: var(--warn-text);
  }
  .pill {
    display: inline-block;
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
  }
  .pill.ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }
  .pill.warn {
    background: var(--warn-bg);
    color: var(--warn-text);
  }
  .pill.err {
    background: var(--err-bg);
    color: var(--err-text);
  }
  .detail {
    flex: 1 1 380px;
    box-sizing: border-box;
    padding: 16px 20px 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow-y: auto;
  }
  .title {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  h3 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }
  .score {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .big {
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .of {
    font-size: 14px;
    color: var(--text-muted);
    font-weight: 500;
  }
  .clock {
    margin: 0;
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text-muted);
    font-size: 13px;
  }
  .clock.timed {
    background: var(--warn-bg);
    border-color: transparent;
    color: var(--warn-text);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips li {
    width: 32px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    background: var(--err-bg);
    color: var(--err-text);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
  }
  .chips li.ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }
  .chips li.idle {
    background: var(--surface-raised);
    color: var(--text-muted);
  }
  .note {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text-soft);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
  }
  /* Always in view: at the default panel height the detail has to scroll. */
  .actions {
    position: sticky;
    bottom: 0;
    margin-top: auto;
    padding: 8px 0 12px;
    display: flex;
    gap: 8px;
    background: var(--bg-sidebar);
  }
  .btn {
    min-height: 44px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
