<script lang="ts">
  import BarraLateral from './componentes/BarraLateral.svelte'
  import Listado from './pantallas/Listado.svelte'
</script>

<div class="app">
  <BarraLateral />
  <Listado />
</div>

<style>
  .app {
    display: flex;
    height: 100%;
  }
</style>
