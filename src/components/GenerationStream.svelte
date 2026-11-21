<script lang="ts">
  import { tick } from 'svelte'

  let {
    stage,
    text,
    oncancel,
  }: { stage: string; text: string; oncancel: () => void } = $props()

  let box = $state<HTMLPreElement>()

  // Follow the stream.
  $effect(() => {
    void text
    tick().then(() => box?.scrollTo({ top: box.scrollHeight }))
  })
</script>

<div class="stream">
  <p class="stage" role="status">{stage}</p>
  <pre bind:this={box} aria-label="Respuesta de la IA">{text}</pre>
  <div class="actions">
    <button type="button" onclick={oncancel}>Cancelar</button>
  </div>
</div>

<style>
  .stream {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .stage {
    margin: 0;
    font-weight: 600;
  }
  pre {
    margin: 0;
    height: 280px;
    overflow: auto;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--terminal-bg);
    color: var(--text-soft);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
  button {
    min-height: 40px;
    padding: 0 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
</style>
