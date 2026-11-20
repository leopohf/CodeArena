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
