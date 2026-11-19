// Values exactly as they appear in exercise.yaml (in English).
export type Difficulty = 'easy' | 'medium' | 'hard'

export type Language = 'java' | 'typescript'

export interface ExerciseSummary {
  id: string
  title: string
  topic: string
  difficulty: Difficulty | null
  numCases: number
  errors: string[]
}

export interface ExerciseDetail {
  id: string
  title: string
  topic: string
  difficulty: Difficulty
  statement: string
}

export interface Config {
  exercisesFolder: string
  language: Language
}

export interface AppErrorPayload {
  kind: 'io' | 'config' | 'validation'
  message: string
}

export const DIFFICULTY_LABEL: Record<Difficulty, string> = {
  easy: 'Fácil',
  medium: 'Media',
  hard: 'Difícil',
}

export const LANGUAGE_LABEL: Record<Language, string> = {
  java: 'Java',
  typescript: 'TypeScript',
}

export const SOLUTION_FILE: Record<Language, string> = {
  java: 'Solution.java',
  typescript: 'solution.ts',
}
