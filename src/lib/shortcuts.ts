// Keyboard shortcuts. "Mod" is Cmd on macOS and Ctrl elsewhere.

export type Action = 'run' | 'submit' | 'settings' | 'togglePanel'

export interface ShortcutContext {
  mac: boolean
  /** A dialog is open: its own keys win. */
  modalOpen: boolean
  /** Focus is in the integrated terminal. */
  inTerminal: boolean
}

export function actionFor(e: KeyboardEvent, ctx: ShortcutContext): Action | null {
  if (ctx.modalOpen || e.altKey) return null
  const mod = ctx.mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey
  if (!mod) return null
  let action: Action | null = null
  if (e.key === 'Enter') action = e.shiftKey ? 'submit' : 'run'
  else if (e.shiftKey) return null
  else if (e.key === ',') action = 'settings'
  else if (e.key.toLowerCase() === 'j') action = 'togglePanel'
  // Off macOS, Ctrl combinations in the terminal belong to the shell.
  if (action && action !== 'settings' && ctx.inTerminal && !ctx.mac) return null
  return action
}

export const isMac = () => /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)

export function shortcutContext(e: KeyboardEvent): ShortcutContext {
  const target = e.target
  return {
    mac: isMac(),
    modalOpen: document.querySelector('[aria-modal="true"]') !== null,
    inTerminal: target instanceof Element && target.closest('[data-terminal]') !== null,
  }
}

/** Label for a tooltip, e.g. "⌘↵" or "Ctrl+Enter". */
export function shortcutLabel(action: Action): string {
  const mac = isMac()
  const keys: Record<Action, [string, string]> = {
    run: ['⌘↵', 'Ctrl+Enter'],
    submit: ['⇧⌘↵', 'Ctrl+Shift+Enter'],
    settings: ['⌘,', 'Ctrl+,'],
    togglePanel: ['⌘J', 'Ctrl+J'],
  }
  return keys[action][mac ? 0 : 1]
}
