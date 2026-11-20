<script lang="ts">
  import Sidebar from './components/Sidebar.svelte'
  import ExerciseList from './screens/ExerciseList.svelte'
  import ProgressScreen from './screens/ProgressScreen.svelte'

  type View = { name: 'list' } | { name: 'progress' } | { name: 'exercise'; id: string }

  let view = $state<View>({ name: 'list' })

  // Loaded on demand: CodeMirror, marked and DOMPurify stay out of the startup bundle.
  const loadExerciseScreen = () => import('./screens/ExerciseScreen.svelte')
</script>

<div class="app">
  {#if view.name === 'list' || view.name === 'progress'}
    <Sidebar current={view.name} onnavigate={(to) => (view = { name: to })} />
    {#if view.name === 'list'}
      <ExerciseList onopen={(id) => (view = { name: 'exercise', id })} />
    {:else}
      <ProgressScreen onopen={(id) => (view = { name: 'exercise', id })} />
    {/if}
  {:else}
    {#await loadExerciseScreen() then { default: ExerciseScreen }}
      {#key view.id}
        <ExerciseScreen id={view.id} onback={() => (view = { name: 'list' })} />
      {/key}
    {:catch}
      <div class="load-error" role="alert">
        <p>No se pudo cargar la pantalla del ejercicio.</p>
        <button type="button" onclick={() => (view = { name: 'list' })}>Volver a Ejercicios</button>
      </div>
    {/await}
  {/if}
</div>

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
