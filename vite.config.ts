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
  build: {
    target: 'es2022',
    // The exercise screen chunk (CodeMirror, marked, DOMPurify) is ~540 kB but
    // loaded on demand; the startup chunk stays small.
    chunkSizeWarningLimit: 600,
  },
  // Only the project tests: not those of worktrees in .claude/.
  test: {
    include: ['src/**/*.test.ts'],
  },
})
