<script lang="ts">
  import { STATUS_LABEL, summary } from '../lib/results'
  import type { CaseResult, CaseStatus, RunReport } from '../lib/types'

  let {
    report,
    running,
    error,
  }: { report: RunReport | null; running: boolean; error: string | null } = $props()

  const STATUS_ICON: Partial<Record<CaseStatus, string>> = {
    passed: '✓',
    failed: '✕',
  }

  function segment(c: CaseResult): string {
    if (c.status === 'passed') return 'ok'
    if (c.status === 'not_run') return 'idle'
    return 'bad'
  }
</script>

<section class="panel" aria-label="Panel de resultados">
  <div class="toolbar">
    <button type="button" class="tab active" aria-pressed="true">Casos de prueba</button>
  </div>

  <div class="content" aria-live="polite">
    {#if running}
      <p class="message">Ejecutando…</p>
    {:else if error}
      <p class="message error" role="alert">{error}</p>
    {:else if !report}
      <p class="message">Pulsa Ejecutar para probar tu solución con los casos visibles.</p>
    {:else if report.outcome === 'compile_error'}
      <div class="compile">
        <h3 class="error-title">No compila</h3>
        <pre class="mono-block">{report.compileOutput ?? ''}</pre>
      </div>
    {:else}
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
                  {#if c.hidden}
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
</section>

<style>
  .panel {
    height: 264px;
    flex: 0 0 264px;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border);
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
  .content {
    flex: 1;
    min-height: 0;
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
