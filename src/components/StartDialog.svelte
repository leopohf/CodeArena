<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { minuteOptions } from '../lib/timed'
  import type { ExerciseSummary } from '../lib/types'
  import DifficultyBadge from './DifficultyBadge.svelte'

  let {
    exercise,
    onstart,
    oncancel,
  }: {
    exercise: ExerciseSummary & { maxMinutes: number }
    /** `null` minutes: no time limit. */
    onstart: (minutes: number | null) => void
    oncancel: () => void
  } = $props()

  let timed = $state(false)
  // svelte-ignore state_referenced_locally
  let minutes = $state(exercise.maxMinutes)
  let dialog = $state<HTMLDivElement>()
  const options = $derived(minuteOptions(exercise.maxMinutes))

  function focusables(): HTMLElement[] {
    if (!dialog) return []
    return [...dialog.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled])')].filter(
      // Only the checked radio is in the Tab order.
      (el) => !(el instanceof HTMLInputElement && el.type === 'radio' && !el.checked),
    )
  }

  // Same keyboard handling as SettingsModal: Escape closes, Tab stays inside.
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
      return
    }
    if (e.key !== 'Tab') return
    const items = focusables()
    if (!items.length) return
    const first = items[0]
    const last = items[items.length - 1]
    // The dialog itself takes focus when its background is clicked.
    if (e.shiftKey && (document.activeElement === first || document.activeElement === dialog)) {
      e.preventDefault()
      last.focus()
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault()
      first.focus()
    }
  }

  onMount(() => void tick().then(() => dialog?.querySelector<HTMLElement>('input:checked')?.focus()))
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && oncancel()}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="start-title"
    tabindex="-1"
    bind:this={dialog}
    {onkeydown}
  >
    <header>
      <div class="heading">
        <span class="eyebrow">Comenzar ejercicio</span>
        <h2 id="start-title">{exercise.title}</h2>
        <div class="meta">
          {#if exercise.difficulty}<DifficultyBadge difficulty={exercise.difficulty} />{/if}
          <span>{exercise.topic}</span>
        </div>
      </div>
      <button type="button" class="close" onclick={oncancel} aria-label="Cerrar">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <line x1="6" y1="6" x2="18" y2="18" /><line x1="18" y1="6" x2="6" y2="18" />
        </svg>
      </button>
    </header>

    <fieldset>
      <legend>¿Cómo quieres resolverlo?</legend>
      <label class="card" class:on={!timed}>
        <input type="radio" name="mode" value="free" checked={!timed} onchange={() => (timed = false)} />
        <span class="text">
          <span class="label">Sin límite de tiempo</span>
          <span class="hint">Practica a tu ritmo.</span>
        </span>
      </label>
      <label class="card" class:on={timed}>
        <input type="radio" name="mode" value="timed" checked={timed} onchange={() => (timed = true)} />
        <span class="text">
          <span class="label">Con tiempo límite</span>
          <span class="hint">Pon a prueba tu velocidad. Al agotarse el tiempo se envía tu última versión.</span>
        </span>
      </label>
    </fieldset>

    {#if timed}
      <div class="time">
        <div class="time-head">
          <span class="label">Tiempo disponible</span>
          <span class="max">
            Máximo para este ejercicio: <strong>{exercise.maxMinutes} min</strong>
          </span>
        </div>
        <div class="options" role="group" aria-label="Minutos">
          {#each options as m (m)}
            <button type="button" class="option" aria-pressed={m === minutes} onclick={() => (minutes = m)}>
              {m} min{m === exercise.maxMinutes ? ' (máx.)' : ''}
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <footer>
      <button type="button" class="secondary" onclick={oncancel}>Cancelar</button>
      <button type="button" class="primary" onclick={() => onstart(timed ? minutes : null)}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true">
          <polygon points="6 4 20 12 6 20 6 4" />
        </svg>
        {timed ? `Comenzar · ${minutes} min` : 'Comenzar'}
      </button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 140px 16px 16px;
    background: rgb(0 0 0 / 0.55);
    overflow-y: auto;
  }
  .dialog {
    width: min(480px, 100%);
    box-sizing: border-box;
    padding: 28px;
    display: flex;
    flex-direction: column;
    gap: 22px;
    border: 1px solid var(--border-strong);
    border-radius: 16px;
    background: var(--surface);
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.5);
  }
  .dialog:focus {
    outline: none;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }
  .heading {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .eyebrow {
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    letter-spacing: -0.01em;
    color: var(--highlight);
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--text-muted);
  }
  .close {
    width: 44px;
    height: 44px;
    flex: none;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--radius);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .close:hover {
    color: var(--text);
    background: var(--surface-raised);
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  legend {
    padding: 0;
    margin-bottom: 10px;
    font-size: 14px;
    font-weight: 600;
  }
  .card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    cursor: pointer;
  }
  .card.on {
    border-color: var(--primary);
    background: color-mix(in srgb, var(--primary) 8%, transparent);
  }
  .card input {
    width: 18px;
    height: 18px;
    margin: 2px 0 0;
    accent-color: var(--primary);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .label {
    font-weight: 600;
    font-size: 14px;
  }
  .hint {
    color: var(--text-muted);
    font-size: 13px;
  }
  .time {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg);
  }
  .time-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .max {
    color: var(--text-soft);
    font-size: 13px;
  }
  .max strong {
    color: var(--highlight);
    font-family: var(--font-mono);
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .option {
    min-height: 44px;
    padding: 0 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }
  .option[aria-pressed='true'] {
    border-color: var(--primary);
    background: var(--primary);
    color: var(--on-primary);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
  footer button {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 18px;
    border-radius: var(--radius);
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .secondary {
    border: 1px solid var(--border-strong);
    background: none;
    color: var(--text);
  }
  .primary {
    border: 1px solid var(--primary);
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 700;
  }
  .primary:hover {
    background: var(--primary-hover);
  }
</style>
