import { defineConfig } from 'vitest/config'

// Testes unitários das partes puras do app (sem Nuxt nem Tauri).
export default defineConfig({
  test: {
    include: ['app/**/*.test.ts'],
    environment: 'node',
  },
})
