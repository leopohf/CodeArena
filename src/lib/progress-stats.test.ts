import { describe, expect, it } from 'vitest'
import {
  bestScore,
  byDifficulty,
  byTopic,
  exerciseStatus,
  formatDate,
  formatDay,
  history,
  overview,
  solvedSummary,
  statusFrom,
} from './progress-stats'
import type { Difficulty, ExerciseSummary, Language, Submission } from './types'

function sub(
  exercise: string,
  score: number,
  date: string,
  language: Language = 'java',
  passed = 0,
  total = 0,
): Submission {
  return { exercise, title: exercise.toUpperCase(), date, language, passed, total, score, duration_ms: 10 }
}

function ex(
  id: string,
  topic: string,
  difficulty: Difficulty | null,
  errors: string[] = [],
): ExerciseSummary {
  return { id, title: id.toUpperCase(), topic, difficulty, numCases: 1, maxMinutes: 30, errors }
}

const D1 = '2026-11-17T10:00:00Z'
const D2 = '2026-11-18T10:00:00Z'
const D3 = '2026-11-19T10:00:00Z'

describe('progress-stats', () => {
  it('exercise_status_solved_attempted_or_new', () => {
    const subs = [sub('a', 40, D1), sub('a', 100, D2, 'typescript'), sub('b', 90, D3)]
    expect(exerciseStatus(subs, 'a')).toBe('solved')
    expect(exerciseStatus(subs, 'b')).toBe('attempted')
    expect(exerciseStatus(subs, 'c')).toBe('new')
  })

  it('best_score_across_languages_or_null', () => {
    const subs = [sub('a', 40, D1, 'java'), sub('a', 75, D2, 'typescript'), sub('a', 60, D3)]
    expect(bestScore(subs, 'a')).toBe(75)
    expect(bestScore(subs, 'b')).toBeNull()
  })

  it('overview_counts_and_averages', () => {
    const exercises = [
      ex('a', 'X', 'easy'),
      ex('b', 'X', 'medium'),
      ex('c', 'Y', 'hard'),
      ex('r', '', null, ['roto']),
    ]
    const subs = [
      sub('a', 50, D1, 'java', 1, 2),
      sub('a', 100, D2, 'typescript', 2, 2),
      sub('b', 70, D2, 'typescript', 7, 10),
      sub('b', 60, D3, 'java', 6, 10),
    ]
    expect(overview(subs, exercises)).toEqual({
      solved: 1,
      total: 3,
      averageScore: 85,
      submissions: 4,
      casesPassedPercent: 67,
      mainLanguage: 'java',
      lastDate: D3,
    })
  })

  it('overview_with_no_submissions', () => {
    expect(overview([], [ex('a', 'X', 'easy')])).toEqual({
      solved: 0,
      total: 1,
      averageScore: 0,
      submissions: 0,
      casesPassedPercent: 0,
      mainLanguage: null,
      lastDate: null,
    })
  })

  it('main_language_is_the_most_used', () => {
    const subs = [
      sub('a', 10, D1, 'typescript'),
      sub('a', 10, D2, 'typescript'),
      sub('a', 10, D3, 'java'),
    ]
    expect(overview(subs, []).mainLanguage).toBe('typescript')
  })

  it('by_difficulty_has_three_rows_in_spanish', () => {
    const exercises = [
      ex('a', 'X', 'easy'),
      ex('b', 'X', 'easy'),
      ex('c', 'X', 'hard'),
      ex('r', '', null, ['roto']),
    ]
    const subs = [sub('a', 100, D1), sub('c', 20, D2)]
    expect(byDifficulty(subs, exercises)).toEqual([
      { label: 'Fácil', solved: 1, total: 2 },
      { label: 'Media', solved: 0, total: 0 },
      { label: 'Difícil', solved: 0, total: 1 },
    ])
  })

  it('by_topic_sorted_in_spanish', () => {
    const exercises = [ex('a', 'Cadenas', 'easy'), ex('b', 'Árboles', 'easy'), ex('c', 'Cadenas', 'hard')]
    const subs = [sub('c', 100, D1)]
    expect(byTopic(subs, exercises)).toEqual([
      { label: 'Árboles', solved: 0, total: 1 },
      { label: 'Cadenas', solved: 1, total: 2 },
    ])
  })

  it('stats_ignore_unknown_exercises_for_topic_bars', () => {
    const exercises = [ex('a', 'Cadenas', 'easy'), ex('r', 'Rotos', null, ['roto'])]
    const subs = [sub('gone', 100, D1), sub('r', 100, D2), sub('a', 100, D3)]
    expect(byTopic(subs, exercises)).toEqual([{ label: 'Cadenas', solved: 1, total: 1 }])
    expect(byDifficulty(subs, exercises)[0]).toEqual({ label: 'Fácil', solved: 1, total: 1 })
    const o = overview(subs, exercises)
    expect(o.solved).toBe(1)
    expect(o.total).toBe(1)
    expect(o.submissions).toBe(3)
  })

  it('history_newest_first_with_status', () => {
    const subs = [sub('a', 40, D1), sub('b', 100, D3), sub('a', 100, D2)]
    expect(history(subs).map((r) => [r.exercise, r.date, r.status])).toEqual([
      ['b', D3, 'Resuelto'],
      ['a', D2, 'Resuelto'],
      ['a', D1, 'Parcial'],
    ])
  })

  it('history_keeps_later_records_first_on_equal_dates', () => {
    const subs = [sub('a', 10, D1), sub('b', 20, D1)]
    expect(history(subs).map((r) => r.exercise)).toEqual(['b', 'a'])
  })

  it('format_date_today_yesterday_and_older', () => {
    const now = new Date(2026, 10, 19, 18, 0)
    expect(formatDate(new Date(2026, 10, 19, 10, 42).toISOString(), now)).toBe('Hoy, 10:42')
    expect(formatDate(new Date(2026, 10, 19, 7, 3).toISOString(), now)).toBe('Hoy, 07:03')
    expect(formatDate(new Date(2026, 10, 18, 19, 15).toISOString(), now)).toBe('Ayer, 19:15')
    expect(formatDate(new Date(2026, 10, 16, 9, 5).toISOString(), now)).toBe('16 nov')
    expect(formatDate(new Date(2026, 0, 3, 9, 5).toISOString(), now)).toBe('3 ene')
  })

  it('older_years_show_the_year', () => {
    const now = new Date(2026, 0, 2, 8, 0)
    expect(formatDate(new Date(2025, 11, 16, 9, 5).toISOString(), now)).toBe('16 dic 2025')
    expect(formatDay(new Date(2025, 11, 16, 9, 5).toISOString(), now)).toBe('16 dic 2025')
    expect(formatDate(new Date(2026, 0, 1, 9, 5).toISOString(), now)).toBe('Ayer, 09:05')
  })

  it('format_date_yesterday_across_a_month_boundary', () => {
    const now = new Date(2026, 11, 1, 8, 0)
    expect(formatDate(new Date(2026, 10, 30, 22, 0).toISOString(), now)).toBe('Ayer, 22:00')
  })

  it('format_day_for_the_last_submission_line', () => {
    const now = new Date(2026, 10, 19, 18, 0)
    expect(formatDay(new Date(2026, 10, 19, 1, 0).toISOString(), now)).toBe('hoy')
    expect(formatDay(new Date(2026, 10, 18, 23, 59).toISOString(), now)).toBe('ayer')
    expect(formatDay(new Date(2026, 9, 31, 12, 0).toISOString(), now)).toBe('31 oct')
  })
})

describe('list summary', () => {
  it('status_from_best_scores', () => {
    const best = new Map([['a', 100], ['b', 40]])
    expect(statusFrom(best, 'a')).toBe('solved')
    expect(statusFrom(best, 'b')).toBe('attempted')
    expect(statusFrom(best, 'c')).toBe('new')
  })

  it('solved_summary_ignores_invalid_exercises_like_mi_progreso', () => {
    const subs = [sub('a', 100, '2026-11-19T10:00:00Z'), sub('broken', 100, '2026-11-19T10:00:00Z')]
    const list = [ex('a', 'T', 'easy'), ex('b', 'T', 'easy'), ex('broken', 'T', null, ['x'])]
    expect(solvedSummary(subs, list)).toEqual({ solved: 1, total: 2 })
    const o = overview(subs, list)
    expect([o.solved, o.total]).toEqual([1, 2])
  })
})
