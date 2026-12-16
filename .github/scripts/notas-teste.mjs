#!/usr/bin/env node
// Descrição da release de teste do launcher, em Markdown, a partir da tag anotada que o
// versao-teste.yml cria (resumo, Minecraft e ITENS_JSON_BASE64).
//
//   node .github/scripts/notas-teste.mjs v1.0.4-tester.1
import { execFileSync } from 'node:child_process'

const tag = process.argv[2]
if (!/^v[0-9A-Za-z][0-9A-Za-z.+-]*-tester\.\d+$/.test(tag ?? '')) {
  console.error('uso: notas-teste.mjs v<versão>-tester.<n>')
  process.exit(1)
}

const ler = (formato) => execFileSync('git', ['for-each-ref', `--format=${formato}`, `refs/tags/${tag}`], { encoding: 'utf8' }).trim()
// Tag leve não tem texto próprio: o conteúdo seria o do commit.
const corpo = ler('%(objecttype)') === 'tag' ? ler('%(contents)') : ''

/** Texto do PR pronto para a lista: sem emoji, comentários HTML, assinaturas e títulos que quebrem a página. */
function limpar(texto, max) {
  const limpo = String(texto ?? '')
    .replace(/\r/g, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .split('\n')
    .filter((linha) => !/^\s*🤖 Generated with|Generated with \[|^Co-Authored-By:/iu.test(linha))
    .map((linha) => linha.replace(/^#{1,6}\s+(.+)$/, '**$1**'))
    .join('\n')
    .replace(/[\p{Extended_Pictographic}\u{FE0F}\u{200D}]/gu, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
  return limpo.length > max ? `${limpo.slice(0, max - 1)}…` : limpo
}

/** Só a seção "Como o tester confere" do modelo de PR; sem ela, o texto inteiro. */
function secaoDoTester(texto) {
  const corpoPr = String(texto ?? '').replace(/\r/g, '').replace(/<!--[\s\S]*?-->/g, '')
  const partes = corpoPr.split(/^##[ \t]+Como o tester confere[ \t]*$/im)
  return partes.length > 1 ? partes[1].split(/^#{1,2}[ \t]/m)[0] : corpoPr
}

function lerItens() {
  const codificado = /^ITENS_JSON_BASE64:(.+)$/m.exec(corpo)?.[1]
  if (!codificado) return []
  try {
    const itens = JSON.parse(Buffer.from(codificado, 'base64').toString('utf8'))?.itens
    return Array.isArray(itens) ? itens : []
  } catch {
    console.error(`aviso: lista de itens inválida na tag ${tag}`)
    return []
  }
}

const versao = tag.slice(1)
const resumo = limpar(corpo.split('\n')[0], 1000) || `Versão de teste ${versao} do Ligeirinho Launcher.`
const minecraft = /^Minecraft:[ \t]*(.+)$/m.exec(corpo)?.[1].trim()
let itens = lerItens()
if (!itens.length) itens = [{ titulo: 'Versão completa', descricao: 'Use o launcher normalmente e conte o que não funcionar como esperado.' }]

console.log(`${resumo}

Esta é uma versão de teste do Ligeirinho Launcher, feita para os testers. Ela pode ter falhas. Para jogar no dia a dia, use a versão estável.

## Versões do Minecraft

${minecraft ? `Teste nestas versões: ${minecraft}.` : 'Teste na versão do Minecraft que você costuma jogar.'}

## Como instalar

1. Abra o launcher, entre em **Configurações**, escolha **Ativar key** e ative a sua key de tester.
2. Atualize pelo próprio launcher ou baixe o instalador do seu sistema nos arquivos desta página.
3. Abra a aba **Testes** na barra lateral, confira cada item e envie as suas respostas.

## O que conferir

${itens.map((item, i) => `### ${i + 1}. ${limpar(item.titulo, 256).replace(/\n/g, ' ')}\n\n${limpar(secaoDoTester(item.descricao), 1000) || 'Confira se funciona como o título descreve.'}`).join('\n\n')}`)
