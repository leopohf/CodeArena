<script lang="ts">
  import { DIFFICULTY_LABEL, type Difficulty } from '../lib/types'

  let { difficulty }: { difficulty: Difficulty } = $props()
</script>

<span class="badge {difficulty}">{DIFFICULTY_LABEL[difficulty]}</span>

<style>
  .badge {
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
