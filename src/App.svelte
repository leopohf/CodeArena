<script lang="ts">
  import Sidebar from './components/Sidebar.svelte'
  import ExerciseList from './screens/ExerciseList.svelte'
</script>

<div class="app">
  <Sidebar />
  <ExerciseList />
</div>

<style>
  .app {
    display: flex;
    height: 100%;
  }
</style>
