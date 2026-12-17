import { readFile } from 'node:fs/promises'
import { stripTypeScriptTypes } from 'node:module'
import { compileScript, parse } from 'vue/compiler-sfc'
import { defineConfig } from 'vitest/config'

// Compila os .vue que os testes importam, com os auto-imports do Vue que o Nuxt daria.
const componentes = {
  name: 'componentes-vue',
  enforce: 'pre' as const,
  async load(id: string) {
    if (!id.endsWith('.vue')) return null
    const { descriptor } = parse(await readFile(id, 'utf8'), { filename: id })
    const { content } = compileScript(descriptor, { id: 'teste', inlineTemplate: true })
    return `import { nextTick, onMounted, ref, useId, watch } from 'vue'\n${stripTypeScriptTypes(content)}`
  },
}

// Testes unitários do app (sem Nuxt nem Tauri) e dos scripts dos workflows.
export default defineConfig({
  plugins: [componentes],
  test: {
    include: ['app/**/*.test.ts', '.github/scripts/*.test.mjs'],
    environment: 'node',
  },
})
