import { expect, test } from './fixtures/app'

test.describe('Ajustes', () => {
  test('se abren desde la barra lateral y se cierran con Escape', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()

    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await expect(dialog.getByText('/Users/test/Documents/CodeArena')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
  })

  test('el atajo de teclado los abre', async ({ app, page }) => {
    await app.open()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    await page.keyboard.press('ControlOrMeta+Comma')

    await expect(page.getByRole('dialog', { name: 'Ajustes' })).toBeVisible()
  })

  test('guarda el nombre y Mi progreso lo muestra', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })

    const name = dialog.getByLabel('Tu nombre')
    await expect(name).toHaveValue('Ana')
    await name.fill('Beatriz')
    await name.press('Enter')
    await expect(dialog.getByRole('status')).toHaveText('Guardado')
    expect((await app.calls('config_set_name'))[0].args).toEqual({ name: 'Beatriz' })

    await dialog.getByRole('button', { name: 'Cerrar ajustes' }).click()
    await page.getByRole('link', { name: 'Mi progreso' }).click()
    await expect(page.getByRole('heading', { name: 'Beatriz', level: 1 })).toBeVisible()
  })

  test('cambia de sección', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })

    for (const section of ['Apariencia', 'Entorno', 'IA', 'General']) {
      await dialog.getByRole('button', { name: section, exact: true }).click()
      await expect(dialog.getByRole('heading', { name: section, level: 3 })).toBeVisible()
    }
  })
})

test.describe('Mi progreso', () => {
  test('muestra las estadísticas y el historial', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await expect(page.getByRole('link', { name: 'Mi progreso' })).toHaveAttribute('aria-current', 'page')
    await expect(page.getByRole('heading', { name: 'Ana', level: 1 })).toBeVisible()
    await expect(page.getByText('Envíos realizados')).toBeVisible()
    const results = page.getByRole('region', { name: 'Resultados de mis ejercicios' })
    await expect(results.getByText('Suma de dos')).toBeVisible()
    await expect(results.getByText('Invertir cadena')).toBeVisible()
  })

  test('sin envíos lo indica', async ({ app, page }) => {
    await app.open((s) => {
      s.progress.submissions = []
    })
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await expect(page.getByText('Todavía no has enviado ninguna solución.')).toBeVisible()
  })

  test('exporta el progreso en JSON', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await page.getByRole('button', { name: 'Exportar' }).click()
    await page.getByRole('menuitem', { name: 'JSON' }).click()
    await expect(page.getByRole('status')).toHaveText('Guardado en /Users/test/Downloads/progreso.json')
    expect((await app.calls('progress_export'))[0].args).toEqual({ format: 'json' })
  })

  test('el menú de exportar se cierra con Escape', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await page.getByRole('button', { name: 'Exportar' }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toBeHidden()
  })
})
