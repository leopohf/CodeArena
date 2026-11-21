import { describe, expect, it } from 'vitest'
import { canSave, newGenerationId, stageLabel, type DraftEdit } from './generation'

const draft = (over: Partial<DraftEdit> = {}): DraftEdit => ({
  title: 'Paréntesis balanceados',
  topic: 'Pilas',
  statement: 'Enunciado',
  cases: [{ input: ['()'], expected: true, visible: true }],
  ...over,
})

describe('generation helpers', () => {
  it('can_save_requires_a_visible_case', () => {
    expect(canSave(draft())).toBeNull()
    expect(canSave(draft({ cases: [] }))).toMatch(/caso/)
    const hidden = [{ input: ['()'], expected: true, visible: false }]
    expect(canSave(draft({ cases: hidden }))).toMatch(/visible/)
  })

  it('can_save_requires_title_and_statement', () => {
    expect(canSave(draft({ title: '  ' }))).toMatch(/título/)
    expect(canSave(draft({ statement: '' }))).toMatch(/enunciado/)
    expect(canSave(draft({ topic: ' ' }))).toMatch(/tema/)
  })

  it('generation_ids_are_u32', () => {
    for (let i = 0; i < 200; i++) {
      const id = newGenerationId()
      expect(Number.isInteger(id)).toBe(true)
      expect(id).toBeGreaterThanOrEqual(0)
      expect(id).toBeLessThanOrEqual(0xffffffff)
    }
  })

  it('labels_every_stage', () => {
    expect(stageLabel('requesting')).toContain('IA')
    expect(stageLabel('validating')).toBe('Validando…')
    expect(stageLabel('running_reference')).toContain('referencia')
  })
})
