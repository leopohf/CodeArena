import { expect, test } from './fixtures/app'

test.describe('settings', () => {
  test('open from the sidebar and close with Escape', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()

    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await expect(dialog.getByText('/Users/test/Documents/CodeArena')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
  })

  test('the keyboard shortcut opens them', async ({ app, page }) => {
    await app.open()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    await page.keyboard.press('ControlOrMeta+Comma')

    await expect(page.getByRole('dialog', { name: 'Ajustes' })).toBeVisible()
  })

  test('saves the name and the progress screen shows it', async ({ app, page }) => {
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

  test('switches section', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })

    for (const section of ['Apariencia', 'Entorno', 'IA', 'General']) {
      await dialog.getByRole('button', { name: section, exact: true }).click()
      await expect(dialog.getByRole('heading', { name: section, level: 3 })).toBeVisible()
    }
  })

  test('saves the name on blur, also when closing', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })

    const name = dialog.getByLabel('Tu nombre')
    await expect(name).toHaveValue('Ana')
    await name.fill('Carlos')
    await dialog.getByRole('button', { name: 'Cerrar ajustes' }).click()

    await expect(dialog).toBeHidden()
    await expect.poll(async () => await app.calls('config_set_name')).toEqual([
      { cmd: 'config_set_name', args: { name: 'Carlos' } },
    ])
  })

  test('changing the folder reloads the list', async ({ app, page }) => {
    await app.open((s) => {
      s.picked.config_pick_exercises_folder = { exercisesFolder: '/tmp/ejercicios' }
    })
    await expect(page.getByText('Mostrando 4 de 4 ejercicios')).toBeVisible()

    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Cambiar…' }).click()

    await expect(dialog.getByText('/tmp/ejercicios')).toBeVisible()
    await expect.poll(async () => (await app.calls('exercises_list')).length).toBe(2)
  })

  test('theme, font and size apply at once', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Apariencia', exact: true }).click()

    await dialog.getByText('Claro', { exact: true }).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')

    await dialog.getByLabel('Tamaño').selectOption('18')
    await expect.poll(() => page.evaluate(() => document.documentElement.style.getPropertyValue('--code-size'))).toBe('18px')

    await dialog.getByLabel('Fuente del código').selectOption('system')
    await expect
      .poll(() => page.evaluate(() => document.documentElement.style.getPropertyValue('--font-mono')))
      .toMatch(/^ui-monospace/)
  })

  test('a failed appearance save is reverted', async ({ app, page }) => {
    await app.open((s) => {
      s.failures.config_set_appearance = { kind: 'io', message: 'Error al guardar' }
    })
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Apariencia', exact: true }).click()

    await dialog.getByText('Claro', { exact: true }).click()
    await expect(dialog.getByRole('alert')).toHaveText('Error al guardar')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  })

  test('chooses and clears the shell', async ({ app, page }) => {
    await app.open((s) => {
      s.picked.config_pick_shell = {
        appearance: { ...s.config.appearance, shell: '/bin/fish' },
      }
    })
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Apariencia', exact: true }).click()

    await dialog.getByRole('button', { name: 'Elegir…' }).click()
    await expect(dialog.getByText('/bin/fish')).toBeVisible()

    await dialog.getByRole('button', { name: 'Usar el predeterminado' }).click()
    await expect(dialog.getByText('El predeterminado de tu sistema')).toBeVisible()
  })

  test('the AI model is required for compatible servers', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'IA', exact: true }).click()

    await dialog.getByLabel('Proveedor').selectOption('openai')
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click()

    await expect(dialog.getByRole('alert')).toHaveText('Indica el modelo.')
    expect(await app.calls('config_set_ai')).toHaveLength(0)
  })

  test('tests the connection after saving', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'IA', exact: true }).click()

    await dialog.getByLabel('Modelo').fill('claude-haiku-4-5')
    await dialog.getByRole('button', { name: 'Probar conexión' }).click()

    await expect(dialog.getByRole('status').filter({ hasText: 'Conexión correcta' })).toHaveText('✓ Conexión correcta')
    const names = (await app.calls()).map((c) => c.cmd)
    expect(names.indexOf('config_set_ai')).toBeGreaterThan(-1)
    expect(names.indexOf('config_set_ai')).toBeLessThan(names.indexOf('ai_test_connection'))
  })

  test('the key leaves the field once saved', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'IA', exact: true }).click()

    const key = dialog.getByLabel('Clave de API')
    await key.fill('sk-secret')
    await dialog.getByRole('button', { name: 'Guardar clave' }).click()

    await expect(key).toHaveValue('')
    await expect(dialog.getByRole('status')).toHaveText('Clave guardada')
    await expect(dialog.getByText('Configurada', { exact: true })).toBeVisible()

    await dialog.getByRole('button', { name: 'Borrar clave' }).click()
    await expect(dialog.getByText('Sin configurar', { exact: true })).toBeVisible()
  })

  test('Tab stays inside the dialog', async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    const close = dialog.getByRole('button', { name: 'Cerrar ajustes' })
    const name = dialog.getByLabel('Tu nombre')

    await expect(name).toHaveValue('Ana')
    await expect(close).toBeFocused()
    await page.keyboard.press('Shift+Tab')
    await expect(name).toBeFocused()
    await page.keyboard.press('Tab')
    await expect(close).toBeFocused()
  })
})

test.describe('environment settings', () => {
  test('Escape closes only the confirmation', async ({ app, page }) => {
    await app.open((s) => {
      s.environment.java = { state: 'missing', path: null, version: null, required: '17', message: 'No se encontró un JDK.' }
    })
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Entorno', exact: true }).click()

    await dialog.getByRole('button', { name: 'Instalar…' }).click()
    const confirm = dialog.getByRole('alertdialog', { name: '¿Instalar lo que falta?' })
    await expect(confirm).toBeVisible()
    await expect(confirm).toContainText('brew install java')
    await expect(confirm.getByRole('button', { name: 'Cancelar' })).toBeFocused()

    await page.keyboard.press('Escape')
    await expect(confirm).toBeHidden()
    await expect(dialog).toBeVisible()
  })

  test('settings cannot close while a script runs', async ({ app, page }) => {
    await app.open((s) => {
      s.environment.java = { state: 'missing', path: null, version: null, required: '17', message: 'No se encontró un JDK.' }
    })
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Entorno', exact: true }).click()
    await dialog.getByRole('button', { name: 'Instalar…' }).click()
    await dialog.getByRole('button', { name: 'Ejecutar' }).click()

    await expect.poll(async () => (await app.calls('pty_spawn_script')).length).toBe(1)
    const spawn = (await app.calls('pty_spawn_script'))[0]
    expect(spawn.args).toMatchObject({ script: 'install', tool: 'java' })

    const close = dialog.getByRole('button', { name: 'Cerrar ajustes' })
    await expect(close).toBeDisabled()

    await page.mouse.click(5, 5)
    await dialog.getByRole('button', { name: 'Entorno', exact: true }).focus()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeVisible()
    expect(await app.calls('pty_kill')).toHaveLength(0)

    const beforeStatus = (await app.calls('environment_status')).length
    const exitCh = (spawn.args.onExit as { channel: number }).channel
    await page.evaluate((id) => window.__mock.send(id, 0), exitCh)

    await expect(close).toBeEnabled()
    await expect.poll(async () => (await app.calls('environment_status')).length).toBeGreaterThan(beforeStatus)
  })

  test('chooses and clears a JDK', async ({ app, page }) => {
    await app.open((s) => {
      s.environment.java = { state: 'missing', path: null, version: null, required: '17', message: 'No se encontró un JDK.' }
      s.picked.config_pick_java_home = { javaHome: '/Library/Java/Home' }
    })
    await page.getByRole('button', { name: 'Ajustes' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await dialog.getByRole('button', { name: 'Entorno', exact: true }).click()

    await dialog.getByRole('button', { name: 'Usar otro JDK…' }).click()
    const clear = dialog.getByRole('button', { name: 'Quitar ruta elegida' })
    await expect(clear).toBeVisible()
    await clear.click()

    expect(await app.calls('config_clear_tool_path')).toEqual([
      { cmd: 'config_clear_tool_path', args: { tool: 'java' } },
    ])
    await expect(clear).toBeHidden()
  })
})

test.describe('progress', () => {
  test('shows the statistics and the history', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await expect(page.getByRole('link', { name: 'Mi progreso' })).toHaveAttribute('aria-current', 'page')
    await expect(page.getByRole('heading', { name: 'Ana', level: 1 })).toBeVisible()
    await expect(page.getByText('Envíos realizados')).toBeVisible()
    const results = page.getByRole('region', { name: 'Resultados de mis ejercicios' })
    await expect(results.getByText('Suma de dos')).toBeVisible()
    await expect(results.getByText('Invertir cadena')).toBeVisible()
  })

  test('says so when there are no submissions', async ({ app, page }) => {
    await app.open((s) => {
      s.progress.submissions = []
    })
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await expect(page.getByText('Todavía no has enviado ninguna solución.')).toBeVisible()
  })

  test('exports the progress as JSON', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await page.getByRole('button', { name: 'Exportar' }).click()
    await page.getByRole('menuitem', { name: 'JSON' }).click()
    await expect(page.getByRole('status')).toHaveText('Guardado en /Users/test/Downloads/progreso.json')
    expect((await app.calls('progress_export'))[0].args).toEqual({ format: 'json' })
  })

  test('the export menu closes with Escape', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await page.getByRole('button', { name: 'Exportar' }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toBeHidden()
  })

  test('the export menu works with the keyboard', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    const trigger = page.getByRole('button', { name: 'Exportar' })
    await trigger.click()
    await expect(page.getByRole('menuitem', { name: 'JSON' })).toBeFocused()

    await page.keyboard.press('ArrowDown')
    await expect(page.getByRole('menuitem', { name: 'YAML' })).toBeFocused()

    await page.keyboard.press('ArrowDown')
    await expect(page.getByRole('menuitem', { name: 'JSON' })).toBeFocused()

    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toBeHidden()
    await expect(trigger).toBeFocused()
  })

  test('a click outside closes the export menu', async ({ app, page }) => {
    await app.open()
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    await page.getByRole('button', { name: 'Exportar' }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.getByRole('heading', { name: 'Ana', level: 1 }).click()
    await expect(page.getByRole('menu')).toBeHidden()
  })

  test('shows the history in pages', async ({ app, page }) => {
    await app.open((s) => {
      s.progress.submissions = Array.from({ length: 60 }, (_, i) => ({
        exercise: 'two-sum',
        title: 'Suma de dos',
        date: '2026-11-21T10:00:00Z',
        language: 'java',
        passed: 4,
        total: 4,
        score: 100,
        duration_ms: 80 + i,
      }))
    })
    await page.getByRole('link', { name: 'Mi progreso' }).click()

    const results = page.getByRole('region', { name: 'Resultados de mis ejercicios' })
    await expect(results.locator('tbody tr')).toHaveCount(50)
    const more = results.getByRole('button', { name: 'Ver más (10 restantes)' })
    await expect(more).toBeVisible()

    await more.click()
    await expect(results.locator('tbody tr')).toHaveCount(60)
    await expect(more).toHaveCount(0)
  })
})
