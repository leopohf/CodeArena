import { webkit, type FullConfig } from '@playwright/test'
import { defaultScenario } from '../e2e/fixtures/scenario'
import { installTauriMock } from '../e2e/fixtures/tauri-mock'

// Warms Vite on `/` without opening an exercise (absent in React until Task 12).
export default async function globalSetup(config: FullConfig) {
  const baseURL = config.projects[0].use.baseURL ?? 'http://localhost:1420'
  const browser = await webkit.launch()
  try {
    const page = await browser.newPage()
    await page.addInitScript(installTauriMock, defaultScenario())
    await page.goto(baseURL, { timeout: 120_000 })
    await page.locator('#app > *').first().waitFor({ timeout: 120_000 })
  } finally {
    await browser.close()
  }
}
