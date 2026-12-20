import type { Attempt } from './types'

const MONTHS = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic']

const clock = (d: Date) => `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
const dayStart = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()

/** "Hoy 10:42", "Ayer 19:02" or "16 nov", in local time. */
export function formatAttemptDate(iso: string, now = new Date()): string {
  const date = new Date(iso)
  const days = Math.round((dayStart(now) - dayStart(date)) / 86_400_000)
  if (days === 0) return `Hoy ${clock(date)}`
  if (days === 1) return `Ayer ${clock(date)}`
  return `${date.getDate()} ${MONTHS[date.getMonth()]}`
}

export type AttemptState = 'Error' | 'Superado' | 'Parcial' | 'Fallido'

export function attemptState(a: Attempt): AttemptState {
  if (a.outcome === 'compile_error') return 'Error'
  if (a.total > 0 && a.passed === a.total) return 'Superado'
  return a.passed > 0 ? 'Parcial' : 'Fallido'
}

export const attemptAction = (a: Attempt) => (a.mode === 'submit' ? 'Enviar' : 'Ejecutar')
