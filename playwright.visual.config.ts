import { defineConfig } from '@playwright/test'
import base from './playwright.config'

export default defineConfig({
  ...base,
  testDir: 'visual',
  globalSetup: './visual/global-setup.ts',
  retries: 0,
  snapshotDir: '.visual-baseline',
  expect: {
    toHaveScreenshot: {
      maxDiffPixels: 0,
      // Below the smallest dark-token pair (0.0119), above 1-LSB Chromium AA jitter (0.004).
      threshold: 0.01,
      animations: 'disabled',
      caret: 'hide',
    },
  },
})
