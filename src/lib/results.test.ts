import { describe, expect, it } from 'vitest'
import { STATUS_LABEL, errorTitle, formatMs, summary } from './results'
import type { RunReport } from './types'

function report(passed: number, total: number, durationMs: number): RunReport {
  return {
    mode: 'run',
    language: 'java',
    outcome: 'completed',
    compileOutput: null,
    cases: [],
    passed,
    total,
    score: null,
    durationMs,
    output: '',
    outputTruncated: false,
    revealed: false,
    progressError: null,
  }
}

describe('results', () => {
  it('summary_pluralises_and_formats_time', () => {
    expect(summary(report(7, 8, 34))).toBe('7 de 8 casos superados · 34 ms')
    expect(summary(report(1, 1, 1200))).toBe('1 de 1 caso superado · 1,2 s')
    expect(summary(report(0, 1, 0))).toBe('0 de 1 caso superado · < 1 ms')
    expect(summary(report(0, 3, 5))).toBe('0 de 3 casos superados · 5 ms')
  })

  it('format_ms_ranges', () => {
    expect(formatMs(0)).toBe('< 1 ms')
    expect(formatMs(0.4)).toBe('< 1 ms')
    expect(formatMs(1)).toBe('1 ms')
    expect(formatMs(34.6)).toBe('35 ms')
    expect(formatMs(999)).toBe('999 ms')
    expect(formatMs(999.6)).toBe('1,0 s')
    expect(formatMs(1000)).toBe('1,0 s')
    expect(formatMs(1234)).toBe('1,2 s')
    expect(formatMs(12500)).toBe('12,5 s')
  })

  it('status_labels_are_complete', () => {
    expect(STATUS_LABEL).toEqual({
      passed: 'Superado',
      failed: 'Fallido',
      error: 'Error',
      timeout: 'Tiempo excedido',
      not_run: 'No ejecutado',
    })
  })
})

describe('errorTitle', () => {
  it('java_does_not_compile_typescript_does_not_load', () => {
    const r = report(0, 3, 10)
    expect(errorTitle({ ...r, language: 'java' })).toBe('No compila')
    expect(errorTitle({ ...r, language: 'typescript' })).toBe('No se pudo cargar tu solución')
  })
})
