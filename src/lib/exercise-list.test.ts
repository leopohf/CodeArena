import { describe, expect, it } from 'vitest'
import { filterExercises, sortExercises, topics, type Filters } from './exercise-list'
import type { Difficulty, ExerciseSummary } from './types'

function ex(
  id: string,
  title: string,
  topic: string,
  difficulty: Difficulty | null,
  errors: string[] = [],
  maxMinutes: number | null = 30,
): ExerciseSummary {
  return { id, title, topic, difficulty, numCases: 1, maxMinutes, errors }
}

const noFilters: Filters = { text: '', topic: null, difficulty: null }

describe('exercise-list', () => {
  it('filters_ignoring_accents_and_case', () => {
    const list = [ex('a', 'Búsqueda binaria', 'Arreglos', 'medium'), ex('b', 'Suma', 'Matemática', 'easy')]
    const r = filterExercises(list, { ...noFilters, text: 'BUSQUEDA' })
    expect(r.map((e) => e.id)).toEqual(['a'])
  })

  it('filters_by_topic_and_difficulty_combined', () => {
    const list = [
      ex('a', 'A', 'Arreglos', 'easy'),
      ex('b', 'B', 'Arreglos', 'medium'),
      ex('c', 'C', 'Cadenas', 'medium'),
    ]
    const r = filterExercises(list, { text: '', topic: 'Arreglos', difficulty: 'medium' })
    expect(r.map((e) => e.id)).toEqual(['b'])
  })

  it('empty_filter_returns_everything', () => {
    const list = [ex('a', 'A', 'X', 'easy'), ex('b', 'B', 'Y', null)]
    expect(filterExercises(list, noFilters)).toEqual(list)
  })

  it('sorts_by_difficulty_asc_and_desc', () => {
    const list = [
      ex('d', 'D', 'X', 'hard'),
      ex('f', 'F', 'X', 'easy'),
      ex('m', 'M', 'X', 'medium'),
    ]
    expect(sortExercises(list, 'difficulty', 'asc').map((e) => e.id)).toEqual(['f', 'm', 'd'])
    expect(sortExercises(list, 'difficulty', 'desc').map((e) => e.id)).toEqual(['d', 'm', 'f'])
  })

  it('sorts_accented_titles_in_spanish', () => {
    const list = [ex('b', 'Búsqueda', 'X', 'easy'), ex('a', 'Árboles', 'X', 'easy')]
    expect(sortExercises(list, 'title', 'asc').map((e) => e.id)).toEqual(['a', 'b'])
  })

  it('exercises_with_errors_go_last_in_both_directions', () => {
    const list = [
      ex('r', 'Aaa', '', null, ['roto']),
      ex('b', 'Bbb', 'X', 'easy'),
      ex('c', 'Ccc', 'X', 'medium'),
    ]
    expect(sortExercises(list, 'title', 'asc').map((e) => e.id)).toEqual(['b', 'c', 'r'])
    expect(sortExercises(list, 'title', 'desc').map((e) => e.id)).toEqual(['c', 'b', 'r'])
  })

  it('sorts_by_best_score_with_unattempted_last', () => {
    const list = [
      ex('n', 'N', 'X', 'easy'),
      ex('b', 'B', 'X', 'easy'),
      ex('a', 'A', 'X', 'easy'),
      ex('c', 'C', 'X', 'easy'),
    ]
    const scores = new Map([
      ['a', 40],
      ['b', 100],
      ['c', 40],
    ])
    expect(sortExercises(list, 'score', 'asc', scores).map((e) => e.id)).toEqual(['a', 'c', 'b', 'n'])
    expect(sortExercises(list, 'score', 'desc', scores).map((e) => e.id)).toEqual(['b', 'c', 'a', 'n'])
  })

  it('sorts_by_max_time_asc_and_desc', () => {
    const list = [
      ex('a', 'A', 'T', 'medium', [], 30),
      ex('b', 'B', 'T', 'easy', [], 10),
      ex('c', 'C', 'T', 'hard', [], 45),
    ]
    expect(sortExercises(list, 'time', 'asc').map((e) => e.id)).toEqual(['b', 'a', 'c'])
    expect(sortExercises(list, 'time', 'desc').map((e) => e.id)).toEqual(['c', 'a', 'b'])
  })

  it('sort_does_not_mutate_the_input', () => {
    const list = [ex('b', 'B', 'X', 'easy'), ex('a', 'A', 'X', 'easy')]
    const copy = [...list]
    sortExercises(list, 'title', 'asc')
    expect(list).toEqual(copy)
  })

  it('unique_topics_sorted_without_empty', () => {
    const list = [
      ex('a', 'A', 'Cadenas', 'easy'),
      ex('b', 'B', '', null),
      ex('c', 'C', 'Arreglos', 'easy'),
      ex('d', 'D', 'Cadenas', 'medium'),
    ]
    expect(topics(list)).toEqual(['Arreglos', 'Cadenas'])
  })
})
