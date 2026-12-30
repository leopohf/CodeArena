import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

// Tauri expects a fixed port and must not hide its Rust errors in the console.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  // Dev only: pre-bundle the lazily imported terminal so its first import
  // does not trigger a dependency re-optimization that fails that import.
  optimizeDeps: {
    include: ['@xterm/xterm', '@xterm/addon-fit', '@xterm/addon-webgl', '@xterm/addon-unicode11'],
  },
  build: {
    target: 'es2022',
    // The exercise screen chunk (CodeMirror, marked, DOMPurify) is ~540 kB but
    // loaded on demand; the startup chunk stays small.
    chunkSizeWarningLimit: 600,
  },
  // Only the unit tests under src/ (Playwright specs live in e2e/).
  test: {
    include: ['src/**/*.test.ts'],
    coverage: {
      provider: 'v8',
      include: ['src/**'],
      // Ratchet: the measured baseline on 2026-11-29; raise, never lower.
      thresholds: { lines: 18, branches: 24 },
    },
  },
})
