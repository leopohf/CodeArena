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

/** Sets the theme and code font on the document; the editor and terminal read them. */
export function applyAppearance(a: Appearance) {
  const root = document.documentElement
  root.dataset.theme = themeAttribute(a.theme, darkQuery().matches)
  root.style.setProperty('--font-mono', monoFamily(a.monoFont))
  root.style.setProperty('--code-size', `${a.fontSize}px`)
}

/** Re-applies `current()` when the OS switches between light and dark. */
export function followSystemTheme(current: () => Appearance | null): () => void {
  const query = darkQuery()
  const onChange = () => {
    const a = current()
    if (a?.theme === 'system') applyAppearance(a)
  }
  query.addEventListener('change', onChange)
  return () => query.removeEventListener('change', onChange)
}
