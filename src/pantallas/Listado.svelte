<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import InsigniaDificultad from '../componentes/InsigniaDificultad.svelte'
  import { listarEjercicios, obtenerConfig } from '../lib/api'
  import { filtrar, ordenar, temas, type Columna } from '../lib/listado'
  import type { Dificultad, ErrorApp, ResumenEjercicio } from '../lib/tipos'

  const COLUMNAS: { clave: Columna; etiqueta: string; derecha?: boolean }[] = [
    { clave: 'titulo', etiqueta: 'Ejercicio' },
    { clave: 'tema', etiqueta: 'Tema' },
    { clave: 'dificultad', etiqueta: 'Complejidad' },
    { clave: 'puntuacion', etiqueta: 'Mejor puntuación', derecha: true },
  ]

  let ejercicios = $state<ResumenEjercicio[] | null>(null)
  let carpeta = $state('')
  let error = $state<string | null>(null)

  let texto = $state('')
  let tema = $state<string | null>(null)
  let dificultad = $state<Dificultad | null>(null)
  let columna = $state<Columna>('dificultad')
  let direccion = $state<'asc' | 'desc'>('asc')
  const desplegados = new SvelteSet<string>()

  const todos = $derived(ejercicios ?? [])
  const temasDisponibles = $derived(temas(todos))
  const visibles = $derived(ordenar(filtrar(todos, { texto, tema, dificultad }), columna, direccion))

  Promise.all([listarEjercicios(), obtenerConfig()])
    .then(([lista, config]) => {
      ejercicios = lista
      carpeta = config.carpetaEjercicios
    })
    .catch((e: ErrorApp) => {
      error = e.mensaje ?? String(e)
    })

  function elegirColumna(clave: Columna) {
    direccion = clave === columna && direccion === 'asc' ? 'desc' : 'asc'
    columna = clave
  }

  function alternarDetalles(id: string) {
    if (desplegados.has(id)) desplegados.delete(id)
    else desplegados.add(id)
  }
</script>

<main>
  <header>
    <div class="titulos">
      <h1>Ejercicios</h1>
      <p>Elige un problema, escribe tu solución y pásala por los casos de prueba.</p>
    </div>
    <div class="filtros">
      <label class="campo">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <circle cx="11" cy="11" r="7" /><line x1="21" y1="21" x2="16.5" y2="16.5" />
        </svg>
        <span class="oculto">Buscar ejercicio</span>
        <input type="search" placeholder="Buscar ejercicio" bind:value={texto} />
      </label>
      <label class="campo">
        Tema
        <select bind:value={tema}>
          <option value={null}>Todos</option>
          {#each temasDisponibles as t (t)}
            <option value={t}>{t}</option>
          {/each}
        </select>
      </label>
      <label class="campo">
        Complejidad
        <select bind:value={dificultad}>
          <option value={null}>Todas</option>
          <option value="facil">Fácil</option>
          <option value="media">Media</option>
          <option value="dificil">Difícil</option>
        </select>
      </label>
    </div>
  </header>

  {#if error}
    <p class="aviso error" role="alert">No se pudieron cargar los ejercicios: {error}</p>
  {:else if ejercicios === null}
    <p class="aviso">Cargando ejercicios…</p>
  {:else if ejercicios.length === 0}
    <p class="aviso">No hay ejercicios en <code>{carpeta}</code>.</p>
  {:else}
    <div class="resumen">
      <span>Mostrando {visibles.length} de {todos.length} ejercicios</span>
      <span>0 de {todos.length} resueltos</span>
    </div>

    <div class="tabla">
      <table>
        <colgroup>
          <col class="c-estado" />
          <col />
          <col class="c-tema" />
          <col class="c-complejidad" />
          <col class="c-puntuacion" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col" class="estado">Estado</th>
            {#each COLUMNAS as c (c.clave)}
              {@const activa = c.clave === columna}
              <th
                scope="col"
                class:derecha={c.derecha}
                aria-sort={activa ? (direccion === 'asc' ? 'ascending' : 'descending') : 'none'}
              >
                <button type="button" class:activa onclick={() => elegirColumna(c.clave)}>
                  {c.etiqueta}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    {#if !activa}
                      <polyline points="7 9 12 4 17 9" /><polyline points="7 15 12 20 17 15" />
                    {:else if direccion === 'asc'}
                      <polyline points="6 15 12 9 18 15" />
                    {:else}
                      <polyline points="6 9 12 15 18 9" />
                    {/if}
                  </svg>
                </button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each visibles as e (e.id)}
            {@const conErrores = e.errores.length > 0}
            <tr>
              <td class="estado">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" role="img" aria-label="Sin intentar">
                  <circle cx="12" cy="12" r="8" />
                </svg>
              </td>
              <td>
                <div class="titulo">
                  <span>{e.titulo}</span>
                  {#if conErrores}
                    <span class="con-errores">Con errores</span>
                    <button
                      type="button"
                      class="detalles"
                      aria-expanded={desplegados.has(e.id)}
                      aria-controls="errores-{e.id}"
                      onclick={() => alternarDetalles(e.id)}
                    >
                      {desplegados.has(e.id) ? 'Ocultar detalles' : 'Ver detalles'}
                    </button>
                  {/if}
                </div>
              </td>
              <td class="suave">{e.tema}</td>
              <td>
                {#if e.dificultad}<InsigniaDificultad dificultad={e.dificultad} />{/if}
              </td>
              <td class="derecha mono">—</td>
            </tr>
            {#if conErrores && desplegados.has(e.id)}
              <tr class="fila-errores">
                <td></td>
                <td colspan="4">
                  <ul id="errores-{e.id}">
                    {#each e.errores as mensaje, i (i)}
                      <li>{mensaje}</li>
                    {/each}
                  </ul>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
      {#if visibles.length === 0}
        <p class="vacio">No hay ejercicios con estos filtros.</p>
      {/if}
    </div>
  {/if}
</main>

<style>
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 40px 48px;
    display: flex;
    flex-direction: column;
    gap: 28px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .titulos {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h1 {
    margin: 0;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .titulos p {
    margin: 0;
    color: var(--text-muted);
    font-size: 15px;
  }
  .filtros {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
  }
  .campo {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 6px 0 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text-muted);
  }
  .campo input {
    width: 200px;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
  }
  .campo select {
    min-height: 40px;
    border: 0;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-weight: 600;
  }
  .oculto {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .resumen {
    display: flex;
    justify-content: space-between;
    color: var(--text-muted);
  }
  .aviso {
    margin: 0;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text-muted);
  }
  .aviso.error {
    background: var(--err-bg);
    color: var(--err-text);
    border-color: transparent;
  }
  .tabla {
    overflow-x: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  /* Anchos fijos: desplegar los errores de una fila no mueve las columnas. */
  table {
    width: 100%;
    min-width: 760px;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .c-estado {
    width: 96px;
  }
  .c-tema {
    width: 200px;
  }
  .c-complejidad {
    width: 180px;
  }
  .c-puntuacion {
    width: 220px;
  }
  thead tr {
    text-align: left;
    color: var(--text-muted);
  }
  th {
    padding: 6px 12px;
    font-weight: 600;
    border-bottom: 1px solid var(--border);
  }
  th.estado {
    padding: 14px 20px;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  th button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 40px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    cursor: pointer;
  }
  th button svg {
    color: var(--text-faint);
  }
  th button.activa {
    background: var(--selected);
    color: var(--text);
  }
  th button.activa svg {
    color: var(--accent);
  }
  tbody tr {
    border-bottom: 1px solid var(--divider);
  }
  td {
    padding: 0 20px;
    height: 56px;
  }
  td.estado {
    color: var(--text-faint);
  }
  .derecha {
    text-align: right;
  }
  .suave {
    color: var(--text-muted);
  }
  .mono {
    font-family: var(--font-mono);
    color: var(--text-soft);
  }
  .titulo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    font-weight: 600;
  }
  .con-errores {
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--err-bg);
    color: var(--err-text);
    font-size: 12px;
  }
  .detalles {
    min-height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: transparent;
    color: var(--text-soft);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .fila-errores td {
    height: auto;
    padding-bottom: 16px;
  }
  .fila-errores ul {
    margin: 0;
    padding-left: 18px;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--err-text);
    white-space: pre-wrap;
  }
  .vacio {
    margin: 0;
    padding: 32px;
    text-align: center;
    color: var(--text-muted);
  }
</style>
