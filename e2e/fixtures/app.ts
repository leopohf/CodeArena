// Playwright fixture: opens the frontend (Vite dev server) with the fake
// Tauri backend installed before any app code runs.
import { test as base, expect, type Page } from '@playwright/test'
import { defaultScenario, type Scenario } from './scenario'
import { installTauriMock, type MockCall } from './tauri-mock'

export interface App {
  page: Page
  /** Loads the app with the default data, changed by `edit` first. */
  open(edit?: (s: Scenario) => void): Promise<void>
  /** Every command invoked so far, optionally only those named `cmd`. */
  calls(cmd?: string): Promise<MockCall[]>
  /** The scenario as the fake backend holds it now (e.g. saved solutions). */
  state(): Promise<Scenario>
  /** Changes the fake backend's data while the page runs. */
  update(edit: (s: Scenario) => void): Promise<void>
}

export const test = base.extend<{ app: App }>({
  app: async ({ page }, use) => {
    // Any uncaught error in the page fails the test.
    const pageErrors: Error[] = []
    page.on('pageerror', (error) => pageErrors.push(error))

    await use({
      page,
      async open(edit) {
        const scenario = defaultScenario()
        edit?.(scenario)
        await page.addInitScript(installTauriMock, scenario)
        await page.goto('/')
      },
      calls: (cmd) =>
        page.evaluate((name) => window.__mock.calls.filter((c) => !name || c.cmd === name), cmd),
      state: () => page.evaluate(() => window.__mock.scenario),
      async update(edit) {
        // The function travels as text and runs against the page's scenario.
        await page.evaluate(`(${edit.toString()})(window.__mock.scenario)`)
      },
    })

    expect(pageErrors, 'errores no capturados en la página').toEqual([])
  },
})

export { expect }
