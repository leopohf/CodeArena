import { expect, test } from './fixtures/app'

test.describe('Lista de ejercicios', () => {
  test('muestra los ejercicios, su estado y el resumen', async ({ app, page }) => {
    await app.open()

    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    await expect(page.getByText('Mostrando 4 de 4 ejercicios')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Suma de dos' })).toBeVisible()

    const twoSum = page.getByRole('row').filter({ hasText: 'Suma de dos' })
    await expect(twoSum.getByRole('img', { name: 'Resuelto' })).toBeVisible()
    await expect(twoSum).toContainText('100')
    const reverse = page.getByRole('row').filter({ hasText: 'Invertir cadena' })
    await expect(reverse.getByRole('img', { name: 'Intentado' })).toBeVisible()
    const paths = page.getByRole('row').filter({ hasText: 'Caminos en grafo' })
    await expect(paths.getByRole('img', { name: 'Sin intentar' })).toBeVisible()
  })

  test('la barra lateral marca la sección abierta', async ({ app, page }) => {
    await app.open()
    const nav = page.getByRole('navigation', { name: 'Navegación principal' })
    await expect(nav.getByText('CodeArena')).toBeVisible()
    await expect(nav.getByRole('link', { name: 'Ejercicios' })).toHaveAttribute('aria-current', 'page')

    await nav.getByRole('link', { name: 'Mi progreso' }).click()
    await expect(nav.getByRole('link', { name: 'Mi progreso' })).toHaveAttribute('aria-current', 'page')
    await expect(nav.getByRole('link', { name: 'Ejercicios' })).not.toHaveAttribute('aria-current', 'page')
  })

  test('filtra por texto, tema y complejidad', async ({ app, page }) => {
    await app.open()
    const search = page.getByRole('searchbox', { name: 'Buscar ejercicio' })

    await search.fill('cadena')
    await expect(page.getByText('Mostrando 1 de 4 ejercicios')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Invertir cadena' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Suma de dos' })).toBeHidden()

    await search.fill('')
    await page.getByLabel('Tema').selectOption('Grafos')
    await expect(page.getByText('Mostrando 1 de 4 ejercicios')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Caminos en grafo' })).toBeVisible()

    await page.getByLabel('Complejidad').selectOption('easy')
    await expect(page.getByText('No hay ejercicios con estos filtros.')).toBeVisible()
  })

  test('ordena por columna y deja al final los que tienen errores', async ({ app, page }) => {
    await app.open()
    const header = page.getByRole('columnheader', { name: 'Ejercicio' })
    const titles = page.locator('tbody tr:not(.error-row) td:nth-child(2) .title > :first-child')

    await header.getByRole('button').click()
    await expect(header).toHaveAttribute('aria-sort', 'ascending')
    await expect(titles).toHaveText(['Caminos en grafo', 'Invertir cadena', 'Suma de dos', 'broken'])

    await header.getByRole('button').click()
    await expect(header).toHaveAttribute('aria-sort', 'descending')
    await expect(titles).toHaveText(['Suma de dos', 'Invertir cadena', 'Caminos en grafo', 'broken'])
  })

  test('muestra el tiempo máximo y ordena por él', async ({ app, page }) => {
    await app.open()
    const header = page.getByRole('columnheader', { name: 'Tiempo máx.' })
    const times = page.locator('tbody tr:not(.error-row) td:nth-child(5)')

    await header.getByRole('button').click()
    await expect(header).toHaveAttribute('aria-sort', 'ascending')
    await expect(times).toHaveText(['10 min', '30 min', '45 min', '—'])

    await header.getByRole('button').click()
    await expect(header).toHaveAttribute('aria-sort', 'descending')
    await expect(times).toHaveText(['45 min', '30 min', '10 min', '—'])
  })

  test('abrir un ejercicio muestra el diálogo de inicio en modo libre', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Invertir cadena' }).click()

    const dialog = page.getByRole('dialog', { name: 'Invertir cadena' })
    await expect(dialog.getByRole('radio', { name: /Sin límite de tiempo/ })).toBeChecked()
    await expect(dialog.getByRole('radio', { name: /Sin límite de tiempo/ })).toBeFocused()
    await expect(dialog.getByRole('group', { name: 'Minutos' })).toBeHidden()

    await dialog.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Invertir cadena', level: 1 })).toBeVisible()
  })

  test('el modo con tiempo ofrece los minutos hasta el máximo', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Invertir cadena' }).click()
    const dialog = page.getByRole('dialog', { name: 'Invertir cadena' })

    await dialog.getByRole('radio', { name: /Con tiempo límite/ }).check()
    const minutes = dialog.getByRole('group', { name: 'Minutos' }).getByRole('button')
    await expect(minutes).toHaveText(['10 min', '15 min', '20 min', '30 min (máx.)'])
    await expect(dialog.getByRole('button', { name: '30 min (máx.)' })).toHaveAttribute('aria-pressed', 'true')

    await dialog.getByRole('button', { name: '20 min', exact: true }).click()
    await expect(dialog.getByRole('button', { name: '20 min', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await dialog.getByRole('button', { name: 'Comenzar · 20 min' }).click()
    await expect(page.getByRole('heading', { name: 'Invertir cadena', level: 1 })).toBeVisible()
  })

  test('Shift+Tab no sale del diálogo tras pulsar su fondo', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Invertir cadena' }).click()
    const dialog = page.getByRole('dialog', { name: 'Invertir cadena' })

    await dialog.getByText('¿Cómo quieres resolverlo?').click()
    await page.keyboard.press('Shift+Tab')
    await expect(dialog.getByRole('button', { name: 'Comenzar', exact: true })).toBeFocused()
  })

  test('cancelar o Escape cierran el diálogo y devuelven el foco', async ({ app, page }) => {
    await app.open()
    const title = page.getByRole('button', { name: 'Invertir cadena' })
    const dialog = page.getByRole('dialog', { name: 'Invertir cadena' })

    await title.click()
    await dialog.getByRole('button', { name: 'Cancelar' }).click()
    await expect(dialog).toBeHidden()
    await expect(title).toBeFocused()

    await title.click()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
    await expect(title).toBeFocused()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
  })

  test('un ejercicio con errores no se abre y muestra sus detalles', async ({ app, page }) => {
    await app.open()
    const row = page.getByRole('row').filter({ hasText: 'broken' })

    await expect(row.getByText('Con errores')).toBeVisible()
    await expect(row.getByRole('button', { name: 'broken' })).toHaveCount(0)
    const message = page.getByText('exercise.yaml: falta el campo "title"')
    await expect(message).toBeHidden()

    await row.getByRole('button', { name: 'Ver detalles' }).click()
    await expect(message).toBeVisible()
    await row.getByRole('button', { name: 'Ocultar detalles' }).click()
    await expect(message).toBeHidden()
  })

  test('avisa si falta el entorno y el aviso se puede cerrar', async ({ app, page }) => {
    await app.open((s) => {
      s.environment.java = { state: 'missing', path: null, version: null, required: '17', message: '' }
    })
    const banner = page.getByRole('status').filter({ hasText: 'Falta un JDK' })

    await expect(banner).toContainText('no podrás ejecutar soluciones en Java')
    await page.getByRole('button', { name: 'Cerrar aviso' }).click()
    await expect(banner).toBeHidden()
  })

  test('el aviso del entorno abre Ajustes › Entorno', async ({ app, page }) => {
    await app.open((s) => {
      s.environment.node = { state: 'outdated', path: '/usr/bin/node', version: '18.0.0', required: '22.18', message: '' }
    })

    await page.getByRole('button', { name: 'Configurar entorno' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await expect(dialog.getByRole('button', { name: 'Entorno' })).toHaveAttribute('aria-current', 'page')
  })

  test('muestra el error si no se pueden cargar los ejercicios', async ({ app, page }) => {
    await app.open((s) => {
      s.failures.exercises_list = { kind: 'io', message: 'Permiso denegado' }
    })

    await expect(page.getByRole('alert')).toHaveText('No se pudieron cargar los ejercicios: Permiso denegado')
  })

  test('avisa cuando la carpeta no tiene ejercicios', async ({ app, page }) => {
    await app.open((s) => {
      s.exercises = []
    })

    await expect(page.getByText('No hay ejercicios en /Users/test/Documents/CodeArena.')).toBeVisible()
  })
})
