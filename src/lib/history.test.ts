import { describe, expect, it } from 'vitest'
import { attemptState, formatAttemptDate } from './history'
import type { Attempt } from './types'

const now = new Date(2026, 11, 17, 12, 0)
const at = (month: number, day: number, h: number, m: number) => new Date(2026, month, day, h, m).toISOString()

describe('formatAttemptDate', () => {
  it('says today and yesterday with the time', () => {
    expect(formatAttemptDate(at(11, 17, 10, 42), now)).toBe('Hoy 10:42')
    expect(formatAttemptDate(at(11, 16, 19, 2), now)).toBe('Ayer 19:02')
  })
  it('uses day and month for older dates', () => {
    expect(formatAttemptDate(at(10, 16, 9, 0), now)).toBe('16 nov')
    expect(formatAttemptDate(at(11, 15, 23, 59), now)).toBe('15 dic')
  })
})

describe('attemptState', () => {
  const base = { outcome: 'completed', passed: 2, total: 4 } as Attempt
  it('classifies results', () => {
    expect(attemptState({ ...base, outcome: 'compile_error', passed: 0 })).toBe('Error')
    expect(attemptState({ ...base, passed: 4 })).toBe('Superado')
    expect(attemptState(base)).toBe('Parcial')
    expect(attemptState({ ...base, passed: 0 })).toBe('Fallido')
    expect(attemptState({ ...base, passed: 0, total: 0 })).toBe('Fallido')
  })
})
