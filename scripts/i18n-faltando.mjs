// Confere as traduções: todo t('...') do app precisa existir em cada idioma de app/i18n/, com os
// mesmos {marcadores}. Também aponta traduções que ninguém usa.
// Uso: npm run i18n   (sai com código 1 se faltar algo)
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
let erros = 0
const erro = (texto) => {
  erros++
  console.log(texto)
}

// t('...') e _t('...') (aspas simples, duplas ou crase sem ${}): o primeiro argumento literal.
const RE = /(?<![\w.$])_?t\(\s*(['"`])((?:\\.|(?!\1)[^\\])*)\1/g
const usados = new Map()
for (const f of arquivos(raiz).sort()) {
  const nome = f.replace(raiz, '')
  for (const m of readFileSync(f, 'utf8').matchAll(RE)) {
    const chave = m[2].replace(/\\(['"`\\])/g, '$1').replace(/\\n/g, '\n')
    if (m[1] === '`' && chave.includes('${')) erro(`interpolação JS dentro de t(): ${nome}: ${chave.slice(0, 60)}`)
    else if (!usados.has(chave)) usados.set(chave, nome)
  }
}

const marcadores = (s) => [...new Set(s.match(/\{\w+\}/g))].sort().join(' ')
const i18n = join(raiz, 'i18n')
for (const idioma of readdirSync(i18n).filter((n) => statSync(join(i18n, n)).isDirectory())) {
  const dic = {}
  for (const n of readdirSync(join(i18n, idioma))) {
    const s = readFileSync(join(i18n, idioma, n), 'utf8')
    // Os dicionários são objetos literais simples: avalia o export default.
    Object.assign(dic, new Function(s.replace(/^\s*export default/m, 'return'))())
  }
  const faltando = [...usados].filter(([k]) => !dic[k]?.trim())
  for (const f of new Set(faltando.map(([, f]) => f))) {
    erro(`${idioma}: falta em ${f}`)
    for (const [k] of faltando.filter(([, g]) => g === f)) console.log(`  ${JSON.stringify(k)}`)
  }
  for (const [k, v] of Object.entries(dic)) {
    if (marcadores(k) !== marcadores(v)) erro(`${idioma}: marcadores diferentes: ${JSON.stringify(k)} -> ${JSON.stringify(v)}`)
    if (!usados.has(k)) console.log(`${idioma}: sem uso: ${JSON.stringify(k)}`)
  }
  console.log(`${idioma}: ${usados.size} textos, ${faltando.length} sem tradução`)
}
process.exit(erros ? 1 : 0)
