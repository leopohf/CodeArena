export type Dificultad = 'facil' | 'media' | 'dificil'

export interface ResumenEjercicio {
  id: string
  titulo: string
  tema: string
  dificultad: Dificultad | null
  numCasos: number
  errores: string[]
}

export interface Config {
  carpetaEjercicios: string
}

export interface ErrorApp {
  tipo: 'io' | 'config' | 'validacion'
  mensaje: string
}

export const ETIQUETA_DIFICULTAD: Record<Dificultad, string> = {
  facil: 'Fácil',
  media: 'Media',
  dificil: 'Difícil',
}
