import type { Page } from '@playwright/test'
import { expect, test, type App } from './fixtures/app'

test.describe('terminal', () => {
  const openExercise = async (app: App, page: Page, edit?: Parameters<App['open']>[0]) => {
    await app.open(edit)
    await page.getByRole('button', { name: 'Suma de dos' }).click()
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Suma de dos', level: 1 })).toBeVisible()
  }

  const openTerminal = async (app: App, page: Page) => {
    await openExercise(app, page)
    await page.getByRole('tab', { name: 'Terminal' }).click()
    await expect.poll(async () => (await app.calls('pty_spawn')).length).toBe(1)
    await expect(page.getByRole('tabpanel', { name: 'Terminal' }).getByText('zsh')).toBeVisible()
  }

  test('draws and acknowledges the output', async ({ app, page }) => {
    // Force xterm's DOM renderer so the drawn text appears in .xterm-rows.
    await page.addInitScript(() => {
      const getContext = HTMLCanvasElement.prototype.getContext
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, type: string, ...args: unknown[]) {
        if (type === 'webgl2') return null
        return getContext.apply(this, [type, ...args] as Parameters<typeof getContext>)
      } as typeof getContext
    })
    await openTerminal(app, page)
    const outCh = ((await app.calls('pty_spawn'))[0].args.onOutput as { channel: number }).channel

    await page.evaluate((id) => window.__mock.send(id, new Uint8Array([104, 105]).buffer), outCh)
    await expect(page.locator('.xterm-rows')).toContainText('hi')
    await expect
      .poll(async () => (await app.calls('pty_ack')).reduce((sum, c) => sum + (c.args.bytes as number), 0))
      .toBe(2)
  })

  test('sends what is typed', async ({ app, page }) => {
    await openTerminal(app, page)
    const textarea = page.locator('.xterm-helper-textarea')
    await expect(textarea).toBeFocused()
    await page.keyboard.type('ls')

    await expect
      .poll(async () => (await app.calls('pty_write')).map((c) => c.args.data as string).join(''))
      .toBe('ls')
    const writes = await app.calls('pty_write')
    expect(writes.every((c) => c.args.session === 1)).toBe(true)
  })

  test('keeps the shell and the editor across tabs', async ({ app, page }) => {
    await openTerminal(app, page)
    const editor = page.locator('.cm-content')
    await expect(editor).toBeVisible()

    await page.getByRole('tab', { name: 'Casos de prueba' }).click()
    await expect(editor).toBeVisible()

    await page.getByRole('tab', { name: 'Terminal' }).click()
    await expect(editor).toBeVisible()
    expect(await app.calls('pty_spawn')).toHaveLength(1)
    expect(await app.calls('pty_kill')).toHaveLength(0)
  })

  test('restarts after the shell ends', async ({ app, page }) => {
    await openTerminal(app, page)
    const exitCh = ((await app.calls('pty_spawn'))[0].args.onExit as { channel: number }).channel

    await page.evaluate((id) => window.__mock.send(id, null), exitCh)
    const restart = page.getByRole('button', { name: 'Reiniciar terminal' })
    await expect(restart).toBeVisible()
    await restart.click()

    await expect.poll(async () => (await app.calls('pty_spawn')).length).toBe(2)
  })

  test('kills the shell on leaving', async ({ app, page }) => {
    await openTerminal(app, page)
    await page.getByRole('link', { name: 'Ejercicios' }).click()

    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    expect(await app.calls('pty_kill')).toEqual([{ cmd: 'pty_kill', args: { session: 1 } }])
  })

  test('kills a shell that was still starting', async ({ app, page }) => {
    await openExercise(app, page, (s) => {
      s.delays.pty_spawn = 1000
    })
    await page.getByRole('tab', { name: 'Terminal' }).click()
    await expect.poll(async () => (await app.calls('pty_spawn')).length).toBe(1)

    await page.getByRole('link', { name: 'Ejercicios' }).click()
    await expect(page.getByRole('heading', { name: 'Ejercicios', level: 1 })).toBeVisible()
    await expect
      .poll(async () => await app.calls('pty_kill'), { timeout: 5000 })
      .toEqual([{ cmd: 'pty_kill', args: { session: 1 } }])
  })

  test('tells the backend its new size', async ({ app, page }) => {
    await openTerminal(app, page)
    const hSplit = page.getByRole('separator', { name: 'Altura del panel de resultados y terminal' })
    await hSplit.focus()
    await page.keyboard.press('ArrowUp')
    await page.keyboard.press('ArrowUp')

    await expect
      .poll(async () => (await app.calls('pty_resize')).some((c) => c.args.session === 1))
      .toBe(true)
  })
})
