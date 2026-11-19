import { describe, expect, it } from 'vitest'
import { filtrar, ordenar, temas, type Filtros } from './listado'
import type { Dificultad, ResumenEjercicio } from './tipos'

function ej(
  id: string,
  titulo: string,
  tema: string,
  dificultad: Dificultad | null,
  errores: string[] = [],
): ResumenEjercicio {
  return { id, titulo, tema, dificultad, numCasos: 1, errores }
}

const sinFiltros: Filtros = { texto: '', tema: null, dificultad: null }

describe('listado', () => {
  it('filtra_ignorando_tildes_y_mayusculas', () => {
    const lista = [ej('a', 'Búsqueda binaria', 'Arreglos', 'media'), ej('b', 'Suma', 'Matemática', 'facil')]
    const r = filtrar(lista, { ...sinFiltros, texto: 'BUSQUEDA' })
    expect(r.map((e) => e.id)).toEqual(['a'])
  })

  it('filtra_por_tema_y_dificultad_combinados', () => {
    const lista = [
      ej('a', 'A', 'Arreglos', 'facil'),
      ej('b', 'B', 'Arreglos', 'media'),
      ej('c', 'C', 'Cadenas', 'media'),
    ]
    const r = filtrar(lista, { texto: '', tema: 'Arreglos', dificultad: 'media' })
    expect(r.map((e) => e.id)).toEqual(['b'])
  })

  it('filtro_vacio_devuelve_todo', () => {
    const lista = [ej('a', 'A', 'X', 'facil'), ej('b', 'B', 'Y', null)]
    expect(filtrar(lista, sinFiltros)).toEqual(lista)
  })

  it('ordena_por_dificultad_asc_y_desc', () => {
    const lista = [
      ej('d', 'D', 'X', 'dificil'),
      ej('f', 'F', 'X', 'facil'),
      ej('m', 'M', 'X', 'media'),
    ]
    expect(ordenar(lista, 'dificultad', 'asc').map((e) => e.id)).toEqual(['f', 'm', 'd'])
    expect(ordenar(lista, 'dificultad', 'desc').map((e) => e.id)).toEqual(['d', 'm', 'f'])
  })

  it('ordena_titulos_con_tildes_en_espanol', () => {
    const lista = [ej('b', 'Búsqueda', 'X', 'facil'), ej('a', 'Árboles', 'X', 'facil')]
    expect(ordenar(lista, 'titulo', 'asc').map((e) => e.id)).toEqual(['a', 'b'])
  })

  it('ejercicios_con_errores_van_al_final_en_ambas_direcciones', () => {
    const lista = [
      ej('r', 'Aaa', '', null, ['roto']),
      ej('b', 'Bbb', 'X', 'facil'),
      ej('c', 'Ccc', 'X', 'media'),
    ]
    expect(ordenar(lista, 'titulo', 'asc').map((e) => e.id)).toEqual(['b', 'c', 'r'])
    expect(ordenar(lista, 'titulo', 'desc').map((e) => e.id)).toEqual(['c', 'b', 'r'])
  })

  it('ordenar_no_muta_la_entrada', () => {
    const lista = [ej('b', 'B', 'X', 'facil'), ej('a', 'A', 'X', 'facil')]
    const copia = [...lista]
    ordenar(lista, 'titulo', 'asc')
    expect(lista).toEqual(copia)
  })

  it('temas_unicos_ordenados_sin_vacios', () => {
    const lista = [
      ej('a', 'A', 'Cadenas', 'facil'),
      ej('b', 'B', '', null),
      ej('c', 'C', 'Arreglos', 'facil'),
      ej('d', 'D', 'Cadenas', 'media'),
    ]
    expect(temas(lista)).toEqual(['Arreglos', 'Cadenas'])
  })
})
