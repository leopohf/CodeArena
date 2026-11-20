<script lang="ts">
  // The draggable edge between two panes. `size` is the size of the pane it
  // resizes, which lies before it (left/above) or after it (right/below).
  let {
    orientation,
    resizes,
    size,
    min,
    max,
    label,
    controls,
    onresize,
    oncommit,
  }: {
    /** As in ARIA: a horizontal line separates panes stacked vertically. */
    orientation: 'horizontal' | 'vertical'
    resizes: 'before' | 'after'
    size: number
    min: number
    max: number
    label: string
    controls: string
    onresize: (size: number) => void
    /** The drag or key press is over: time to remember the size. */
    oncommit: () => void
  } = $props()

  const STEP = 24

  let drag = $state<{ at: number; size: number } | null>(null)

  const position = (event: PointerEvent) =>
    orientation === 'horizontal' ? event.clientY : event.clientX

  /** Size after moving the line by `delta` px towards the end (right/down). */
  const moved = (from: number, delta: number) => (resizes === 'before' ? from + delta : from - delta)

  function start(event: PointerEvent) {
    if (event.button !== 0) return
    event.preventDefault()
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
    drag = { at: position(event), size }
  }

  function move(event: PointerEvent) {
    if (drag) onresize(moved(drag.size, position(event) - drag.at))
  }

  function end() {
    if (!drag) return
    drag = null
    oncommit()
  }

  // Arrows move the line, Home and End take it to either end.
  function onkeydown(event: KeyboardEvent) {
    const back = orientation === 'horizontal' ? 'ArrowUp' : 'ArrowLeft'
    const forth = orientation === 'horizontal' ? 'ArrowDown' : 'ArrowRight'
    const far = max - min
    const delta: Record<string, number> = { [back]: -STEP, [forth]: STEP, Home: -far, End: far }
    if (!(event.key in delta)) return
    event.preventDefault()
    onresize(moved(size, delta[event.key]))
    oncommit()
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter {orientation}"
  class:dragging={drag !== null}
  role="separator"
  aria-orientation={orientation}
  aria-label={label}
  aria-controls={controls}
  aria-valuemin={min}
  aria-valuemax={Math.max(min, max)}
  aria-valuenow={size}
  tabindex="0"
  title="Arrastra para cambiar el tamaño"
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={end}
  {onkeydown}
></div>

<style>
  /* A 1 px line whose hit area is wider than the line itself. */
  .splitter {
    flex: none;
    position: relative;
    background: var(--border);
    touch-action: none;
    z-index: 1;
  }
  .splitter::before {
    content: '';
    position: absolute;
  }
  .horizontal {
    height: 1px;
    cursor: row-resize;
  }
  .horizontal::before {
    inset: -4px 0;
  }
  .vertical {
    width: 1px;
    cursor: col-resize;
  }
  .vertical::before {
    inset: 0 -4px;
  }
  .splitter:hover,
  .splitter.dragging,
  .splitter:focus-visible {
    outline: none;
    background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
</style>
