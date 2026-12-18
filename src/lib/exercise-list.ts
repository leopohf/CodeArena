import type { Difficulty, ExerciseSummary } from './types'

export type Column = 'title' | 'topic' | 'difficulty' | 'time' | 'score'

export interface Filters {
  text: string
  topic: string | null
  difficulty: Difficulty | null
}

const DIFFICULTY_RANK: Record<Difficulty, number> = { easy: 0, medium: 1, hard: 2 }

export function normalize(s: string): string {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()
}

export function filterExercises(list: ExerciseSummary[], f: Filters): ExerciseSummary[] {
  const text = normalize(f.text)
  return list.filter(
    (e) =>
      (text === '' || normalize(e.title).includes(text)) &&
      (f.topic === null || e.topic === f.topic) &&
      (f.difficulty === null || e.difficulty === f.difficulty),
  )
}

function byTitle(a: ExerciseSummary, b: ExerciseSummary): number {
  return a.title.localeCompare(b.title, 'es')
}

function compare(
  a: ExerciseSummary,
  b: ExerciseSummary,
  col: Column,
  scores: Map<string, number>,
): number {
  switch (col) {
    case 'title':
      return byTitle(a, b)
    case 'score':
      // Both attempted here: unattempted ones are placed by sortExercises.
      return (scores.get(a.id) ?? 0) - (scores.get(b.id) ?? 0) || byTitle(a, b)
    case 'time':
      return (a.maxMinutes ?? 0) - (b.maxMinutes ?? 0) || byTitle(a, b)
    case 'topic':
      return a.topic.localeCompare(b.topic, 'es') || byTitle(a, b)
    case 'difficulty': {
      const ra = a.difficulty === null ? 3 : DIFFICULTY_RANK[a.difficulty]
      const rb = b.difficulty === null ? 3 : DIFFICULTY_RANK[b.difficulty]
      return ra - rb || byTitle(a, b)
    }
  }
}

export function sortExercises(
  list: ExerciseSummary[],
  col: Column,
  dir: 'asc' | 'desc',
  /** Best score by exercise id; exercises without one go last when sorting by score. */
  scores: Map<string, number> = new Map(),
): ExerciseSummary[] {
  const sign = dir === 'asc' ? 1 : -1
  return [...list].sort((a, b) => {
    const ea = a.errors.length > 0
    const eb = b.errors.length > 0
    if (ea !== eb) return ea ? 1 : -1
    if (col === 'score') {
      const na = !scores.has(a.id)
      const nb = !scores.has(b.id)
      if (na !== nb) return na ? 1 : -1
      if (na) return byTitle(a, b)
    }
    return sign * compare(a, b, col, scores)
  })
}

export function topics(list: ExerciseSummary[]): string[] {
  return [...new Set(list.map((e) => e.topic).filter((t) => t !== ''))].sort((a, b) =>
    a.localeCompare(b, 'es'),
  )
}
