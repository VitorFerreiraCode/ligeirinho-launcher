import { defineConfig } from 'vitest/config'

// Testes unitários das partes puras do app (sem Nuxt nem Tauri) e dos scripts dos workflows.
export default defineConfig({
  test: {
    include: ['app/**/*.test.ts', '.github/scripts/*.test.mjs'],
    environment: 'node',
  },
})
