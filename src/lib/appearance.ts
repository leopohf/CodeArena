// Theme and code font (config/appearance.rs), applied to the page.
import type { Appearance, MonoFont, ThemeChoice } from './types'

export function themeAttribute(theme: ThemeChoice, osDark: boolean): 'dark' | 'light' {
  if (theme === 'system') return osDark ? 'dark' : 'light'
  return theme
}

export function monoFamily(font: MonoFont): string {
  return font === 'jetbrains'
    ? "'JetBrains Mono Variable', ui-monospace, monospace"
    : 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace'
}

const darkQuery = () => window.matchMedia('(prefers-color-scheme: dark)')

// The last appearance applied: an OS change re-applies it, whoever set it.
let current: Appearance | null = null

/** Sets the theme and code font on the document; the editor and terminal read them. */
export function applyAppearance(a: Appearance) {
  current = a
  const root = document.documentElement
  root.dataset.theme = themeAttribute(a.theme, darkQuery().matches)
  root.style.setProperty('--font-mono', monoFamily(a.monoFont))
  root.style.setProperty('--code-size', `${a.fontSize}px`)
}

/** With "Sistema", re-applies the appearance when the OS switches light/dark. */
export function followSystemTheme(): () => void {
  const query = darkQuery()
  const onChange = () => {
    if (current?.theme === 'system') applyAppearance(current)
  }
  query.addEventListener('change', onChange)
  return () => query.removeEventListener('change', onChange)
}
