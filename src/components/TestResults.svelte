<script lang="ts">
  import { STATUS_LABEL, errorTitle, summary } from '../lib/results'
  import type { CaseResult, CaseStatus, RunReport } from '../lib/types'

  let {
    report,
    running,
    error,
    numCases = null,
    ongenerate,
  }: {
    report: RunReport | null
    running: boolean
    error: string | null
    /** Cases in the exercise, when known. */
    numCases?: number | null
    ongenerate?: () => void
  } = $props()

  const STATUS_ICON: Partial<Record<CaseStatus, string>> = {
    passed: '✓',
    failed: '✕',
  }

  const announcement = $derived(
    running
      ? 'Ejecutando…'
      : error
        ? error
        : report?.outcome === 'compile_error'
          ? errorTitle(report)
          : report
            ? summary(report)
            : '',
  )

  function segment(c: CaseResult): string {
    if (c.status === 'passed') return 'ok'
    if (c.status === 'not_run') return 'idle'
    return 'bad'
  }
</script>

<!-- Always present, so screen readers announce each change; the table is
     read on demand instead of being announced in full. -->
<p class="visually-hidden" aria-live="polite">{announcement}</p>

<div class="content">
  {#if ongenerate}
    {#if numCases === 0}
      <div class="empty-cases">
        <p>Este ejercicio todavía no tiene casos de prueba.</p>
        <button type="button" class="generate-main" onclick={ongenerate}>Generar casos con IA</button>
      </div>
    {:else}
      <div class="generate-bar">
        <button type="button" class="generate-small" onclick={ongenerate}>Generar casos con IA</button>
      </div>
    {/if}
  {/if}
  {#if running}
    <p class="message">Ejecutando…</p>
  {:else if error}
    <p class="message error" role="alert">{error}</p>
  {:else if !report}
    <p class="message">Pulsa Ejecutar para probar tu solución con los casos visibles.</p>
  {:else if report.outcome === 'compile_error'}
    <div class="compile">
      <h3 class="error-title">{errorTitle(report)}</h3>
      <pre class="mono-block">{report.compileOutput ?? ''}</pre>
    </div>
  {:else}
    {#if report.progressError}
      <p class="revealed" role="alert">{report.progressError}</p>
    {/if}
    {#if report.revealed}
      <p class="revealed" role="status">
        Se muestran los casos ocultos porque llevas 5 envíos fallidos en este ejercicio.
      </p>
    {/if}
    <div class="results">
      <div class="score">
        {#if report.mode === 'submit'}
          <span class="label">Puntuación</span>
          <p class="big">{report.score ?? 0}<span class="of"> / 100</span></p>
        {:else}
          <span class="label">Casos visibles</span>
          <p class="big">{report.passed}<span class="of"> / {report.total}</span></p>
        {/if}
        <div class="segments" aria-hidden="true">
          {#each report.cases as c (c.number)}
            <span class={segment(c)}></span>
          {/each}
        </div>
        <p class="summary">{summary(report)}</p>
      </div>

      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Caso</th>
              <th scope="col">Entrada</th>
              <th scope="col">Esperado</th>
              <th scope="col">Obtenido</th>
              <th scope="col">Resultado</th>
            </tr>
          </thead>
          <tbody>
            {#each report.cases as c (c.number)}
              <tr class:has-message={!!c.message}>
                <td class="mono">{c.number}</td>
                {#if c.hidden && !report.revealed}
                  <td class="hidden-case">Caso oculto</td>
                  <td class="mono faint">—</td>
                  <td class="mono faint">—</td>
                {:else}
                  <td class="mono">{c.input ?? '—'}</td>
                  <td class="mono">{c.expected ?? '—'}</td>
                  <td class="mono">{c.actual ?? '—'}</td>
                {/if}
                <td class="status {c.status}">
                  {#if STATUS_ICON[c.status]}<span class="icon" aria-hidden="true">{STATUS_ICON[c.status]}</span>{/if}{STATUS_LABEL[c.status]}
                </td>
              </tr>
              {#if c.message}
                <tr class="message-row">
                  <td></td>
                  <td colspan="4" class="mono case-message">{c.message}</td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
    </div>

    {#if report.output}
      <div class="output">
        <h3 class="label">
          Salida del programa{#if report.outputTruncated}<span class="truncated"> (recortada)</span>{/if}
        </h3>
        <pre class="mono-block">{report.output}</pre>
      </div>
    {/if}
  {/if}
</div>

<style>
  .generate-bar {
    display: flex;
    justify-content: flex-end;
    padding: 8px 24px 0;
  }
  .generate-small {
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
  .empty-cases {
    display: flex;
    align-items: center;
    gap: 16px;
    margin: 16px 24px 0;
    padding: 12px 16px;
    border-radius: var(--radius);
    background: var(--warn-bg);
    color: var(--warn-text);
    font-size: 14px;
  }
  .empty-cases p {
    flex: 1;
    margin: 0;
  }
  .generate-main {
    min-height: 40px;
    padding: 0 16px;
    border: 0;
    border-radius: var(--radius);
    background: var(--primary);
    color: var(--on-primary);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .content {
    height: 100%;
    overflow: auto;
  }
  .message {
    margin: 0;
    padding: 20px 24px;
    color: var(--text-muted);
    font-size: 14px;
  }
  .message.error {
    margin: 16px 24px;
    padding: 12px 16px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .revealed {
    margin: 16px 24px 0;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--warn-bg);
    color: var(--warn-text);
    font-size: 14px;
  }
  .compile,
  .output {
    padding: 16px 24px;
  }
  .error-title {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--err-text);
  }
  .mono-block {
    margin: 0;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--terminal-bg);
    color: var(--text-soft);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .results {
    display: flex;
    flex-wrap: wrap;
  }
  .score {
    flex: 0 0 240px;
    padding: 20px 24px;
    border-right: 1px solid var(--border);
  }
  .label {
    display: block;
    margin: 0 0 6px;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .output .label {
    margin-bottom: 10px;
  }
  .truncated {
    text-transform: none;
    letter-spacing: normal;
    font-weight: 400;
    color: var(--text-faint);
  }
  .big {
    margin: 0 0 12px;
    font-size: 44px;
    font-weight: 700;
    line-height: 1.1;
    color: var(--text);
  }
  .of {
    font-size: 16px;
    font-weight: 500;
    color: var(--text-muted);
  }
  .segments {
    display: flex;
    gap: 4px;
    margin-bottom: 12px;
  }
  .segments span {
    flex: 1;
    height: 8px;
    border-radius: 2px;
  }
  .segments .ok {
    background: var(--ok);
  }
  .segments .bad {
    background: var(--err);
  }
  .segments .idle {
    background: var(--text-faint);
  }
  .summary {
    margin: 0;
    font-size: 14px;
    color: var(--text-soft);
    /* "3 de 3 casos superados · 1,6 s" reads badly when the time wraps alone. */
    white-space: nowrap;
  }
  .icon {
    margin-right: 6px;
  }
  .table-wrap {
    flex: 1 1 420px;
    min-width: 0;
    overflow-x: auto;
    padding: 8px 24px 16px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    height: 34px;
    text-align: left;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    padding: 0 12px 0 0;
  }
  td {
    height: 34px;
    padding: 0 12px 0 0;
    border-top: 1px solid var(--divider);
    color: var(--text-soft);
    vertical-align: middle;
  }
  .mono {
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }
  .faint,
  .hidden-case {
    color: var(--text-faint);
  }
  .hidden-case {
    font-style: italic;
  }
  .status {
    font-weight: 600;
    white-space: nowrap;
  }
  .status.passed {
    color: var(--ok);
  }
  .status.failed {
    color: var(--err);
  }
  .status.error {
    color: var(--err-text);
  }
  .status.timeout {
    color: var(--warn-text);
  }
  .status.not_run {
    color: var(--text-faint);
  }
  .message-row td {
    height: auto;
    border-top: none;
    padding-bottom: 8px;
  }
  .case-message {
    font-size: 12px;
    color: var(--text-muted);
    white-space: pre-wrap;
  }
</style>
