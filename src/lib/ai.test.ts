import { describe, expect, it } from 'vitest'
import { modelError, parseTemperature, settingsFor } from './ai'

describe('ai settings helpers', () => {
  it('uses each provider defaults', () => {
    expect(settingsFor('anthropic')).toEqual({
      provider: 'anthropic',
      model: 'claude-opus-5-5',
      baseUrl: 'https://api.anthropic.com',
      temperature: null,
    })
    expect(settingsFor('openai')).toMatchObject({ model: '', baseUrl: 'https://api.openai.com/v1' })
  })

  it('requires a model', () => {
    expect(modelError('  ')).toBe('Indica el modelo.')
    expect(modelError('llama3')).toBeNull()
  })

  it('parses temperature', () => {
    expect(parseTemperature('')).toBeNull()
    expect(parseTemperature('0,7')).toBe(0.7)
    expect(parseTemperature('abc')).toBeUndefined()
  })
})
