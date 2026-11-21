<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { getConfig, pickExercisesFolder, setName } from '../lib/api'
  import type { AppErrorPayload, Config } from '../lib/types'
  import AppearanceSection from './AppearanceSection.svelte'
  import AiSection from './AiSection.svelte'
  import EnvironmentSection from './EnvironmentSection.svelte'

  export type SettingsSection = 'general' | 'appearance' | 'environment' | 'ai'

  let {
    section = 'general',
    onclose,
    onconfigchange,
  }: {
    section?: SettingsSection
    onclose: () => void
    onconfigchange: (config: Config) => void
  } = $props()

  // svelte-ignore state_referenced_locally
  let current = $state<SettingsSection>(section)
  let config = $state<Config | null>(null)
  let name = $state('')
  let error = $state<string | null>(null)
  let nameStatus = $state<string | null>(null)
  // A running install script must not lose its terminal.
  let busy = $state(false)
  let dialog = $state<HTMLDivElement>()

  const SECTIONS: { id: SettingsSection; label: string }[] = [
    { id: 'general', label: 'General' },
    { id: 'appearance', label: 'Apariencia' },
    { id: 'environment', label: 'Entorno' },
    { id: 'ai', label: 'IA' },
  ]

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  function apply(next: Config) {
    config = next
    name = next.name ?? ''
    onconfigchange(next)
  }

  async function changeFolder() {
    error = null
    try {
      const next = await pickExercisesFolder()
      if (next) apply(next)
    } catch (e) {
      error = message(e)
    }
  }

  async function saveName() {
    if (!config || name.trim() === (config.name ?? '')) return
    nameStatus = null
    try {
      apply(await setName(name))
      nameStatus = 'Guardado'
    } catch (e) {
      nameStatus = message(e)
    }
  }

  function close() {
    if (!busy) onclose()
  }

  function focusables(): HTMLElement[] {
    if (!dialog) return []
    return [
      ...dialog.querySelectorAll<HTMLElement>(
        'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    ].filter((el) => !el.closest('.xterm'))
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault()
      close()
      return
    }
    // Keep Tab inside the dialog; the terminal keeps its own Tab.
    if (e.key !== 'Tab' || (e.target as HTMLElement).closest('.xterm')) return
    const items = focusables()
    if (!items.length) return
    const first = items[0]
    const last = items[items.length - 1]
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault()
      last.focus()
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault()
      first.focus()
    }
  }

  onMount(() => {
    getConfig()
      .then((c) => {
        config = c
        name = c.name ?? ''
      })
      .catch((e) => (error = message(e)))
    void tick().then(() => focusables()[0]?.focus())
  })
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && close()}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    tabindex="-1"
    bind:this={dialog}
    {onkeydown}
  >
    <header>
      <h2 id="settings-title">Ajustes</h2>
      <button type="button" class="close" onclick={close} disabled={busy} aria-label="Cerrar ajustes">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <line x1="6" y1="6" x2="18" y2="18" /><line x1="18" y1="6" x2="6" y2="18" />
        </svg>
      </button>
    </header>

    <div class="body">
      <nav aria-label="Secciones de ajustes">
        {#each SECTIONS as s (s.id)}
          <button
            type="button"
            aria-current={current === s.id ? 'page' : undefined}
            disabled={busy && current !== s.id}
            onclick={() => (current = s.id)}
          >
            {s.label}
          </button>
        {/each}
      </nav>

      <section class="content">
        {#if current === 'general'}
          <h3>General</h3>
          {#if error}
            <p class="error" role="alert">{error}</p>
          {/if}
          <div class="field">
            <span class="label" id="folder-label">Carpeta de ejercicios</span>
            <div class="row">
              <code class="path" aria-labelledby="folder-label">{config?.exercisesFolder ?? '…'}</code>
              <button type="button" class="secondary" onclick={changeFolder}>Cambiar…</button>
            </div>
            <p class="hint">Cada ejercicio es una subcarpeta con su <code>exercise.yaml</code> y tus soluciones.</p>
          </div>
          <div class="field">
            <label class="label" for="student-name">Tu nombre</label>
            <input
              id="student-name"
              type="text"
              maxlength="60"
              autocomplete="name"
              bind:value={name}
              onblur={saveName}
              onkeydown={(e) => e.key === 'Enter' && saveName()}
              placeholder="Aparece en Mi progreso"
            />
            {#if nameStatus}
              <p class="hint" role="status">{nameStatus}</p>
            {/if}
          </div>
        {:else if current === 'appearance'}
          {#if config}
            <AppearanceSection {config} onconfigchange={apply} />
          {/if}
        {:else if current === 'environment'}
          <EnvironmentSection onbusy={(b) => (busy = b)} onconfigchange={apply} />
        {:else if config}
          <AiSection {config} onconfigchange={apply} />
        {/if}
      </section>
    </div>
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
    width: min(860px, 100%);
    height: min(620px, 100%);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 24px 64px rgb(0 0 0 / 0.45);
    overflow: hidden;
  }
  .dialog:focus {
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    margin: 0;
    font-size: 18px;
  }
  h3 {
    margin: 0 0 16px;
    font-size: 16px;
  }
  .close {
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--radius);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .close:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-raised);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  nav {
    width: 180px;
    flex: none;
    padding: 12px;
    border-right: 1px solid var(--border);
    background: var(--bg-sidebar);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  nav button {
    min-height: 40px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }
  nav button:hover:not(:disabled) {
    color: var(--text);
  }
  nav button[aria-current='page'] {
    background: var(--selected);
    color: var(--text);
    font-weight: 600;
  }
  nav button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .content {
    flex: 1;
    min-width: 0;
    padding: 20px 24px;
    overflow: auto;
  }
  .field {
    margin-bottom: 24px;
  }
  .label {
    display: block;
    margin-bottom: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-soft);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .path {
    flex: 1;
    min-width: 0;
    padding: 9px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  input {
    width: min(360px, 100%);
    min-height: 40px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text);
    font: inherit;
  }
  input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .secondary {
    min-height: 40px;
    padding: 0 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface-raised);
    color: var(--text);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .hint {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text-muted);
  }
  .hint code {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .error {
    margin: 0 0 16px;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--err-bg);
    color: var(--err-text);
    font-size: 14px;
  }
</style>
