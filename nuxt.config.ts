// Ligeirinho Launcher — GPL-3.0-only
// Tauri não tem servidor: SPA + `nuxt generate` (mesmo modelo do Cubiq Launcher).
export default defineNuxtConfig({
  compatibilityDate: '2026-09-01',
  ssr: false,
  telemetry: false,
  devtools: { enabled: false },
  css: ['~/assets/css/main.css'],
  app: {
    head: {
      title: 'Ligeirinho Launcher',
      htmlAttrs: { lang: 'pt-BR' },
      link: [{ rel: 'icon', type: 'image/svg+xml', href: '/mascote-cabeca.svg' }],
    },
  },
  devServer: { port: 3000 },
  ignore: ['**/src-tauri/**', '**/referencias/**', '**/branding/**', '**/docs/**'],
  vite: {
    clearScreen: false,
    server: {
      strictPort: true,
      watch: { ignored: ['**/src-tauri/**', '**/referencias/**', '**/branding/**'] },
    },
  },
})
