<script lang="ts">
  import { onMount } from 'svelte'
  import { aiKeyDelete, aiKeySet, aiKeyStatus, aiTestConnection, setAiConfig } from '../lib/api'
  import { defaultBaseUrl, defaultModel, isPlainSuccess, modelError, parseTemperature, settingsFor } from '../lib/ai'
  import type { AiKeyStatus, AiProvider, AppErrorPayload, Config } from '../lib/types'

  let { config, onconfigchange }: { config: Config; onconfigchange: (config: Config) => void } =
    $props()

  // The form is a draft: it starts from the saved settings and is not re-synced.
  // svelte-ignore state_referenced_locally
  const initial = config.ai
  let provider = $state<AiProvider>(initial.provider)
  let model = $state(initial.model)
  let baseUrl = $state(initial.baseUrl)
  let temperature = $state(initial.temperature == null ? '' : String(initial.temperature))
  let apiKey = $state('')
  let keys = $state<AiKeyStatus>({ anthropic: false, openai: false })

  let saveMessage = $state<{ ok: boolean; text: string } | null>(null)
  let keyMessage = $state<{ ok: boolean; text: string } | null>(null)
  let testMessage = $state<{ ok: boolean; text: string } | null>(null)
  let testing = $state(false)

  const compatible = $derived(provider === 'openai')
  const hasKey = $derived(keys[provider])

  function message(e: unknown): string {
    return (e as AppErrorPayload)?.message ?? String(e)
  }

  function clearMessages() {
    saveMessage = keyMessage = testMessage = null
  }

  function changeProvider(next: AiProvider) {
    provider = next
    const saved = config.ai
    const s = saved.provider === next ? saved : settingsFor(next)
    model = s.model
    baseUrl = s.baseUrl
    temperature = s.temperature == null ? '' : String(s.temperature)
    apiKey = ''
    clearMessages()
  }

  function resetDefaults() {
    baseUrl = defaultBaseUrl(provider)
    model = defaultModel(provider)
    temperature = ''
    saveMessage = null
  }

  /** Validates what the backend cannot show nicely, then saves. Returns success. */
  async function save(): Promise<boolean> {
    if (compatible) {
      const err = modelError(model)
      if (err) {
        saveMessage = { ok: false, text: err }
        return false
      }
    }
    const t = compatible ? parseTemperature(temperature) : null
    if (t === undefined) {
      saveMessage = { ok: false, text: 'La temperatura debe ser un número.' }
      return false
    }
    try {
      onconfigchange(await setAiConfig({ provider, model: model.trim(), baseUrl: baseUrl.trim(), temperature: t }))
      saveMessage = { ok: true, text: 'Guardado' }
      return true
    } catch (e) {
      saveMessage = { ok: false, text: message(e) }
      return false
    }
  }

  async function saveSettings() {
    saveMessage = testMessage = null
    await save()
  }

  async function refreshKeys() {
    try {
      keys = await aiKeyStatus()
    } catch (e) {
      keyMessage = { ok: false, text: message(e) }
    }
  }

  async function saveKey() {
    const key = apiKey
    apiKey = '' // gone from the field as soon as it is sent
    keyMessage = testMessage = null
    try {
      await aiKeySet(provider, key)
      keyMessage = { ok: true, text: 'Clave guardada' }
    } catch (e) {
      keyMessage = { ok: false, text: message(e) }
    }
    await refreshKeys()
  }

  async function deleteKey() {
    keyMessage = testMessage = null
    try {
      await aiKeyDelete(provider)
      keyMessage = { ok: true, text: 'Clave borrada' }
    } catch (e) {
      keyMessage = { ok: false, text: message(e) }
    }
    await refreshKeys()
  }

  async function test() {
    testMessage = null
    testing = true
    try {
      // Tests the saved settings, so unsaved edits are saved first.
      if (!(await save())) return
      testMessage = { ok: true, text: await aiTestConnection() }
    } catch (e) {
      testMessage = { ok: false, text: message(e) }
    } finally {
      testing = false
    }
  }

  onMount(() => {
    void refreshKeys()
  })
</script>

<h3>IA</h3>
<p class="intro">
  Para usar la IA conecta tu propio proveedor. La clave se guarda en el llavero del sistema y solo
  se usa desde este equipo.
</p>

<div class="field">
  <label class="label" for="ai-provider">Proveedor</label>
  <select
    id="ai-provider"
    value={provider}
    onchange={(e) => changeProvider(e.currentTarget.value as AiProvider)}
  >
    <option value="anthropic">Anthropic</option>
    <option value="openai">Compatible con OpenAI (Ollama, LM Studio…)</option>
  </select>
</div>

<div class="field">
  <label class="label" for="ai-model">Modelo</label>
  <input
    id="ai-model"
    type="text"
    autocomplete="off"
    spellcheck="false"
    bind:value={model}
    placeholder={compatible ? 'Nombre del modelo' : defaultModel(provider)}
    oninput={() => (saveMessage = null)}
  />
</div>

<div class="field">
  <label class="label" for="ai-url">Dirección del servidor</label>
  <div class="row">
    <input
      id="ai-url"
      type="text"
      autocomplete="off"
      spellcheck="false"
      bind:value={baseUrl}
      placeholder={defaultBaseUrl(provider)}
      oninput={() => (saveMessage = null)}
    />
    <button type="button" class="secondary" onclick={resetDefaults}>Restablecer</button>
  </div>
  <p class="hint">La clave se envía a este servidor.</p>
</div>

{#if compatible}
  <div class="field">
    <label class="label" for="ai-temp">Temperatura</label>
    <input
      id="ai-temp"
      type="text"
      inputmode="decimal"
      autocomplete="off"
      bind:value={temperature}
      placeholder="Vacío = la del proveedor"
      oninput={() => (saveMessage = null)}
    />
  </div>
{/if}

<div class="actions">
  <button type="button" class="primary" onclick={saveSettings} disabled={testing}>Guardar</button>
  <button type="button" class="secondary" onclick={test} disabled={testing}>
    {testing ? 'Probando…' : 'Probar conexión'}
  </button>
</div>
{#if saveMessage}
  <p class="status" class:err={!saveMessage.ok} role={saveMessage.ok ? 'status' : 'alert'}>
    {saveMessage.text}
  </p>
{/if}
{#if testMessage}
  <p class="status" class:err={!testMessage.ok} role={testMessage.ok ? 'status' : 'alert'}>
    {testMessage.ok && isPlainSuccess(testMessage.text) ? '✓ ' : ''}{testMessage.text}
  </p>
{/if}

<div class="field key">
  <label class="label" for="ai-key">Clave de API</label>
  <p class="state" class:ok={hasKey}>{hasKey ? 'Configurada' : 'Sin configurar'}</p>
  <div class="row">
    <input
      id="ai-key"
      type="password"
      autocomplete="off"
      spellcheck="false"
      bind:value={apiKey}
      placeholder={hasKey ? 'Escribe una nueva para reemplazarla' : 'Pega tu clave'}
    />
    <button type="button" class="secondary" onclick={saveKey} disabled={!apiKey.trim()}>
      Guardar clave
    </button>
    <button type="button" class="secondary" onclick={deleteKey} disabled={!hasKey}>
      Borrar clave
    </button>
  </div>
  {#if keyMessage}
    <p class="status" class:err={!keyMessage.ok} role={keyMessage.ok ? 'status' : 'alert'}>
      {keyMessage.text}
    </p>
  {/if}
</div>

<style>
  .intro {
    margin: 0 0 20px;
    font-size: 14px;
    color: var(--text-muted);
  }
  .field {
    margin-bottom: 20px;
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
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  input,
  select {
    width: min(360px, 100%);
    min-height: 40px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg);
    color: var(--text);
    font: inherit;
  }
  input:focus,
  select:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 8px;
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
    white-space: nowrap;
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
  .hint {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--text-muted, var(--text));
  }
  .status {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text);
  }
  .status.err {
    color: var(--err-text);
  }
  .key {
    margin-top: 24px;
    padding-top: 20px;
    border-top: 1px solid var(--border);
  }
  .state {
    margin: 0 0 10px;
    font-size: 13px;
    color: var(--text-muted);
  }
  .state.ok {
    color: var(--ok-text);
  }
</style>
