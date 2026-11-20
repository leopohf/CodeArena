// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { monoFamily, themeAttribute } from './appearance'

describe('appearance', () => {
  it('theme_attribute_for_system_mode', () => {
    expect(themeAttribute('system', true)).toBe('dark')
    expect(themeAttribute('system', false)).toBe('light')
    expect(themeAttribute('light', true)).toBe('light')
    expect(themeAttribute('dark', false)).toBe('dark')
  })

  it('mono_family_keeps_fallbacks', () => {
    expect(monoFamily('jetbrains')).toMatch(/^'JetBrains Mono Variable'.*monospace$/)
    expect(monoFamily('system')).not.toContain('JetBrains')
    expect(monoFamily('system')).toMatch(/monospace$/)
  })
})

describe('followSystemTheme', () => {
  it('follows_the_os_after_switching_to_system', async () => {
    // jsdom has no matchMedia: a controllable one.
    let dark = true
    const listeners: (() => void)[] = []
    window.matchMedia = ((q: string) => ({
      media: q,
      get matches() {
        return dark
      },
      addEventListener: (_: string, l: () => void) => listeners.push(l),
      removeEventListener: () => {},
    })) as unknown as typeof window.matchMedia
    const { applyAppearance, followSystemTheme } = await import('./appearance')
    const stop = followSystemTheme()
    applyAppearance({ theme: 'dark', monoFont: 'jetbrains', fontSize: 14 })
    // The student picks "Sistema"; the OS then reports light before anyone
    // else knows the new choice.
    applyAppearance({ theme: 'system', monoFont: 'jetbrains', fontSize: 14 })
    dark = false
    listeners.forEach((l) => l())
    expect(document.documentElement.dataset.theme).toBe('light')
    stop()
  })
})
