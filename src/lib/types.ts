// Values exactly as they appear in exercise.yaml (in English).
export type Difficulty = 'easy' | 'medium' | 'hard'

export interface ExerciseSummary {
  id: string
  title: string
  topic: string
  difficulty: Difficulty | null
  numCases: number
  errors: string[]
}

export interface Config {
  exercisesFolder: string
}

export interface AppErrorPayload {
  kind: 'io' | 'config'
  message: string
}

export const DIFFICULTY_LABEL: Record<Difficulty, string> = {
  easy: 'Fácil',
  medium: 'Media',
  hard: 'Difícil',
}
