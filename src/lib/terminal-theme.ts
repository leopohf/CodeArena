import type { ITheme } from '@xterm/xterm'

type AnsiKey =
  | 'black' | 'red' | 'green' | 'yellow' | 'blue' | 'magenta' | 'cyan' | 'white'
  | 'brightBlack' | 'brightRed' | 'brightGreen' | 'brightYellow'
  | 'brightBlue' | 'brightMagenta' | 'brightCyan' | 'brightWhite'

export const ANSI_KEYS: readonly AnsiKey[] = [
  'black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white',
  'brightBlack', 'brightRed', 'brightGreen', 'brightYellow',
  'brightBlue', 'brightMagenta', 'brightCyan', 'brightWhite',
]

// Cyan has no design token; one shade per theme, readable on its background.
const CYAN = {
  dark: { normal: '#89ddff', bright: '#b2ebff' },
  light: { normal: '#0f7c8c', bright: '#0b6370' },
}

/** True for a light colour (#rgb or #rrggbb); anything unparsable counts as dark. */
function isLight(color: string): boolean {
  let hex = color.replace('#', '')
  if (hex.length === 3) hex = [...hex].map((c) => c + c).join('')
  if (!/^[0-9a-fA-F]{6}$/.test(hex)) return false
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16))
  return 0.299 * r + 0.587 * g + 0.114 * b > 128
}

/**
 * xterm theme from the design tokens. `read` returns a token's value (for
 * example from getComputedStyle), so the terminal follows the dark/light theme.
 */
export function terminalTheme(read: (token: string) => string): ITheme {
  const t = (token: string) => read(token).trim()
  const background = t('--terminal-bg')
  const light = isLight(background)
  const cyan = light ? CYAN.light : CYAN.dark

  return {
    background,
    foreground: t('--text'),
    cursor: t('--accent'),
    cursorAccent: background,
    selectionBackground: t('--selected'),
    // On a dark background "black" is a dim grey and "white" the soft text;
    // on white they swap so neither disappears.
    black: light ? t('--text') : t('--border-strong'),
    red: t('--err'),
    green: t('--ok'),
    yellow: t('--warn'),
    blue: t('--syntax-function'),
    magenta: t('--syntax-keyword'),
    cyan: cyan.normal,
    white: light ? t('--text-muted') : t('--text-soft'),
    brightBlack: light ? t('--text-soft') : t('--text-faint'),
    brightRed: t('--err-text'),
    brightGreen: t('--ok-text'),
    brightYellow: t('--warn-text'),
    brightBlue: t('--accent'),
    brightMagenta: t('--syntax-keyword'),
    brightCyan: cyan.bright,
    brightWhite: light ? t('--text-faint') : t('--text'),
  }
}
