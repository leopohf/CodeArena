// Valores tal como están en exercise.yaml (en inglés).
export type Dificultad = 'easy' | 'medium' | 'hard'

export interface ResumenEjercicio {
  id: string
  titulo: string
  tema: string
  dificultad: Dificultad | null
  numCasos: number
  errores: string[]
}

export interface Config {
  exercisesFolder: string
}

export interface ErrorApp {
  tipo: 'io' | 'config'
  mensaje: string
}

export const ETIQUETA_DIFICULTAD: Record<Dificultad, string> = {
  easy: 'Fácil',
  medium: 'Media',
  hard: 'Difícil',
}
