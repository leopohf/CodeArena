// Loads the app once before the tests, so Vite has optimized the dependencies
// and transformed the modules by then: otherwise the first test of every
// worker pays for that, all at once, and a slow first load can time out.
import { webkit, type FullConfig } from '@playwright/test'
import { defaultScenario } from './fixtures/scenario'
import { installTauriMock } from './fixtures/tauri-mock'

export default async function globalSetup(config: FullConfig) {
  const baseURL = config.projects[0].use.baseURL ?? 'http://localhost:1420'
  const browser = await webkit.launch()
  try {
    const page = await browser.newPage()
    await page.addInitScript(installTauriMock, defaultScenario())
    await page.goto(baseURL, { timeout: 120_000 })
    // The lazily loaded screens are separate modules: open one of them too.
    await page.getByRole('button', { name: 'Suma de dos' }).click({ timeout: 120_000 })
    await page.getByRole('button', { name: 'Comenzar', exact: true }).click({ timeout: 120_000 })
    await page.locator('.cm-content').waitFor({ timeout: 120_000 })
  } finally {
    await browser.close()
  }
}
