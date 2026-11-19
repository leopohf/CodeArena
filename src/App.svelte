<script lang="ts">
  import Sidebar from './components/Sidebar.svelte'
  import ExerciseList from './screens/ExerciseList.svelte'

  type View = { name: 'list' } | { name: 'exercise'; id: string }

  let view = $state<View>({ name: 'list' })

  // Loaded on demand: CodeMirror, marked and DOMPurify stay out of the startup bundle.
  const loadExerciseScreen = () => import('./screens/ExerciseScreen.svelte')
</script>

<div class="app">
  {#if view.name === 'list'}
    <Sidebar />
    <ExerciseList onopen={(id) => (view = { name: 'exercise', id })} />
  {:else}
    {#await loadExerciseScreen() then { default: ExerciseScreen }}
      {#key view.id}
        <ExerciseScreen id={view.id} onback={() => (view = { name: 'list' })} />
      {/key}
    {/await}
  {/if}
</div>

<style>
  .app {
    display: flex;
    height: 100%;
  }
</style>
