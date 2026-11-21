import type { AiProvider, AiSettings } from './types'

export const ANTHROPIC_URL = 'https://api.anthropic.com'
export const ANTHROPIC_MODEL = 'claude-opus-5-5'
export const OPENAI_URL = 'https://api.openai.com/v1'

/** True only for a plain successful test (not the "model not listed" warning). */
export function isPlainSuccess(text: string): boolean {
  return text.startsWith('Conexión correcta')
}

export function defaultBaseUrl(provider: AiProvider): string {
  return provider === 'anthropic' ? ANTHROPIC_URL : OPENAI_URL
}

export function defaultModel(provider: AiProvider): string {
  return provider === 'anthropic' ? ANTHROPIC_MODEL : ''
}

/** Settings to show when the user switches provider: its defaults. */
export function settingsFor(provider: AiProvider): AiSettings {
  return {
    provider,
    model: defaultModel(provider),
    baseUrl: defaultBaseUrl(provider),
    temperature: null,
  }
}

/** The OpenAI-compatible provider has no default model, so it is required. */
export function modelError(model: string): string | null {
  return model.trim() ? null : 'Indica el modelo.'
}

/** Parses the temperature field: empty means the provider default. */
export function parseTemperature(text: string): number | null | undefined {
  const t = text.trim().replace(',', '.')
  if (!t) return null
  const n = Number(t)
  return Number.isFinite(n) ? n : undefined
}
