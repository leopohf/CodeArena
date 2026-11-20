<script lang="ts">
  import { clearShell, pickShell, setAppearance } from '../lib/api'
  import { applyAppearance } from '../lib/appearance'
  import type { AppErrorPayload, Config, MonoFont, ThemeChoice } from '../lib/types'

  let { config, onconfigchange }: { config: Config; onconfigchange: (config: Config) => void } =
    $props()

  let error = $state<string | null>(null)

  const THEMES: { id: ThemeChoice; label: string }[] = [
    { id: 'system', label: 'Sistema' },
    { id: 'dark', label: 'Oscuro' },
    { id: 'light', label: 'Claro' },
  ]
  const SIZES = Array.from({ length: 14 }, (_, i) => i + 11)

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  async function save(change: Partial<{ theme: ThemeChoice; monoFont: MonoFont; fontSize: number }>) {
    error = null
    const a = { ...config.appearance, ...change }
    // Shown at once; saved in the background.
    applyAppearance(a)
    try {
      onconfigchange(await setAppearance(a.theme, a.monoFont, a.fontSize))
    } catch (e) {
      error = message(e)
      applyAppearance(config.appearance)
    }
  }

  async function shell(action: () => Promise<Config | null>) {
    error = null
    try {
      const next = await action()
      if (next) onconfigchange(next)
    } catch (e) {
      error = message(e)
    }
  }
</script>

<h3>Apariencia</h3>
{#if error}
  <p class="error" role="alert">{error}</p>
{/if}

<fieldset>
  <legend>Tema</legend>
  <div class="choices">
    {#each THEMES as t (t.id)}
      <label class:checked={config.appearance.theme === t.id}>
        <input
          type="radio"
          name="theme"
          value={t.id}
          checked={config.appearance.theme === t.id}
          onchange={() => save({ theme: t.id })}
        />
        {t.label}
      </label>
    {/each}
  </div>
</fieldset>

<div class="row">
  <label class="field">
    <span>Fuente del código</span>
    <select
      value={config.appearance.monoFont}
      onchange={(e) => save({ monoFont: e.currentTarget.value as MonoFont })}
    >
      <option value="jetbrains">JetBrains Mono</option>
      <option value="system">Fuente monoespaciada del sistema</option>
    </select>
  </label>
  <label class="field">
    <span>Tamaño</span>
    <select
      value={config.appearance.fontSize}
      onchange={(e) => save({ fontSize: Number(e.currentTarget.value) })}
    >
      {#each SIZES as size (size)}
        <option value={size}>{size} px</option>
      {/each}
    </select>
  </label>
</div>
<p class="sample" aria-hidden="true">
  <code>{'const suma = (a: number, b: number) => a + b'}</code>
</p>

<div class="field">
  <span id="shell-label">Shell del terminal</span>
  <div class="shell">
    <code aria-labelledby="shell-label">{config.appearance.shell ?? 'El predeterminado de tu sistema'}</code>
    <button type="button" class="secondary" onclick={() => shell(pickShell)}>Elegir…</button>
    {#if config.appearance.shell}
      <button type="button" class="secondary" onclick={() => shell(clearShell)}>
        Usar el predeterminado
      </button>
    {/if}
  </div>
  <p class="hint">Se usa al abrir un terminal nuevo.</p>
</div>

<style>
  h3 {
    margin: 0 0 16px;
    font-size: 16px;
  }
  fieldset {
    margin: 0 0 24px;
    padding: 0;
    border: none;
  }
  legend,
  .field > span {
    display: block;
    margin-bottom: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-soft);
  }
  .choices {
    display: inline-flex;
    padding: 4px;
    gap: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .choices label {
    min-height: 34px;
    display: flex;
    align-items: center;
    padding: 0 14px;
    border-radius: 6px;
    color: var(--text-muted);
    font-weight: 500;
    cursor: pointer;
  }
  .choices label.checked {
    background: var(--selected);
    color: var(--text);
  }
  .choices label:has(input:focus-visible) {
    outline: 2px solid var(--accent);
  }
  .choices input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
  }
  .field {
    margin-bottom: 16px;
  }
  select {
    min-height: 40px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text);
    font: inherit;
  }
  .sample {
    margin: 0 0 24px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .sample code {
    font-family: var(--font-mono);
    font-size: var(--code-size, 14px);
  }
  .shell {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .shell code {
    flex: 1;
    min-width: 200px;
    padding: 9px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: 13px;
    overflow-wrap: anywhere;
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
  }
  .hint {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text-muted);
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
