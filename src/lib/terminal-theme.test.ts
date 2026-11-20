import { describe, expect, it } from 'vitest'
import { ANSI_KEYS, contrastRatio, terminalTheme } from './terminal-theme'

// Values copied from src/styles/tokens.css.
const DARK: Record<string, string> = {
  '--terminal-bg': '#0a0c0f',
  '--text': '#e7e9ee',
  '--text-soft': '#c9ced8',
  '--text-muted': '#a0a8b8',
  '--text-faint': '#5d6575',
  '--border-strong': '#343a47',
  '--accent': '#7ab4ff',
  '--selected': '#1f2633',
  '--ok': '#4fd18b',
  '--ok-text': '#6fe0a2',
  '--warn': '#f2b45a',
  '--warn-text': '#f5c46f',
  '--err': '#ff8a7a',
  '--err-text': '#ff9c8f',
  '--syntax-keyword': '#c792ea',
  '--syntax-function': '#82aaff',
}

const LIGHT: Record<string, string> = {
  '--terminal-bg': '#ffffff',
  '--text': '#14171c',
  '--text-soft': '#353b47',
  '--text-muted': '#5a6272',
  '--text-faint': '#8a92a2',
  '--border-strong': '#c2c8d3',
  '--accent': '#1f5fbf',
  '--selected': '#e3eaf6',
  '--ok': '#1e8a52',
  '--ok-text': '#14663b',
  '--warn': '#b26a00',
  '--warn-text': '#7a4a00',
  '--err': '#c4372b',
  '--err-text': '#9a2a20',
  '--syntax-keyword': '#8b3fbf',
  '--syntax-function': '#1f5fbf',
}

// getComputedStyle returns custom properties with their leading space.
const reader = (tokens: Record<string, string>) => (token: string) => ` ${tokens[token] ?? ''}`

describe('terminal theme', () => {
  it('maps_tokens_to_xterm_theme', () => {
    const theme = terminalTheme(reader(DARK))
    expect(theme.background).toBe('#0a0c0f')
    expect(theme.foreground).toBe('#e7e9ee')
    expect(theme.cursor).toBe('#7ab4ff')
    expect(theme.cursorAccent).toBe('#0a0c0f')
    expect(theme.selectionBackground).toBe('#1f2633')
    expect(theme.red).toBe('#ff8a7a')
    expect(theme.green).toBe('#4fd18b')
    expect(theme.blue).toBe('#82aaff')
    expect(theme.magenta).toBe('#c792ea')

    const light = terminalTheme(reader(LIGHT))
    expect(light.background).toBe('#ffffff')
    expect(light.foreground).toBe('#14171c')
    // On white, "black" must be the darkest text colour, not the background.
    expect(light.black).toBe('#14171c')
  })

  it('has_all_sixteen_ansi_colours', () => {
    expect(ANSI_KEYS).toHaveLength(16)
    for (const tokens of [DARK, LIGHT]) {
      const theme = terminalTheme(reader(tokens))
      for (const key of ANSI_KEYS) {
        expect(theme[key], key).toMatch(/^#[0-9a-f]{6}$/)
      }
      // Never invisible: no ANSI colour equals the background.
      for (const key of ANSI_KEYS) {
        expect(theme[key], key).not.toBe(theme.background)
      }
    }
  })

  it('light_terminal_colours_have_contrast', () => {
    const theme = terminalTheme((token) => LIGHT[token] ?? '')
    const background = theme.background!
    // Black and white are the default text and background: their use is set by
    // programs, so only the coloured ones are checked.
    for (const key of ['red', 'green', 'yellow', 'blue', 'magenta', 'cyan'] as const) {
      const ratio = contrastRatio(theme[key]!, background)
      expect(ratio, `${key} ${theme[key]}`).toBeGreaterThanOrEqual(4.5)
    }
    expect(contrastRatio(theme.foreground!, background)).toBeGreaterThanOrEqual(7)
  })
})
