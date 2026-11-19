import type { Dificultad, ResumenEjercicio } from './tipos'

export type Columna = 'titulo' | 'tema' | 'dificultad' | 'puntuacion'

export interface Filtros {
  texto: string
  tema: string | null
  dificultad: Dificultad | null
}

const RANGO_DIFICULTAD: Record<Dificultad, number> = { facil: 0, media: 1, dificil: 2 }

export function normalizar(s: string): string {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()
}

export function filtrar(lista: ResumenEjercicio[], f: Filtros): ResumenEjercicio[] {
  const texto = normalizar(f.texto)
  return lista.filter(
    (e) =>
      (texto === '' || normalizar(e.titulo).includes(texto)) &&
      (f.tema === null || e.tema === f.tema) &&
      (f.dificultad === null || e.dificultad === f.dificultad),
  )
}

function porTitulo(a: ResumenEjercicio, b: ResumenEjercicio): number {
  return a.titulo.localeCompare(b.titulo, 'es')
}

function comparar(a: ResumenEjercicio, b: ResumenEjercicio, col: Columna): number {
  switch (col) {
    case 'titulo':
    case 'puntuacion': // sin puntuaciones hasta la fase 6: desempate por título
      return porTitulo(a, b)
    case 'tema':
      return a.tema.localeCompare(b.tema, 'es') || porTitulo(a, b)
    case 'dificultad': {
      const ra = a.dificultad === null ? 3 : RANGO_DIFICULTAD[a.dificultad]
      const rb = b.dificultad === null ? 3 : RANGO_DIFICULTAD[b.dificultad]
      return ra - rb || porTitulo(a, b)
    }
  }
}

export function ordenar(
  lista: ResumenEjercicio[],
  col: Columna,
  dir: 'asc' | 'desc',
): ResumenEjercicio[] {
  const signo = dir === 'asc' ? 1 : -1
  return [...lista].sort((a, b) => {
    const ea = a.errores.length > 0
    const eb = b.errores.length > 0
    if (ea !== eb) return ea ? 1 : -1
    return signo * comparar(a, b, col)
  })
}

export function temas(lista: ResumenEjercicio[]): string[] {
  return [...new Set(lista.map((e) => e.tema).filter((t) => t !== ''))].sort((a, b) =>
    a.localeCompare(b, 'es'),
  )
}
