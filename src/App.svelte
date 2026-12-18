<script lang="ts">
  import { onMount } from 'svelte'
  import { followSystemTheme } from './lib/appearance'
  import type { Config } from './lib/types'
  import Sidebar from './components/Sidebar.svelte'
  import type { SettingsSection } from './components/SettingsModal.svelte'
  import { environmentStatus } from './lib/api'
  import { bannerMessage } from './lib/environment'
  import { actionFor, shortcutContext } from './lib/shortcuts'
  import ExerciseList from './screens/ExerciseList.svelte'
  import ProgressScreen from './screens/ProgressScreen.svelte'

  type View = { name: 'list' } | { name: 'progress' } | { name: 'exercise'; id: string; minutes?: number | null } | { name: 'generate' }

  let { initialConfig }: { initialConfig: Config | null } = $props()
  // svelte-ignore state_referenced_locally
  let config = $state<Config | null>(initialConfig)

  let view = $state<View>({ name: 'list' })
  let settings = $state<SettingsSection | null>(null)
  // Bumped when the exercises folder changes, to load the list again.
  let listVersion = $state(0)
  // Bumped when Settings closes, so the AI screens check the provider again.
  let settingsClosed = $state(0)
  let banner = $state<string | null>(null)
  let bannerDismissed = $state(false)

  // Loaded on demand: the modal is not needed for the first paint.
  const loadSettings = () => import('./components/SettingsModal.svelte')

  function checkEnvironment() {
    environmentStatus()
      .then((s) => (banner = bannerMessage(s)))
      .catch(() => {})
  }

  function closeSettings() {
    settings = null
    settingsClosed += 1
    checkEnvironment()
  }

  // After the first paint: detection can take seconds (login shell).
  onMount(checkEnvironment)
  onMount(() => followSystemTheme())

  // Settings open from the screens that show the sidebar.
  function onKeydown(event: KeyboardEvent) {
    if (view.name === 'exercise' || settings) return
    if (actionFor(event, shortcutContext(event)) !== 'settings') return
    event.preventDefault()
    settings = 'general'
  }

  function configChanged(next: Config) {
    if (next.exercisesFolder !== config?.exercisesFolder) listVersion += 1
    config = next
  }

  // Loaded on demand: CodeMirror, marked and DOMPurify stay out of the startup bundle.
  const loadExerciseScreen = () => import('./screens/ExerciseScreen.svelte')
  const loadGenerateScreen = () => import('./screens/GenerateExerciseScreen.svelte')
</script>

<svelte:window onkeydown={onKeydown} />

<div class="app">
  {#if view.name === 'list' || view.name === 'progress'}
    <Sidebar
      current={view.name}
      onnavigate={(to) => (view = { name: to })}
      onsettings={() => (settings = 'general')}
    />
    {#if view.name === 'list'}
      {#key listVersion}
        <ExerciseList
          onopen={(id, minutes) => (view = { name: 'exercise', id, minutes })}
          banner={bannerDismissed ? null : banner}
          ongenerate={() => (view = { name: 'generate' })}
          onconfigure={() => (settings = 'environment')}
          ondismiss={() => (bannerDismissed = true)}
        />
      {/key}
    {:else}
      <ProgressScreen onopen={(id) => (view = { name: 'exercise', id })} />
    {/if}
  {:else if view.name === 'generate'}
    {#await loadGenerateScreen() then { default: GenerateExerciseScreen }}
      <GenerateExerciseScreen
        onback={() => (view = { name: 'list' })}
        onopen={(id) => (view = { name: 'exercise', id })}
        onsettings={() => (settings = 'ai')}
        refresh={settingsClosed}
      />
    {:catch}
      <div class="load-error" role="alert">
        <p>No se pudo cargar la pantalla de generación.</p>
        <button type="button" onclick={() => (view = { name: 'list' })}>Volver a Ejercicios</button>
      </div>
    {/await}
  {:else}
    {#await loadExerciseScreen() then { default: ExerciseScreen }}
      {#key view.id}
        <ExerciseScreen
          id={view.id}
          minutes={view.minutes ?? null}
          onback={() => (view = { name: 'list' })}
          onsettings={() => (settings = 'ai')}
          refresh={settingsClosed}
        />
      {/key}
    {:catch}
      <div class="load-error" role="alert">
        <p>No se pudo cargar la pantalla del ejercicio.</p>
        <button type="button" onclick={() => (view = { name: 'list' })}>Volver a Ejercicios</button>
      </div>
    {/await}
  {/if}
</div>

{#if settings}
  {#await loadSettings() then { default: SettingsModal }}
    <SettingsModal
      section={settings}
      onclose={closeSettings}
      onconfigchange={configChanged}
    />
  {/await}
{/if}

<style>
  .app {
    display: flex;
    height: 100%;
  }
  .load-error {
    margin: 24px;
    padding: 20px;
    display: flex;
    align-items: center;
    gap: 16px;
    border-radius: var(--radius-lg);
    background: var(--err-bg);
    color: var(--err-text);
  }
  .load-error p {
    margin: 0;
  }
  .load-error button {
    min-height: 40px;
    padding: 0 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
</style>
