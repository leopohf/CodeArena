// Sizes of the exercise screen's panels, set by dragging their edges and
// remembered between exercises.

export interface Split {
  key: string
  min: number
  /** What the editor keeps next to the panel. */
  editorMin: number
  fallback: number
}

/** Height of the results and terminal panel under the editor. */
export const PANEL: Split = {
  key: 'codearena.panelHeight',
  min: 120,
  editorMin: 160,
  fallback: 264,
}

/** Width of the statement beside the editor. */
export const STATEMENT: Split = {
  key: 'codearena.statementWidth',
  min: 280,
  editorMin: 360,
  fallback: 480,
}

type Store = Pick<Storage, 'getItem' | 'setItem'>

/** `available` is the space shared by the editor and the panel. */
export function clampSize(split: Split, size: number, available: number): number {
  return Math.round(Math.max(split.min, Math.min(size, available - split.editorMin)))
}

export function loadSize(split: Split, store: Store): number {
  try {
    const value = Number(store.getItem(split.key))
    return Number.isFinite(value) && value >= split.min ? value : split.fallback
  } catch {
    return split.fallback
  }
}

export function saveSize(split: Split, store: Store, size: number) {
  try {
    store.setItem(split.key, String(size))
  } catch {
    // Without storage the next exercise starts at the default size.
  }
}
