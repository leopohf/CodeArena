import type { AiKeyStatus, AiSettings, GenerationStage, TestCase } from './types'

/** The parts of a draft the student can edit before creating the exercise. */
export interface DraftEdit {
  title: string
  topic: string
  statement: string
  cases: TestCase[]
}

/** Random u32, the id the backend uses to cancel one generation. */
export function newGenerationId(): number {
  return crypto.getRandomValues(new Uint32Array(1))[0]
}

/** Why the draft cannot be created yet (Spanish), or null when it can. */
export function canSave(d: DraftEdit): string | null {
  if (!d.title.trim()) return 'Escribe un título.'
  if (!d.topic.trim()) return 'Indica el tema.'
  if (!d.statement.trim()) return 'Escribe el enunciado.'
  if (d.cases.length === 0) return 'Hace falta al menos un caso.'
  if (!d.cases.some((c) => c.visible)) return 'Al menos un caso debe ser visible.'
  return null
}

const STAGE_LABEL: Record<GenerationStage, string> = {
  requesting: 'Pidiendo el ejercicio a la IA…',
  validating: 'Validando…',
  running_reference: 'Ejecutando la solución de referencia…',
}

export function stageLabel(stage: GenerationStage): string {
  return STAGE_LABEL[stage]
}

/**
 * Anthropic needs a key. The OpenAI-compatible provider may run without one
 * (a local server), so it counts as configured once it has a model.
 */
export function aiConfigured(ai: AiSettings, keys: AiKeyStatus): boolean {
  return ai.provider === 'anthropic' ? keys.anthropic : ai.model.trim() !== ''
}

/** Compact JSON for a value in the cases table. */
export function showValue(v: unknown): string {
  return JSON.stringify(v) ?? ''
}
