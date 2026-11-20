// Statistics for the list and "Mi progreso", computed from the submission log.
import type { Difficulty, ExerciseSummary, Language, Submission } from './types'
import { DIFFICULTY_LABEL } from './types'

export type ExerciseStatus = 'solved' | 'attempted' | 'new'

export interface Overview {
  solved: number
  total: number
  averageScore: number
  submissions: number
  casesPassedPercent: number
  mainLanguage: Language | null
  lastDate: string | null
}

export interface BarRow {
  label: string
  solved: number
  total: number
}

export type HistoryRow = Submission & { status: 'Resuelto' | 'Parcial' }

const DIFFICULTIES: Difficulty[] = ['easy', 'medium', 'hard']

const MONTHS = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic']

export function bestScore(subs: Submission[], id: string): number | null {
  let best: number | null = null
  for (const s of subs) {
    if (s.exercise === id && (best === null || s.score > best)) best = s.score
  }
  return best
}

export function exerciseStatus(subs: Submission[], id: string): ExerciseStatus {
  const best = bestScore(subs, id)
  if (best === null) return 'new'
  return best >= 100 ? 'solved' : 'attempted'
}

/** Status from precomputed best scores (see bestScores), for long lists. */
export function statusFrom(best: Map<string, number>, id: string): ExerciseStatus {
  const score = best.get(id)
  if (score === undefined) return 'new'
  return score >= 100 ? 'solved' : 'attempted'
}

/** "N de M resueltos": the same rule as Mi progreso (exercises without errors). */
export function solvedSummary(subs: Submission[], exercises: ExerciseSummary[]): { solved: number; total: number } {
  const list = valid(exercises)
  return { solved: countSolved(list, bestScores(subs)), total: list.length }
}

/** Best score of every attempted exercise, by id. */
export function bestScores(subs: Submission[]): Map<string, number> {
  const best = new Map<string, number>()
  for (const s of subs) {
    const current = best.get(s.exercise)
    if (current === undefined || s.score > current) best.set(s.exercise, s.score)
  }
  return best
}

function valid(exercises: ExerciseSummary[]): ExerciseSummary[] {
  return exercises.filter((e) => e.errors.length === 0)
}

function countSolved(list: ExerciseSummary[], best: Map<string, number>): number {
  return list.filter((e) => (best.get(e.id) ?? 0) >= 100).length
}

function mainLanguage(subs: Submission[]): Language | null {
  const counts = new Map<Language, number>()
  for (const s of subs) counts.set(s.language, (counts.get(s.language) ?? 0) + 1)
  let main: Language | null = null
  let most = 0
  // Oldest first: ">=" lets the most recently used language win a tie.
  for (const s of subs) {
    const n = counts.get(s.language) ?? 0
    if (n >= most) {
      most = n
      main = s.language
    }
  }
  return main
}

export function overview(subs: Submission[], exercises: ExerciseSummary[]): Overview {
  const best = bestScores(subs)
  const list = valid(exercises)
  const scores = [...best.values()]
  const passed = subs.reduce((n, s) => n + s.passed, 0)
  const total = subs.reduce((n, s) => n + s.total, 0)
  return {
    solved: countSolved(list, best),
    total: list.length,
    averageScore:
      scores.length === 0 ? 0 : Math.round(scores.reduce((a, b) => a + b, 0) / scores.length),
    submissions: subs.length,
    casesPassedPercent: total === 0 ? 0 : Math.round((passed / total) * 100),
    mainLanguage: mainLanguage(subs),
    lastDate: history(subs)[0]?.date ?? null,
  }
}

export function byDifficulty(subs: Submission[], exercises: ExerciseSummary[]): BarRow[] {
  const best = bestScores(subs)
  const list = valid(exercises)
  return DIFFICULTIES.map((d) => {
    const group = list.filter((e) => e.difficulty === d)
    return { label: DIFFICULTY_LABEL[d], solved: countSolved(group, best), total: group.length }
  })
}

export function byTopic(subs: Submission[], exercises: ExerciseSummary[]): BarRow[] {
  const best = bestScores(subs)
  const list = valid(exercises).filter((e) => e.topic !== '')
  const names = [...new Set(list.map((e) => e.topic))].sort((a, b) => a.localeCompare(b, 'es'))
  return names.map((label) => {
    const group = list.filter((e) => e.topic === label)
    return { label, solved: countSolved(group, best), total: group.length }
  })
}

/** Newest first; on equal dates the later record goes first. */
export function history(subs: Submission[]): HistoryRow[] {
  return [...subs]
    .reverse()
    .sort((a, b) => Date.parse(b.date) - Date.parse(a.date))
    .map((s) => ({ ...s, status: s.score >= 100 ? 'Resuelto' : 'Parcial' }))
}

function startOfDay(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
}

/** Whole calendar days between `date` and `now`, in local time. */
function daysAgo(date: Date, now: Date): number {
  return Math.round((startOfDay(now) - startOfDay(date)) / 86_400_000)
}

/** "16 nov", with the year when it is not the current one: "16 dic 2025". */
function dayMonth(d: Date, now: Date): string {
  const text = `${d.getDate()} ${MONTHS[d.getMonth()]}`
  return d.getFullYear() === now.getFullYear() ? text : `${text} ${d.getFullYear()}`
}

/** "Hoy, 10:42", "Ayer, 19:15" or "16 nov" (local time). */
export function formatDate(iso: string, now: Date = new Date()): string {
  const d = new Date(iso)
  const time = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
  const days = daysAgo(d, now)
  if (days === 0) return `Hoy, ${time}`
  if (days === 1) return `Ayer, ${time}`
  return dayMonth(d, now)
}

/** "hoy", "ayer" or "16 nov" (local time), for "Último envío: …". */
export function formatDay(iso: string, now: Date = new Date()): string {
  const d = new Date(iso)
  const days = daysAgo(d, now)
  if (days === 0) return 'hoy'
  if (days === 1) return 'ayer'
  return dayMonth(d, now)
}
