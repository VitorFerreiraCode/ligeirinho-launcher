// Lista os t('...') do app sem tradução em app/i18n/en/*.ts, e as traduções que ninguém usa.
// Uso: node scripts/i18n-faltando.mjs   (sai com código 1 se faltar algo)
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const raiz = fileURLToPath(new URL('../app/', import.meta.url))
function arquivos(d) {
  return readdirSync(d).flatMap((n) => {
    const p = join(d, n)
    if (statSync(p).isDirectory()) return n === 'i18n' ? [] : arquivos(p)
    return /\.(vue|ts)$/.test(n) ? [p] : []
  })
}
// t('...') e _t('...') (aspas simples, duplas ou crase sem ${}): o primeiro argumento literal.
const RE = /(?<![\w.$])_?t\(\s*(['"`])((?:\\.|(?!\1)[^\\])*)\1/g
const usados = new Map()
for (const f of arquivos(raiz)) {
  const s = readFileSync(f, 'utf8')
  for (const m of s.matchAll(RE)) {
    const chave = m[2].replace(/\\(['"`\\])/g, '$1').replace(/\\n/g, '\n')
    if (m[1] === '`' && chave.includes('${')) {
      console.log(`interpolação JS dentro de t(): ${f.replace(raiz, '')}: ${chave.slice(0, 60)}`)
      continue
    }
    usados.set(chave, f.replace(raiz, ''))
  }
}
const en = {}
for (const n of readdirSync(join(raiz, 'i18n/en'))) {
  const s = readFileSync(join(raiz, 'i18n/en', n), 'utf8')
  // Os dicionários são objetos literais simples: avalia o export default.
  const obj = new Function(s.replace(/^\s*export default/m, 'return'))()
  Object.assign(en, obj)
}
const faltando = [...usados].filter(([k]) => !(k in en))
const sobrando = Object.keys(en).filter((k) => !usados.has(k))
for (const [k, f] of faltando) console.log(`falta: ${f}: ${JSON.stringify(k)}`)
for (const k of sobrando) console.log(`sem uso: ${JSON.stringify(k)}`)
console.log(`${usados.size} textos, ${faltando.length} sem tradução, ${sobrando.length} traduções sem uso`)
process.exit(faltando.length ? 1 : 0)
