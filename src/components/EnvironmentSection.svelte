<script lang="ts">
  import { onMount, tick } from 'svelte'
  import {
    clearToolPath,
    environmentInstallCommand,
    environmentStatus,
    getConfig,
    pickJavaHome,
    pickNode,
  } from '../lib/api'
  import { STATE_LABEL } from '../lib/environment'
  import type {
    AppErrorPayload,
    Config,
    EnvironmentStatus,
    EnvironmentTool,
    TerminalTarget,
    ToolStatus,
  } from '../lib/types'

  let {
    onbusy,
    onconfigchange,
  }: { onbusy: (busy: boolean) => void; onconfigchange: (config: Config) => void } = $props()

  type Tool = 'java' | 'node'

  let status = $state<EnvironmentStatus | null>(null)
  let config = $state<Config | null>(null)
  let checking = $state(false)
  let error = $state<string | null>(null)
  let confirm = $state<{ tool: EnvironmentTool; command: string } | null>(null)
  let terminal = $state<TerminalTarget | null>(null)
  let running = $state(false)
  let cancelButton = $state<HTMLButtonElement>()

  // Loaded only when a script runs: xterm stays out of this chunk.
  const loadTerminal = () => import('./Terminal.svelte')

  const TOOLS: { id: Tool; label: string }[] = [
    { id: 'java', label: 'Java (JDK)' },
    { id: 'node', label: 'Node.js' },
  ]

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  async function check() {
    checking = true
    error = null
    try {
      status = await environmentStatus()
    } catch (e) {
      error = message(e)
    } finally {
      checking = false
    }
  }

  const missing = $derived(
    status ? TOOLS.filter((t) => status![t.id].state !== 'ok').map((t) => t.id) : [],
  )

  async function askInstall() {
    const tool: EnvironmentTool = missing.length === 1 ? missing[0] : 'all'
    error = null
    try {
      confirm = { tool, command: await environmentInstallCommand(tool) }
      await tick()
      cancelButton?.focus()
    } catch (e) {
      error = message(e)
    }
  }

  function run(target: TerminalTarget) {
    confirm = null
    terminal = target
    running = true
    onbusy(true)
  }

  function finished() {
    running = false
    onbusy(false)
    void check()
  }

  function updated(next: Config | null) {
    if (!next) return
    config = next
    onconfigchange(next)
    void check()
  }

  async function pick(tool: Tool) {
    error = null
    try {
      updated(tool === 'java' ? await pickJavaHome() : await pickNode())
    } catch (e) {
      error = message(e)
    }
  }

  async function clear(tool: Tool) {
    error = null
    try {
      updated(await clearToolPath(tool))
    } catch (e) {
      error = message(e)
    }
  }

  function overridden(tool: Tool): string | undefined {
    return tool === 'java' ? config?.javaHome : config?.nodePath
  }

  function badge(s: ToolStatus): string {
    return s.state === 'ok' ? 'ok' : s.state === 'outdated' ? 'warn' : 'err'
  }

  onMount(() => {
    getConfig()
      .then((c) => (config = c))
      .catch(() => {})
    void check()
  })
</script>

<h3>Entorno</h3>
<p class="intro">
  CodeArena usa el JDK (Java 17 o superior) y Node.js (22.18 o superior) instalados en tu equipo
  para ejecutar tus soluciones.
</p>

{#if error}
  <p class="notice error" role="alert">{error}</p>
{/if}

<ul class="tools" aria-busy={checking}>
  {#each TOOLS as tool (tool.id)}
    {@const s = status?.[tool.id]}
    <li>
      <div class="tool-head">
        <span class="name">{tool.label}</span>
        {#if s}
          <span class="badge {badge(s)}">{STATE_LABEL[s.state]}</span>
          {#if s.version}<span class="version">{s.version}</span>{/if}
        {:else}
          <span class="muted">Comprobando…</span>
        {/if}
      </div>
      {#if s}
        {#if s.state !== 'ok'}<p class="message">{s.message}</p>{/if}
        {#if s.path}<code class="path">{s.path}</code>{/if}
      {/if}
      {#if tool.id === 'node'}
        <p class="note">
          Node ejecuta TypeScript sin compilarlo: no comprueba los tipos y no admite <code>enum</code> ni
          <code>namespace</code>.
        </p>
      {/if}
      <div class="tool-actions">
        <button type="button" class="link" onclick={() => pick(tool.id)} disabled={running}>
          {tool.id === 'java' ? 'Usar otro JDK…' : 'Usar otro Node.js…'}
        </button>
        {#if overridden(tool.id)}
          <button type="button" class="link" onclick={() => clear(tool.id)} disabled={running}>
            Quitar ruta elegida
          </button>
        {/if}
      </div>
    </li>
  {/each}
</ul>

<div class="actions">
  <button type="button" class="secondary" onclick={check} disabled={checking || running}>
    {checking ? 'Comprobando…' : 'Comprobar de nuevo'}
  </button>
  {#if missing.length}
    <button type="button" class="primary" onclick={askInstall} disabled={checking || running}>
      Instalar…
    </button>
  {/if}
  <button
    type="button"
    class="secondary"
    onclick={() => run({ kind: 'script', script: 'check', tool: 'all' })}
    disabled={running}
  >
    Ver comprobación en el terminal
  </button>
</div>

{#if confirm}
  <div
    class="confirm"
    role="alertdialog"
    aria-labelledby="install-title"
    aria-describedby="install-desc"
    tabindex="-1"
    onkeydown={(e) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        confirm = null
      }
    }}
  >
    <h4 id="install-title">¿Instalar lo que falta?</h4>
    <p id="install-desc">
      Se ejecutará este comando en un terminal. Si pide tu contraseña, escríbela allí.
    </p>
    <pre>{confirm.command}</pre>
    <div class="actions">
      <button type="button" class="secondary" bind:this={cancelButton} onclick={() => (confirm = null)}>
        Cancelar
      </button>
      <button
        type="button"
        class="primary"
        onclick={() => confirm && run({ kind: 'script', script: 'install', tool: confirm.tool })}
      >
        Ejecutar
      </button>
    </div>
  </div>
{/if}

{#if terminal}
  <div class="terminal">
    {#await loadTerminal() then { default: Terminal }}
      {#key terminal}
        <Terminal target={terminal} active={true} onexit={finished} />
      {/key}
    {:catch}
      <p class="notice error" role="alert">No se pudo cargar la terminal.</p>
    {/await}
  </div>
  {#if !running}
    <button type="button" class="link" onclick={() => (terminal = null)}>Cerrar terminal</button>
  {/if}
{/if}

<style>
  h4 {
    margin: 0 0 8px;
    font-size: 15px;
  }
  .intro {
    margin: 0 0 16px;
    font-size: 14px;
    color: var(--text-muted);
  }
  .tools {
    margin: 0 0 16px;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .tools li {
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .tool-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .name {
    font-weight: 600;
  }
  .badge {
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
  }
  .badge.ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }
  .badge.warn {
    background: var(--warn-bg);
    color: var(--warn-text);
  }
  .badge.err {
    background: var(--err-bg);
    color: var(--err-text);
  }
  .version {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--text-soft);
  }
  .muted {
    font-size: 13px;
    color: var(--text-muted);
  }
  .message {
    margin: 8px 0 0;
    font-size: 14px;
    color: var(--text-soft);
  }
  .path {
    display: block;
    margin-top: 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .note {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text-muted);
  }
  .note code {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .tool-actions {
    display: flex;
    gap: 16px;
    margin-top: 8px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  button {
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .primary,
  .secondary {
    min-height: 40px;
    padding: 0 14px;
    border-radius: var(--radius);
    font-weight: 500;
  }
  .primary {
    border: 1px solid var(--primary);
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 600;
  }
  .secondary {
    border: 1px solid var(--border-strong);
    background: var(--surface-raised);
    color: var(--text);
  }
  .link {
    padding: 4px 0;
    border: none;
    background: none;
    color: var(--link);
    font-size: 13px;
  }
  .link:hover:not(:disabled) {
    text-decoration: underline;
  }
  .confirm {
    margin-top: 16px;
    padding: 16px;
    border: 1px solid var(--warn);
    border-radius: var(--radius);
    background: var(--surface-raised);
  }
  .confirm p {
    margin: 0 0 10px;
    font-size: 14px;
    color: var(--text-soft);
  }
  .confirm pre {
    margin: 0 0 14px;
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--terminal-bg);
    font-family: var(--font-mono);
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .terminal {
    height: 320px;
    margin: 16px 0 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--terminal-bg);
  }
  .notice {
    margin: 0 0 16px;
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 14px;
  }
  .notice.error {
    background: var(--err-bg);
    color: var(--err-text);
  }
</style>
