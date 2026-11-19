import type { CaseStatus, RunReport } from './types'

export const STATUS_LABEL: Record<CaseStatus, string> = {
  passed: 'Superado',
  failed: 'Fallido',
  error: 'Error',
  timeout: 'Tiempo excedido',
  not_run: 'No ejecutado',
}

/** "< 1 ms", "34 ms" or "1,2 s" (Spanish decimal comma). */
export function formatMs(ms: number): string {
  if (ms < 1) return '< 1 ms'
  const rounded = Math.round(ms)
  if (rounded < 1000) return `${rounded} ms`
  return `${(ms / 1000).toFixed(1).replace('.', ',')} s`
}

/** "7 de 8 casos superados · 34 ms" (singular when there is one case). */
export function summary(r: RunReport): string {
  const cases = r.total === 1 ? 'caso superado' : 'casos superados'
  return `${r.passed} de ${r.total} ${cases} · ${formatMs(r.durationMs)}`
}
