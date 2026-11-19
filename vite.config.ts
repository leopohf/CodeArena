import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

// Tauri espera un puerto fijo y no debe ocultar sus errores de Rust en la consola.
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
  },
  // Solo los tests del proyecto: no los de worktrees en .claude/.
  test: {
    include: ['src/**/*.test.ts'],
  },
})
