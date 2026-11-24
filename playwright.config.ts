import { defineConfig, devices } from '@playwright/test'

// UI behaviour tests: the Svelte frontend served by Vite, with the Tauri
// backend replaced by e2e/fixtures/tauri-mock.ts. They do not drive the real
// app window (Playwright cannot attach to WKWebView on macOS).
export default defineConfig({
  testDir: 'e2e',
  globalSetup: './e2e/global-setup.ts',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? 'github' : 'list',
  use: {
    baseURL: 'http://localhost:1420',
    viewport: { width: 1280, height: 800 },
    locale: 'es-ES',
    trace: 'retain-on-failure',
  },
  projects: [
    // WebKit is the engine of the macOS webview (WKWebView) and Linux's WebKitGTK;
    // Chromium is that of Windows' WebView2.
    { name: 'webkit', use: { ...devices['Desktop Safari'], viewport: { width: 1280, height: 800 } } },
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 } } },
  ],
  webServer: {
    command: 'npm run dev',
    url: 'http://localhost:1420',
    // `npm run tauri dev` already serves the same frontend on this port.
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
})
