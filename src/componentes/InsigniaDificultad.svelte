<script lang="ts">
  import { ETIQUETA_DIFICULTAD, type Dificultad } from '../lib/tipos'

  let { dificultad }: { dificultad: Dificultad } = $props()
</script>

<span class="insignia {dificultad}">{ETIQUETA_DIFICULTAD[dificultad]}</span>

<style>
  .insignia {
    display: inline-block;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
  }
  .easy {
    background: var(--ok-bg);
    color: var(--ok-text);
  }
  .medium {
    background: var(--warn-bg);
    color: var(--warn-text);
  }
  .hard {
    background: var(--err-bg);
    color: var(--err-text);
  }
</style>
