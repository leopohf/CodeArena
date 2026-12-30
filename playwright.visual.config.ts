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
      animations: 'disabled',
      caret: 'hide',
    },
  },
})
