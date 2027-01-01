import type { Locator, Page } from '@playwright/test'
import { expect, test } from '../e2e/fixtures/app'

const THEMES = ['dark', 'light'] as const
const SIZES = [
  { width: 1280, height: 768 },
  { width: 900, height: 568 },
] as const

for (const theme of THEMES) {
  for (const size of SIZES) {
    test.describe(`${theme} ${size.width}x${size.height}`, () => {
      const shot = async (page: Page, name: string, mask?: Locator[]) => {
        await page.mouse.move(0, 0)
        await page.evaluate(async () => {
          await document.fonts.ready
          await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())))
        })
        await expect(page).toHaveScreenshot(
          `${theme}-${size.width}x${size.height}-${name}.png`,
          mask ? { mask } : undefined,
        )
      }

      test.beforeEach(async ({ page }) => {
        await page.setViewportSize(size)
        await page.clock.setFixedTime(new Date('2026-12-29T12:00:00Z'))
      })

      test('list', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await expect(page.getByText('Mostrando 4 de 4 ejercicios')).toBeVisible()
        await expect.poll(async () => (await app.calls('environment_status')).length).toBe(1)
        await shot(page, 'list')

        await app.open((s) => {
          s.config.appearance.theme = theme
          s.environment.java = {
            state: 'missing',
            path: null,
            version: null,
            required: '17',
            message: 'No se encontró un JDK.',
          }
        })
        await expect(page.getByRole('status').filter({ hasText: 'Falta un JDK' })).toBeVisible()
        await page.getByRole('row').filter({ hasText: 'broken' }).getByRole('button', { name: 'Ver detalles' }).click()
        await expect(page.getByText('exercise.yaml: falta el campo "title"')).toBeVisible()
        await shot(page, 'list-warnings')
      })

      test('start dialog', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Invertir cadena' }).click()
        await page.getByRole('radio', { name: /Con tiempo límite/ }).check()
        await expect(page.getByRole('button', { name: '30 min (máx.)' })).toBeVisible()
        await shot(page, 'start-dialog-timed')
      })

      test('progress', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('link', { name: 'Mi progreso' }).click()
        await expect(
          page.getByRole('region', { name: 'Resultados de mis ejercicios' }).getByText('Suma de dos'),
        ).toBeVisible()
        await shot(page, 'progress')

        await page.locator('main').evaluate((el) => {
          el.scrollTop = el.scrollHeight
        })
        await shot(page, 'progress-bottom')

        await page.locator('main').evaluate((el) => {
          el.scrollTop = 0
        })
        await page.getByRole('button', { name: 'Exportar' }).click()
        await expect(page.getByRole('menuitem', { name: 'JSON' })).toBeFocused()
        await shot(page, 'progress-export-menu')
      })

      test('settings: general, appearance and AI', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Ajustes' }).click()
        const dialog = page.getByRole('dialog', { name: 'Ajustes' })
        await expect(dialog.getByText('/Users/test/Documents/CodeArena')).toBeVisible()
        await expect(dialog.getByRole('button', { name: 'Cerrar ajustes' })).toBeFocused()
        await shot(page, 'settings-general')

        await dialog.getByRole('button', { name: 'Apariencia', exact: true }).click()
        await expect(dialog.getByRole('heading', { name: 'Apariencia', level: 3 })).toBeVisible()
        await shot(page, 'settings-appearance')

        await dialog.getByRole('button', { name: 'IA', exact: true }).click()
        await expect(dialog.getByRole('heading', { name: 'IA', level: 3 })).toBeVisible()
        await expect.poll(async () => (await app.calls('ai_key_status')).length).toBe(1)
        await shot(page, 'settings-ai')

        await dialog.getByLabel('Proveedor').selectOption('openai')
        await expect(dialog.getByLabel('Temperatura')).toBeVisible()
        await shot(page, 'settings-ai-compatible')

        await dialog.locator('section').evaluate((el) => {
          el.scrollTop = el.scrollHeight
        })
        await shot(page, 'settings-ai-compatible-bottom')
      })

      test('settings: environment', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Ajustes' }).click()
        const dialog = page.getByRole('dialog', { name: 'Ajustes' })
        await dialog.getByRole('button', { name: 'Entorno', exact: true }).click()
        await expect(dialog.locator('[aria-busy="false"]')).toBeVisible()
        await expect(dialog.getByText('21.0.2')).toBeVisible()
        await shot(page, 'settings-environment')

        await app.open((s) => {
          s.config.appearance.theme = theme
          s.environment.java = {
            state: 'missing',
            path: null,
            version: null,
            required: '17',
            message: 'No se encontró un JDK.',
          }
        })
        await page.getByRole('button', { name: 'Ajustes' }).click()
        await dialog.getByRole('button', { name: 'Entorno', exact: true }).click()
        await dialog.getByRole('button', { name: 'Instalar…' }).click()
        const confirm = dialog.getByRole('alertdialog', { name: '¿Instalar lo que falta?' })
        await expect(confirm.getByRole('button', { name: 'Cancelar' })).toBeFocused()
        await shot(page, 'settings-install-confirm')
      })

      test('exercise', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Suma de dos' }).click()
        await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
        await expect(page.locator('.cm-content')).toBeVisible()
        await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('3 ejecuciones')).toBeVisible()
        await shot(page, 'exercise-initial')

        await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
        await expect(page.getByText('Casos visibles')).toBeVisible()
        await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('4 ejecuciones')).toBeVisible()
        await shot(page, 'exercise-run')

        await page.getByRole('button', { name: 'Enviar', exact: true }).click()
        await expect(page.getByText('Puntuación')).toBeVisible()
        await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('5 ejecuciones')).toBeVisible()
        await shot(page, 'exercise-submit')

        await app.update((s) => {
          s.reports.run = {
            ...s.reports.run,
            outcome: 'compile_error',
            compileOutput: 'Solution.java:3: error: missing return statement',
            cases: [],
            passed: 0,
          }
        })
        await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
        await expect(page.getByRole('heading', { name: 'No compila' })).toBeVisible()
        await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('6 ejecuciones')).toBeVisible()
        await shot(page, 'exercise-compile-error')

        await page.getByRole('tab', { name: /Historial/ }).click()
        await expect(page.getByRole('heading', { name: /Ejecución #6/ })).toBeVisible()
        await shot(page, 'exercise-history')

        await page.getByRole('button', { name: /#2/ }).click()
        await page.getByRole('button', { name: 'Ver código de esta ejecución' }).click()
        await expect(page.getByRole('button', { name: 'Volver a mi código' })).toBeFocused()
        await shot(page, 'exercise-viewing-attempt')

        await page.getByRole('button', { name: 'Volver a mi código' }).click()
        await page.getByRole('link', { name: 'Ejercicios' }).click()
        await page.getByRole('button', { name: 'Invertir cadena' }).click()
        await page.getByRole('radio', { name: /Con tiempo límite/ }).check()
        await page.getByRole('button', { name: 'Comenzar · 30 min' }).click()
        await expect(page.getByRole('timer')).toBeVisible()
        await expect(page.locator('.cm-content')).toBeVisible()
        await expect
          .poll(async () => (await app.calls('attempts_list')).filter((c) => c.args.id === 'reverse').length)
          .toBe(1)
        await shot(page, 'exercise-timed')

        await page.getByRole('tab', { name: 'Terminal' }).click()
        await expect(page.getByRole('tabpanel', { name: 'Terminal' }).getByText('zsh')).toBeVisible()
        await expect(page.locator('.xterm')).toBeVisible()
        await shot(page, 'exercise-terminal', [page.locator('.xterm')])
      })

      test('cases dialog', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Suma de dos' }).click()
        await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
        await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('3 ejecuciones')).toBeVisible()

        await page.getByRole('button', { name: 'Generar casos con IA' }).click()
        const dialog = page.getByRole('dialog', { name: 'Generar casos con IA' })
        await expect(dialog).toBeFocused()
        await expect(dialog.getByRole('status')).toBeVisible()
        await shot(page, 'cases-dialog-form')

        await dialog.getByRole('button', { name: 'Generar' }).click()
        await expect(dialog.getByRole('button', { name: 'Añadir 2 casos' })).toBeVisible()
        await expect(dialog).toBeFocused()
        await shot(page, 'cases-dialog-review')
      })

      test('generation', async ({ app, page }) => {
        await app.open((s) => {
          s.config.appearance.theme = theme
        })
        await page.getByRole('button', { name: 'Nuevo ejercicio con IA' }).click()
        await expect(
          page.getByRole('status').filter({ hasText: 'Para generar ejercicios conecta tu propio proveedor de IA' }),
        ).toBeVisible()
        await shot(page, 'generation-form')

        await page.getByLabel('Tema').fill('Cadenas')
        await page.getByRole('button', { name: 'Generar' }).click()
        await expect(page.getByRole('button', { name: 'Crear ejercicio' })).toBeVisible()
        await shot(page, 'generation-review')

        await page.locator('main').evaluate((el) => {
          el.scrollTop = el.scrollHeight
        })
        await shot(page, 'generation-review-bottom')
      })
    })
  }
}
