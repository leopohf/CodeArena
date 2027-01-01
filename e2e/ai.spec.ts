import type { Page } from '@playwright/test'
import type { CasesDraft, ExerciseDraft } from '../src/lib/types'
import { expect, test, type App } from './fixtures/app'

test.describe('generate exercise', () => {
  const openGenerator = async (app: App, page: Page, edit?: Parameters<App['open']>[0]) => {
    await app.open(edit)
    await page.getByRole('button', { name: 'Nuevo ejercicio con IA' }).click()
    await expect(page.getByRole('heading', { name: 'Nuevo ejercicio con IA', level: 1 })).toBeVisible()
  }

  const generateDraft = async (app: App, page: Page) => {
    await openGenerator(app, page)
    await page.getByLabel('Tema').fill('Cadenas')
    await page.getByRole('button', { name: 'Generar' }).click()
    await expect(page.getByLabel('Título')).toHaveValue('Contar vocales')
  }

  test('streams the answer and shows the stage', async ({ app, page }) => {
    await openGenerator(app, page, (s) => {
      s.delays.ai_generate_exercise = 60_000
    })
    await page.getByLabel('Tema').fill('Cadenas')
    await page.getByRole('button', { name: 'Generar' }).click()

    await expect.poll(async () => (await app.calls('ai_generate_exercise')).length).toBe(1)
    const ch = ((await app.calls('ai_generate_exercise'))[0].args.onEvent as { channel: number }).channel

    await page.evaluate(([id, m]) => window.__mock.send(id, m), [ch, { kind: 'text', text: 'Hola ' }] as const)
    await page.evaluate(([id, m]) => window.__mock.send(id, m), [ch, { kind: 'text', text: 'mundo' }] as const)
    await expect(page.getByLabel('Respuesta de la IA')).toHaveText('Hola mundo')

    await page.evaluate(([id, m]) => window.__mock.send(id, m), [ch, { kind: 'stage', stage: 'validating' }] as const)
    await expect(page.getByRole('status')).toHaveText('Validando…')
  })

  test('cancelling returns to the form', async ({ app, page }) => {
    await openGenerator(app, page, (s) => {
      s.delays.ai_generate_exercise = 60_000
    })
    await page.getByLabel('Tema').fill('Pilas')
    await page.getByRole('button', { name: 'Generar' }).click()

    await expect.poll(async () => (await app.calls('ai_generate_exercise')).length).toBe(1)
    const generation = (await app.calls('ai_generate_exercise'))[0].args.generation

    await page.getByRole('button', { name: 'Cancelar' }).click()
    await expect(page.getByLabel('Tema')).toHaveValue('Pilas')
    expect(await app.calls('ai_cancel')).toEqual([{ cmd: 'ai_cancel', args: { generation } }])
  })

  test('an error can be retried', async ({ app, page }) => {
    await openGenerator(app, page, (s) => {
      s.failures.ai_generate_exercise = { kind: 'io', message: 'Cuota agotada' }
    })
    await page.getByLabel('Tema').fill('Pilas')
    await page.getByRole('button', { name: 'Generar' }).click()

    await expect(page.getByRole('alert')).toContainText('Cuota agotada')
    await app.update((s) => {
      delete s.failures.ai_generate_exercise
    })
    await page.getByRole('button', { name: 'Reintentar' }).click()

    await expect(page.getByLabel('Título')).toHaveValue('Contar vocales')
    const calls = await app.calls('ai_generate_exercise')
    expect(calls).toHaveLength(2)
    expect(calls[1].args.request).toEqual(calls[0].args.request)
  })

  test('an untouched draft is discarded without asking', async ({ app, page }) => {
    await generateDraft(app, page)
    await page.getByRole('button', { name: 'Descartar' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
  })

  test('an edited draft asks first', async ({ app, page }) => {
    await generateDraft(app, page)
    await page.getByLabel('Título').fill('Otro título')
    await page.getByRole('button', { name: 'Descartar' }).click()

    const alert = page.getByRole('alert')
    await expect(alert).toHaveText('Has editado el borrador. ¿Descartarlo de todos modos?')
    await page.getByRole('button', { name: 'Seguir editando' }).click()
    await expect(alert).toHaveCount(0)

    await page.getByRole('button', { name: 'Descartar' }).click()
    await page.getByRole('button', { name: 'Sí, descartar' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
  })

  test('editing changes preview, reason and cases', async ({ app, page }) => {
    await generateDraft(app, page)

    await page.getByLabel('Enunciado (Markdown)').fill('Nuevo **texto**')
    await expect(page.locator('[class*="preview"] strong')).toHaveText('texto')

    await page.getByLabel('Título').fill('')
    await expect(page.getByText('Escribe un título.')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Crear ejercicio' })).toBeDisabled()

    await page.getByLabel('Título').fill('Vocales')
    await page.getByRole('button', { name: 'Quitar caso 1' }).click()
    await expect(page.locator('tbody tr')).toHaveCount(1)

    await page.getByRole('checkbox', { name: 'Caso 1 visible' }).uncheck()
    await expect(page.getByText('Al menos un caso debe ser visible.')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Crear ejercicio' })).toBeDisabled()
  })

  test('creates the exercise and opens it', async ({ app, page }) => {
    await generateDraft(app, page)

    await page.getByLabel('Título').fill('  Vocales  ')
    await page.getByRole('button', { name: 'Quitar caso 2' }).click()
    await page.getByRole('button', { name: 'Crear ejercicio' }).click()

    await expect(page.getByRole('heading', { name: 'Invertir cadena', level: 1 })).toBeVisible()
    const calls = await app.calls('exercise_create')
    expect(calls).toHaveLength(1)
    const draft = calls[0].args.draft as ExerciseDraft
    expect(draft.exercise.title).toBe('Vocales')
    expect(draft.exercise.cases).toEqual([{ input: ['hola'], expected: 2, visible: true }])
  })

  test('leaving cancels the generation', async ({ app, page }) => {
    await openGenerator(app, page, (s) => {
      s.delays.ai_generate_exercise = 60_000
    })
    await page.getByLabel('Tema').fill('Pilas')
    await page.getByRole('button', { name: 'Generar' }).click()

    await expect.poll(async () => (await app.calls('ai_generate_exercise')).length).toBe(1)
    const generation = (await app.calls('ai_generate_exercise'))[0].args.generation

    await page.getByRole('button', { name: '← Volver a Ejercicios' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    expect(await app.calls('ai_cancel')).toEqual([{ cmd: 'ai_cancel', args: { generation } }])
  })

  test('the missing-provider warning goes away once configured', async ({ app, page }) => {
    await openGenerator(app, page)
    const warn = page.getByRole('status').filter({ hasText: 'conecta tu propio proveedor de IA' })
    await expect(warn).toBeVisible()

    await page.getByRole('button', { name: 'Abrir Ajustes › IA' }).click()
    const dialog = page.getByRole('dialog', { name: 'Ajustes' })
    await expect(dialog.getByRole('heading', { name: 'IA', level: 3 })).toBeVisible()

    await dialog.getByLabel('Clave de API').fill('sk-test')
    await dialog.getByRole('button', { name: 'Guardar clave' }).click()
    await expect(dialog.getByText('Configurada', { exact: true })).toBeVisible()
    await dialog.getByRole('button', { name: 'Cerrar ajustes' }).click()

    await expect(warn).toBeHidden()
  })
})

test.describe('generate cases', () => {
  const openCasesDialog = async (app: App, page: Page, edit?: Parameters<App['open']>[0]) => {
    await app.open(edit)
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Suma de dos', level: 1 })).toBeVisible()
    await page.getByRole('button', { name: 'Generar casos con IA' }).click()
    const dialog = page.getByRole('dialog', { name: 'Generar casos con IA' })
    await expect(dialog).toBeVisible()
    return dialog
  }

  test('rejects counts outside 1–20', async ({ app, page }) => {
    const dialog = await openCasesDialog(app, page)
    const input = dialog.getByLabel('Número de casos (1–20)')
    const submit = dialog.getByRole('button', { name: 'Generar' })

    for (const value of ['0', '21', '']) {
      await input.fill(value)
      await expect(submit).toBeDisabled()
      await input.press('Enter')
    }
    expect(await app.calls('ai_generate_cases')).toHaveLength(0)
  })

  test('adds only the chosen cases', async ({ app, page }) => {
    const dialog = await openCasesDialog(app, page)
    await dialog.getByRole('button', { name: 'Generar' }).click()
    await expect(dialog.getByRole('button', { name: 'Añadir 2 casos' })).toBeVisible()

    await dialog.getByRole('checkbox', { name: 'Añadir caso 1' }).uncheck()
    const add = dialog.getByRole('button', { name: 'Añadir 1 caso' })
    await expect(add).toBeVisible()
    await add.click()

    await expect(dialog).toBeHidden()
    const calls = await app.calls('exercise_add_cases')
    expect(calls).toHaveLength(1)
    expect((calls[0].args.draft as CasesDraft).cases).toEqual([
      { input: [[5, 5], 10], expected: [0, 1], visible: false },
    ])
    await expect.poll(async () => (await app.calls('exercise_get')).length).toBe(2)
  })

  test('Escape closes it in every phase', async ({ app, page }) => {
    const dialog = await openCasesDialog(app, page)
    await expect(dialog).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()

    await app.update((s) => {
      s.delays.ai_generate_cases = 60_000
    })
    await page.getByRole('button', { name: 'Generar casos con IA' }).click()
    await dialog.getByRole('button', { name: 'Generar' }).click()
    await expect.poll(async () => (await app.calls('ai_generate_cases')).length).toBe(1)
    const generation = (await app.calls('ai_generate_cases'))[0].args.generation
    await expect(dialog).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
    const cancels = await app.calls('ai_cancel')
    expect(cancels.length).toBeGreaterThan(0)
    expect(cancels.every((c) => c.args.generation === generation)).toBe(true)

    await app.update((s) => {
      delete s.delays.ai_generate_cases
      s.failures.ai_generate_cases = { kind: 'io', message: 'Error de red' }
    })
    await page.getByRole('button', { name: 'Generar casos con IA' }).click()
    await dialog.getByRole('button', { name: 'Generar' }).click()
    await expect(dialog.getByRole('alert')).toHaveText('Error de red')
    await expect(dialog).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()

    await app.update((s) => {
      delete s.failures.ai_generate_cases
    })
    await page.getByRole('button', { name: 'Generar casos con IA' }).click()
    await dialog.getByRole('button', { name: 'Generar' }).click()
    await expect(dialog.getByRole('button', { name: 'Añadir 2 casos' })).toBeVisible()
    await expect(dialog).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
  })

  test('a failed save keeps the dialog', async ({ app, page }) => {
    const dialog = await openCasesDialog(app, page, (s) => {
      s.failures.exercise_add_cases = { kind: 'io', message: 'No se pudo escribir exercise.yaml' }
    })
    await dialog.getByRole('button', { name: 'Generar' }).click()
    const add = dialog.getByRole('button', { name: 'Añadir 2 casos' })
    await add.click()

    await expect(dialog.getByRole('alert')).toHaveText('No se pudo escribir exercise.yaml')
    await expect(dialog).toBeVisible()
    await expect(add).toBeEnabled()
  })
})
