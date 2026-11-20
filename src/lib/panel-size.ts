// Height of the results and terminal panel under the editor, set by dragging
// its top edge and remembered between exercises.

export const PANEL_MIN = 120
export const PANEL_DEFAULT = 264
/** What the editor keeps above the panel. */
const EDITOR_MIN = 160
const KEY = 'codearena.panelHeight'

type Store = Pick<Storage, 'getItem' | 'setItem'>

/** `available` is the height shared by the editor and the panel. */
export function clampPanelHeight(height: number, available: number): number {
  return Math.round(Math.max(PANEL_MIN, Math.min(height, available - EDITOR_MIN)))
}

export function loadPanelHeight(store: Store): number {
  try {
    const value = Number(store.getItem(KEY))
    return Number.isFinite(value) && value >= PANEL_MIN ? value : PANEL_DEFAULT
  } catch {
    return PANEL_DEFAULT
  }
}

export function savePanelHeight(store: Store, height: number) {
  try {
    store.setItem(KEY, String(height))
  } catch {
    // Without storage the next exercise starts at the default height.
  }
}
