import type { Page } from '@playwright/test'
import { expect, test, type App } from './fixtures/app'

test.describe('exercise screen', () => {
  test.beforeEach(async ({ app, page }) => {
    await app.open()
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Suma de dos', level: 1 })).toBeVisible()
  })

  test('shows the statement and the saved solution', async ({ page }) => {
    const statement = page.getByRole('region', { name: 'Enunciado' })
    await expect(statement.locator('strong')).toHaveText('índices')
    await expect(statement.locator('code')).toHaveText('target')

    const editor = page.getByRole('region', { name: 'Editor de código' })
    await expect(editor.getByText('Solution.java')).toBeVisible()
    await expect(editor.locator('.cm-content')).toContainText('int[] twoSum(int[] nums, int target)')
    await expect(editor.getByText('Guardado')).toBeVisible()
  })

  test('shows the logo in the header', async ({ page }) => {
    const header = page.getByRole('banner')
    await expect(header.getByRole('img', { name: 'CodeArena' })).toBeVisible()
    await expect(header.getByRole('link', { name: 'Ejercicios' })).toBeVisible()
  })

  test('saves what is typed in the editor', async ({ app, page }) => {
    const editor = page.getByRole('region', { name: 'Editor de código' })
    await editor.locator('.cm-content').click()
    await page.keyboard.press('ControlOrMeta+End')
    await page.keyboard.type('// hola')

    await expect(editor.getByText('Cambios sin guardar')).toBeVisible()
    await expect(editor.getByText('Guardado')).toBeVisible()
    const saved = (await app.state()).solutions['two-sum/java']
    expect(saved).toContain('// hola')
    const writes = await app.calls('solution_write')
    expect(writes.at(-1)?.args).toMatchObject({ id: 'two-sum', language: 'java' })
  })

  test('shows the error when saving fails', async ({ app, page }) => {
    await app.update((s) => {
      s.failures.solution_write = { kind: 'io', message: 'Disco lleno' }
    })
    await page.locator('.cm-content').click()
    await page.keyboard.type('x')

    await expect(page.getByRole('alert')).toHaveText('No se pudo guardar: Disco lleno')
  })

  test('Run shows the visible cases', async ({ app, page }) => {
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()

    const panel = page.getByRole('region', { name: 'Panel de resultados' })
    await expect(panel.getByText('Casos visibles')).toBeVisible()
    await expect(panel.locator('[class*="summary"]')).toHaveText('1 de 2 casos superados · 34 ms')
    // The same summary is announced to screen readers.
    await expect(panel.locator('p[aria-live="polite"]')).toHaveText('1 de 2 casos superados · 34 ms')
    const failed = panel.getByRole('row').filter({ hasText: '[3,2,4], 6' })
    await expect(failed).toContainText('[0,0]')
    await expect(failed).toContainText('Fallido')
    await expect(panel.getByText('depurando...')).toBeVisible()

    const runs = await app.calls('solution_run')
    expect(runs).toHaveLength(1)
    expect(runs[0].args).toMatchObject({ id: 'two-sum', language: 'java', mode: 'run' })
  })

  test('Submit shows the score and hides the hidden cases', async ({ page }) => {
    await page.getByRole('button', { name: 'Enviar', exact: true }).click()

    const panel = page.getByRole('region', { name: 'Panel de resultados' })
    await expect(panel.getByText('Puntuación')).toBeVisible()
    await expect(panel.locator('[class*="summary"]')).toHaveText('4 de 4 casos superados · 1,3 s')
    await expect(panel.getByText('Caso oculto')).toHaveCount(2)
  })

  test('the keyboard shortcuts run and submit', async ({ app, page }) => {
    await page.locator('.cm-content').click()
    await page.keyboard.press('ControlOrMeta+Enter')
    await expect(page.getByText('Casos visibles')).toBeVisible()

    await page.keyboard.press('ControlOrMeta+Shift+Enter')
    await expect(page.getByText('Puntuación')).toBeVisible()

    const modes = (await app.calls('solution_run')).map((c) => c.args.mode)
    expect(modes).toEqual(['run', 'submit'])
  })

  test('the buttons are disabled while running', async ({ app, page }) => {
    await app.update((s) => {
      s.delays.solution_run = 800
    })
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()

    await expect(page.locator('p[class*="message"]')).toHaveText('Ejecutando…')
    await expect(page.getByRole('button', { name: 'Enviar', exact: true })).toBeDisabled()
    await expect(page.getByLabel('Lenguaje')).toBeDisabled()
    await expect(page.getByText('Casos visibles')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Enviar', exact: true })).toBeEnabled()
  })

  test('shows the compile error', async ({ app, page }) => {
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
    await expect(page.getByText('missing return statement')).toBeVisible()
  })

  test('switching language opens the other solution and remembers it', async ({ app, page }) => {
    await page.getByLabel('Lenguaje').selectOption('typescript')

    const editor = page.getByRole('region', { name: 'Editor de código' })
    await expect(editor.getByText('solution.ts')).toBeVisible()
    await expect(editor.locator('.cm-content')).toContainText('export function twoSum')
    await expect.poll(async () => (await app.state()).config.language).toBe('typescript')
  })

  test('the exercises button goes back to the list', async ({ page }) => {
    await page.getByRole('link', { name: 'Ejercicios' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
  })

  test('the terminal tab opens a shell in the exercise folder', async ({ app, page }) => {
    await page.getByRole('tab', { name: 'Terminal' }).click()

    await expect(page.getByRole('tab', { name: 'Terminal' })).toHaveAttribute('aria-selected', 'true')
    await expect.poll(async () => (await app.calls('pty_spawn')).length).toBe(1)
    expect((await app.calls('pty_spawn'))[0].args).toMatchObject({ id: 'two-sum' })

    // Arrow keys move between the tabs (the terminal takes the focus when it opens).
    await page.getByRole('tab', { name: 'Terminal' }).focus()
    await page.keyboard.press('ArrowLeft')
    await expect(page.getByRole('tab', { name: /Historial/ })).toBeFocused()
    await page.keyboard.press('ArrowLeft')
    await expect(page.getByRole('tab', { name: 'Casos de prueba' })).toBeFocused()
    await expect(page.getByRole('tab', { name: 'Casos de prueba' })).toHaveAttribute('aria-selected', 'true')
  })

  test('a failed save blocks leaving and switching language', async ({ app, page }) => {
    await app.update((s) => {
      s.failures.solution_write = { kind: 'io', message: 'Disco lleno' }
    })
    await page.locator('.cm-content').click()
    await page.keyboard.type('x')
    await page.getByRole('link', { name: 'Ejercicios' }).click()

    await expect(
      page.getByRole('alert').filter({ hasText: 'Tus cambios todavía no se han guardado.' }),
    ).toHaveText('Tus cambios todavía no se han guardado. Revisa el error e inténtalo de nuevo.')
    await expect(page.getByRole('heading', { name: 'Suma de dos', level: 1 })).toBeVisible()

    const language = page.getByLabel('Lenguaje')
    await language.selectOption('typescript')
    await expect(language).toHaveValue('java')
  })

  test('leaving at once saves pending code', async ({ app, page }) => {
    await page.locator('.cm-content').click()
    await page.keyboard.press('ControlOrMeta+End')
    await page.keyboard.type(' // inmediato')
    await page.getByRole('link', { name: 'Ejercicios' }).click()

    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    expect((await app.state()).solutions['two-sum/java']).toContain('// inmediato')
  })

  test('leaving cancels the run', async ({ app, page }) => {
    await app.update((s) => {
      s.delays.solution_run = 60_000
    })
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
    await expect.poll(async () => (await app.calls('solution_run')).length).toBe(1)
    const runId = (await app.calls('solution_run'))[0].args.run

    await page.getByRole('link', { name: 'Ejercicios' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    expect(await app.calls('solution_cancel')).toEqual([{ cmd: 'solution_cancel', args: { run: runId } }])
  })

  test('two shortcut events start one run', async ({ app, page }) => {
    await page.evaluate(() => {
      const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)
      const init: KeyboardEventInit = {
        key: 'Enter',
        metaKey: mac,
        ctrlKey: !mac,
        bubbles: true,
        cancelable: true,
      }
      document.body.dispatchEvent(new KeyboardEvent('keydown', init))
      document.body.dispatchEvent(new KeyboardEvent('keydown', init))
    })

    await expect(page.getByText('Casos visibles')).toBeVisible()
    expect(await app.calls('solution_run')).toHaveLength(1)
  })

  test('the keyboard resizes and remembers the panels', async ({ page }) => {
    const vSplit = page.getByRole('separator', { name: 'Ancho del enunciado' })
    await expect(vSplit).toHaveAttribute('aria-valuenow', '480')
    await vSplit.focus()
    await page.keyboard.press('ArrowRight')
    await expect(vSplit).toHaveAttribute('aria-valuenow', '504')
    expect(await page.evaluate(() => localStorage.getItem('codearena.statementWidth'))).toBe('504')

    const hSplit = page.getByRole('separator', { name: 'Altura del panel de resultados y terminal' })
    await expect(hSplit).toHaveAttribute('aria-valuenow', '264')
    await hSplit.focus()
    await page.keyboard.press('ArrowUp')
    await expect(hSplit).toHaveAttribute('aria-valuenow', '288')
    expect(await page.evaluate(() => localStorage.getItem('codearena.panelHeight'))).toBe('288')
  })

  test('dragging resizes and remembers', async ({ page }) => {
    const vSplit = page.getByRole('separator', { name: 'Ancho del enunciado' })
    await expect(vSplit).toHaveAttribute('aria-valuenow', '480')
    const box = (await vSplit.boundingBox())!
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2

    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + 60, y, { steps: 5 })
    await page.mouse.up()

    await expect(vSplit).toHaveAttribute('aria-valuenow', '540')
    expect(await page.evaluate(() => localStorage.getItem('codearena.statementWidth'))).toBe('540')

    await page.getByRole('link', { name: 'Ejercicios' }).click()
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('separator', { name: 'Ancho del enunciado' })).toHaveAttribute('aria-valuenow', '540')
  })

  test('switching language back and forth keeps both solutions', async ({ app, page }) => {
    const editor = page.getByRole('region', { name: 'Editor de código' })
    await editor.locator('.cm-content').click()
    await page.keyboard.press('ControlOrMeta+End')
    await page.keyboard.type(' // java edit')

    const language = page.getByLabel('Lenguaje')
    await language.selectOption('typescript')
    await expect(editor.getByText('solution.ts')).toBeVisible()

    await language.selectOption('java')
    await expect(editor.getByText('Solution.java')).toBeVisible()
    await expect(editor.locator('.cm-content')).toContainText('// java edit')

    const writes = await app.calls('solution_write')
    expect(writes.length).toBeGreaterThan(0)
    expect(writes.every((c) => c.args.language === 'java')).toBe(true)
  })
})

test.describe('history tab', () => {
  const openExercise = async (app: App, page: Page, name = 'Suma de dos') => {
    await app.open()
    await page.getByRole('button', { name }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible()
  }

  test('lists the saved runs and shows the latest one', async ({ app, page }) => {
    await openExercise(app, page)
    await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('3 ejecuciones')).toBeVisible()
    await page.getByRole('tab', { name: /Historial/ }).click()

    const rows = page.getByRole('list', { name: 'Historial de ejecuciones' }).getByRole('button')
    await expect(rows).toHaveCount(3)
    await expect(rows.nth(0)).toContainText('#3')
    await expect(rows.nth(0)).toContainText('18 nov')
    await expect(rows.nth(0)).toContainText('Enviar')
    await expect(rows.nth(0)).toContainText('4/4')
    await expect(rows.nth(0)).toContainText('02:05 / 10m')
    await expect(rows.nth(0)).toContainText('Superado')
    await expect(rows.nth(0)).toHaveAttribute('aria-pressed', 'true')
    await expect(rows.nth(1)).toContainText('Sin límite')
    await expect(rows.nth(1)).toContainText('Parcial')
    await expect(rows.nth(2)).toContainText('Error')
    await expect(page.getByRole('heading', { name: 'Ejecución #3 · Enviar' })).toBeVisible()
    await expect(page.getByText('Resuelto en 02:05 de 10:00 (con tiempo límite)')).toBeVisible()
  })

  test('choosing another run changes the detail', async ({ app, page }) => {
    await openExercise(app, page)
    await page.getByRole('tab', { name: /Historial/ }).click()
    await page.getByRole('button', { name: /#2/ }).click()

    await expect(page.getByRole('button', { name: /#2/ })).toHaveAttribute('aria-pressed', 'true')
    await expect(page.getByRole('button', { name: /#3/ })).toHaveAttribute('aria-pressed', 'false')
    await expect(page.getByRole('heading', { name: 'Ejecución #2 · Ejecutar' })).toBeVisible()
    await expect(page.getByText('Intento sin límite de tiempo')).toBeVisible()
    await expect(page.getByText('El caso 2 devuelve [0,0].')).toBeVisible()
    await expect(page.getByLabel('Caso 1: superado')).toBeVisible()
    await expect(page.getByLabel('Caso 2: fallido')).toBeVisible()

    await page.getByRole('button', { name: /#1/ }).click()
    await expect(page.getByLabel('Caso 1: no ejecutado')).toBeVisible()
  })

  test('opens with the arrow keys', async ({ app, page }) => {
    await openExercise(app, page)
    await page.getByRole('tab', { name: 'Casos de prueba' }).focus()
    await page.keyboard.press('ArrowRight')

    await expect(page.getByRole('tab', { name: /Historial/ })).toBeFocused()
    await expect(page.getByRole('tab', { name: /Historial/ })).toHaveAttribute('aria-selected', 'true')
    await expect(page.getByRole('list', { name: 'Historial de ejecuciones' })).toBeVisible()
  })

  test('a new run appears at the top of the history', async ({ app, page }) => {
    await openExercise(app, page)
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
    await expect(page.getByRole('tab', { name: /Historial/ }).getByLabel('4 ejecuciones')).toBeVisible()
    await page.getByRole('tab', { name: /Historial/ }).click()

    const rows = page.getByRole('list', { name: 'Historial de ejecuciones' }).getByRole('button')
    await expect(rows).toHaveCount(4)
    await expect(rows.first()).toContainText('#4')
    await expect(rows.first()).toContainText('Hoy')
    await expect(rows.first()).toContainText('Parcial')
    await expect(rows.first()).toHaveAttribute('aria-pressed', 'true')
  })

  test('an exercise without runs shows the empty state', async ({ app, page }) => {
    await openExercise(app, page, 'Invertir cadena')
    await page.getByRole('tab', { name: /Historial/ }).click()
    await expect(page.getByText('Todavía no hay ejecuciones de este ejercicio.')).toBeVisible()
  })

  test('warns when the history fails to load without breaking the rest', async ({ app, page }) => {
    await app.open((s) => {
      s.failures.attempts_list = { kind: 'io', message: 'historial ilegible' }
    })
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await page.getByRole('tab', { name: /Historial/ }).click()

    await expect(page.getByRole('alert')).toHaveText('No se pudo cargar el historial: historial ilegible')
    await page.getByRole('tab', { name: 'Casos de prueba' }).click()
    await expect(page.getByRole('button', { name: 'Ejecutar', exact: true })).toBeEnabled()
  })

  test('in timed mode a run sends the time used', async ({ app, page }) => {
    await page.clock.install()
    await app.open()
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('radio', { name: /Con tiempo límite/ }).check()
    await page.getByRole('button', { name: 'Comenzar · 10 min' }).click()
    await expect(page.getByRole('timer')).toBeVisible()

    await page.clock.runFor('01:30')
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
    await expect.poll(async () => (await app.calls('solution_run')).length).toBe(1)
    // The fake clock may be a second off depending on the browser.
    const timed = (await app.calls('solution_run'))[0].args.timed as { usedSec: number; limitSec: number }
    expect(timed.limitSec).toBe(600)
    expect(timed.usedSec).toBeGreaterThanOrEqual(90)
    expect(timed.usedSec).toBeLessThanOrEqual(92)

    await page.getByRole('tab', { name: /Historial/ }).click()
    await expect(page.getByRole('list', { name: 'Historial de ejecuciones' }).getByRole('button').first()).toContainText(' / 10m')
  })

  test('in untimed mode a run sends no time', async ({ app, page }) => {
    await openExercise(app, page)
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
    await expect.poll(async () => (await app.calls('solution_run')).length).toBe(1)
    expect((await app.calls('solution_run'))[0].args.timed).toBeNull()
  })

  test.describe('code of a run', () => {
    const editorOf = (page: Page) => page.getByRole('region', { name: 'Editor de código' })
    const openHistory = async (app: App, page: Page, edit?: Parameters<App['open']>[0]) => {
      await app.open(edit)
      await page.getByRole('button', { name: 'Suma de dos' }).click()
      await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
      await page.getByRole('tab', { name: /Historial/ }).click()
    }

    test('viewing the code leaves the editor untouched and can go back to it', async ({ app, page }) => {
      await openHistory(app, page)
      await editorOf(page).locator('.cm-content').click()
      await page.keyboard.type('// mio')
      await page.getByRole('button', { name: /#2/ }).click()
      await page.getByRole('button', { name: 'Ver código de esta ejecución' }).click()

      const code = page.getByRole('region', { name: 'Código de la ejecución #2' })
      await expect(code).toContainText('class Solution {}')
      await expect(editorOf(page)).toContainText('Solo lectura')
      await expect(editorOf(page)).toContainText('Ejecución #2 · Ejecutar')
      await expect(editorOf(page)).toContainText('1/2 casos · Parcial')
      await expect(page.getByRole('button', { name: 'Volver a mi código' })).toBeFocused()
      await expect(editorOf(page).locator('.cm-content')).toBeHidden()

      await page.getByRole('button', { name: 'Volver a mi código' }).click()
      await expect(code).toHaveCount(0)
      await expect(editorOf(page).locator('.cm-content')).toContainText('// mio')
      await expect(editorOf(page).locator('.cm-content')).toBeFocused()
    })

    test('the code is shown without ligatures, as in the editor', async ({ app, page }) => {
      await openHistory(app, page)
      await page.getByRole('button', { name: /#2/ }).click()
      await expect(page.getByText('El caso 2 devuelve [0,0].')).toHaveCSS('font-variant-ligatures', 'none')
      await page.getByRole('button', { name: 'Ver código de esta ejecución' }).click()
      await expect(page.getByRole('region', { name: 'Código de la ejecución #2' })).toHaveCSS('font-variant-ligatures', 'none')
    })

    // The default 1280x800 window minus its title bar, and the minimum window.
    for (const size of [{ width: 1280, height: 768 }, { width: 900, height: 568 }]) {
      test(`the detail buttons are fully visible even with a note (${size.width} px)`, async ({ app, page }) => {
        await page.setViewportSize(size)
        // A list longer than the panel must not scroll the detail away.
        await openHistory(app, page, (s) => {
          const list = s.attempts['two-sum']
          for (let number = 4; number < 20; number++) list.unshift({ ...list[0], number })
        })
        const row = page.getByRole('button', { name: /#2/ })
        await row.click()
        await expect(row.getByText('Parcial')).toBeInViewport({ ratio: 1 })
        await expect(page.getByText('El caso 2 devuelve [0,0].')).toBeVisible()
        for (const name of ['Ver código de esta ejecución', 'Restaurar en el editor']) {
          await expect(page.getByRole('button', { name })).toBeInViewport({ ratio: 1 })
        }
      })
    }

    test('restoring replaces the code in a single undoable step', async ({ app, page }) => {
      await openHistory(app, page)
      const content = editorOf(page).locator('.cm-content')
      await page.getByRole('button', { name: /#2/ }).click()
      await page.getByRole('button', { name: 'Restaurar en el editor' }).click()

      await expect(content).toHaveText('class Solution {}')
      await expect(content).toBeFocused()
      await expect(editorOf(page).getByText('Guardado')).toBeVisible()
      expect((await app.state()).solutions['two-sum/java']).toBe('class Solution {}')

      await page.keyboard.press('ControlOrMeta+z')
      await expect(content).toContainText('int[] twoSum(int[] nums, int target)')
      await expect(editorOf(page).getByText('Guardado')).toBeVisible()
      expect((await app.state()).solutions['two-sum/java']).toContain('twoSum')
    })

    test('restoring from the read-only banner leaves the view', async ({ app, page }) => {
      await openHistory(app, page)
      await page.getByRole('button', { name: 'Ver código de esta ejecución' }).click()
      await editorOf(page).getByRole('button', { name: 'Restaurar en el editor' }).click()
      await expect(page.getByRole('button', { name: 'Volver a mi código' })).toHaveCount(0)
      await expect(editorOf(page).locator('.cm-content')).toHaveText('class Solution {}')
    })

    test('does not restore code of another language', async ({ app, page }) => {
      await openHistory(app, page, (s) => {
        s.attempts['two-sum'][0].language = 'typescript'
      })
      await expect(page.getByRole('button', { name: 'Restaurar en el editor' })).toBeDisabled()
      await expect(page.getByText('Esta ejecución es de TypeScript')).toBeVisible()

      await page.getByRole('button', { name: 'Ver código de esta ejecución' }).click()
      await expect(editorOf(page).getByText('solution.ts')).toBeVisible()
      await expect(editorOf(page).getByRole('button', { name: 'Restaurar en el editor' })).toBeDisabled()
      expect(await app.calls('solution_write')).toHaveLength(0)
    })
  })
})

test('shows the error when the exercise cannot be opened', async ({ app, page }) => {
  await app.open((s) => {
    s.failures.exercise_get = { kind: 'validation', message: 'exercise.yaml no es válido' }
  })
  await page.getByRole('button', { name: 'Suma de dos' }).click()
  await page.getByRole('button', { name: 'Comenzar', exact: true }).click()

  await expect(page.getByRole('alert')).toHaveText('No se pudo abrir el ejercicio: exercise.yaml no es válido')
})

test.describe('timed mode', () => {
  test.beforeEach(async ({ app, page }) => {
    await page.clock.install()
    await app.open()
    await page.getByRole('button', { name: 'Invertir cadena' }).click()
    await page.getByRole('radio', { name: /Con tiempo límite/ }).check()
    await page.getByRole('button', { name: '10 min', exact: true }).click()
    await page.getByRole('button', { name: 'Comenzar · 10 min' }).click()
    await expect(page.getByRole('heading', { name: 'Invertir cadena', level: 1 })).toBeVisible()
  })

  test('the countdown goes down and turns urgent in the last 5 minutes', async ({ page }) => {
    const timer = page.getByRole('timer')
    await expect(timer).toHaveAttribute('aria-label', 'Tiempo restante: 10:00')
    await expect(timer).toContainText('de 10:00')

    await page.clock.runFor('04:30')
    await expect(timer).toHaveAttribute('aria-label', 'Tiempo restante: 05:30')
    await expect(timer).not.toHaveClass(/urgent/)

    await page.clock.runFor('00:30')
    await expect(timer).toHaveAttribute('aria-label', 'Tiempo restante: 05:00')
    await expect(timer).toHaveClass(/urgent/)
  })

  test('when time runs out it submits the latest version and blocks Run and Submit', async ({ app, page }) => {
    await page.clock.runFor('10:00')

    await expect(page.getByRole('timer')).toHaveAttribute('aria-label', 'Tiempo agotado')
    await expect(page.getByRole('status').filter({ hasText: 'Se acabó el tiempo' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Enviar', exact: true })).toBeDisabled()
    await expect(page.getByRole('button', { name: 'Ejecutar', exact: true })).toBeDisabled()
    await expect.poll(async () => (await app.calls('solution_run')).map((c) => c.args.mode)).toEqual(['submit'])
  })

  test('if a run is in progress, it submits when that run ends', async ({ app, page }) => {
    await app.update((s) => {
      s.delays.solution_run = 60_000
    })
    await page.clock.runFor('09:30')
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click()
    await expect(page.locator('p[class*="message"]')).toHaveText('Ejecutando…')

    await page.clock.runFor('00:30')
    await expect(page.getByRole('timer')).toHaveAttribute('aria-label', 'Tiempo agotado')
    expect((await app.calls('solution_run')).map((c) => c.args.mode)).toEqual(['run'])

    await page.clock.runFor('01:00')
    await expect.poll(async () => (await app.calls('solution_run')).map((c) => c.args.mode)).toEqual(['run', 'submit'])
  })
})

test('without a time limit there is no countdown', async ({ app, page }) => {
  await app.open()
  await page.getByRole('button', { name: 'Suma de dos' }).click()
  await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Suma de dos', level: 1 })).toBeVisible()
  await expect(page.getByRole('timer')).toHaveCount(0)
})
