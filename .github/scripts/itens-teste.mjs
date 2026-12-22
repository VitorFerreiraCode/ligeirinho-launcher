#!/usr/bin/env node
// Itens do checklist de teste: lê o corpo do PR e o campo itens_extras do versao-teste.yml.
// O mesmo arquivo está no launcher (.github/scripts) e no client (scripts): mude os dois.
//
//   ITENS_EXTRAS='Título | o que conferir | detalhes' node itens-teste.mjs   (imprime os itens em JSON)
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const semComentarios = (texto) => String(texto ?? '').replace(/\r/g, '').replace(/<!--[\s\S]*?-->/g, '')

/** Texto do PR pronto para mostrar: sem emoji, comentários HTML, assinaturas e títulos que quebrem a página. */
export function limparTexto(texto, max) {
  const limpo = semComentarios(texto)
    .split('\n')
    .filter((linha) => !/^\s*🤖 Generated with|Generated with \[|^Co-Authored-By:/iu.test(linha))
    .map((linha) => linha.replace(/^#{1,6}\s+(.+)$/, '**$1**'))
    .join('\n')
    .replace(/[\p{Extended_Pictographic}\u{FE0F}\u{200D}]/gu, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
  return limpo.length > max ? `${limpo.slice(0, max - 1)}…` : limpo
}

/** Divide o corpo na seção "## <titulo>". Null se ela não existir. */
function separarSecao(texto, titulo) {
  const partes = semComentarios(texto).split(new RegExp(`^##[ \\t]+${titulo}[ \\t]*$`, 'im'))
  if (partes.length < 2) return null
  const depois = partes.slice(1).join('\n')
  const fim = depois.search(/^#{1,2}[ \t]/m)
  return { secao: fim < 0 ? depois : depois.slice(0, fim), resto: `${partes[0]}${fim < 0 ? '' : depois.slice(fim)}` }
}

/** Só a seção "Como o tester confere" do modelo de PR; sem ela, o texto inteiro menos os detalhes. */
export function secaoDoTester(texto) {
  return separarSecao(texto, 'Como o tester confere')?.secao
    ?? separarSecao(texto, 'Detalhes para o tester')?.resto
    ?? semComentarios(texto)
}

const CAMPOS = { 'o que foi feito': 'feito', 'para que serve': 'objetivo', 'o que testar': 'oQueTestar', 'como testar': 'passos' }
const SUBTITULO = /^\s*(?:#{1,6}\s*)?(?:\*\*)?(O que foi feito|Para que serve|O que testar|Como testar)(?:\*\*)?\s*(?::(?:\*\*)?\s*(.*))?$/i
const MARCA = /^\s*(?:\d+[.)]|[-*])\s+/

/** Uma linha por passo. Com numeração ou hífen, a linha sem marca continua o passo anterior. */
function lerPassos(linhas) {
  const cheias = linhas.filter((l) => l.trim())
  const temMarca = cheias.some((l) => MARCA.test(l))
  const passos = []
  for (const linha of cheias) {
    if (!temMarca || MARCA.test(linha) || !passos.length) passos.push(linha.replace(MARCA, '').trim())
    else passos[passos.length - 1] += ` ${linha.trim()}`
  }
  return passos
}

/**
 * { feito, objetivo, oQueTestar, passos[] } a partir dos subtítulos. Num texto sem subtítulos, as linhas
 * numeradas são os passos e o resto é o que testar. Null se não houver nada escrito.
 */
export function lerDetalhes(texto) {
  const limpo = semComentarios(texto)
    .split('\n')
    .filter((linha) => !/Generated with \[|^Co-Authored-By:/i.test(linha))
    .map((linha) => linha.replace(/\*\*|`/g, '').replace(/[\p{Extended_Pictographic}\u{FE0F}\u{200D}]/gu, ''))
  const linhas = { feito: [], objetivo: [], oQueTestar: [], passos: [] }
  const temSubtitulo = limpo.some((l) => SUBTITULO.test(l))
  let campo = 'oQueTestar'
  for (const linha of limpo) {
    const subtitulo = SUBTITULO.exec(linha)
    if (subtitulo) {
      campo = CAMPOS[subtitulo[1].toLowerCase()]
      if (subtitulo[2]) linhas[campo].push(subtitulo[2])
    } else linhas[!temSubtitulo && /^\s*\d+[.)]\s/.test(linha) ? 'passos' : campo].push(linha)
  }
  const junto = (l) => l.join('\n').replace(/\n{3,}/g, '\n\n').trim()
  const detalhes = { feito: junto(linhas.feito), objetivo: junto(linhas.objetivo), oQueTestar: junto(linhas.oQueTestar), passos: lerPassos(linhas.passos) }
  return detalhes.feito || detalhes.objetivo || detalhes.oQueTestar || detalhes.passos.length ? detalhes : null
}

/** Item da tag pronto para a API: só o que o tester confere e os detalhes já separados. */
export function itemParaApi(item) {
  const { detalhes: texto, ...resto } = item
  const detalhes = lerDetalhes(texto ?? separarSecao(item.descricao, 'Detalhes para o tester')?.secao)
  return {
    ...resto,
    descricao: limparTexto(secaoDoTester(item.descricao), 4000) || 'Confira se funciona como o título descreve.',
    ...(detalhes ? { detalhes } : {}),
  }
}

/**
 * Itens sem PR: 'Título | o que conferir | detalhes', um por linha. O formulário do GitHub tem uma linha só,
 * então \n escrito no texto também quebra. Depois de um item com detalhes, a linha sem "|" continua os detalhes.
 */
export function lerExtras(texto) {
  const itens = []
  let comDetalhes = null
  for (const linha of String(texto ?? '').replace(/\r/g, '').replace(/\\n/g, '\n').split('\n')) {
    if (comDetalhes && !linha.includes('|')) {
      comDetalhes.detalhes += `\n${linha}`
      continue
    }
    const [titulo, descricao = '', ...detalhes] = linha.split('|')
    const item = { titulo: titulo.trim().slice(0, 256), descricao: descricao.trim(), repo: '', pr: null, branch: '', url: '' }
    if (detalhes.length) item.detalhes = detalhes.join('|').trim()
    comDetalhes = detalhes.length ? item : null
    if (item.titulo) itens.push(item)
  }
  return itens
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  console.log(JSON.stringify(lerExtras(process.env.ITENS_EXTRAS)))
}
