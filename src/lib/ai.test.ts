import { describe, expect, it } from 'vitest'
import { isPlainSuccess, modelError, parseTemperature, settingsFor } from './ai'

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

describe('isPlainSuccess', () => {
  it('only accepts the plain success message', () => {
    expect(isPlainSuccess('Conexión correcta. Modelo x disponible.')).toBe(true)
    expect(isPlainSuccess('Conectado, pero el servidor no lista el modelo «x».')).toBe(false)
  })
})
