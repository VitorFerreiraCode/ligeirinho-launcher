#!/usr/bin/env node
// Descrição da release de teste do launcher, em Markdown, a partir da tag anotada que o
// versao-teste.yml cria (resumo, Minecraft e ITENS_JSON_BASE64). Com --itens, imprime a lista
// em JSON para registrar na API, com os detalhes do botão "Não entendi" separados.
//
//   node .github/scripts/notas-teste.mjs v1.0.4-tester.1 [--itens]
import { execFileSync } from 'node:child_process'
import { itemParaApi, limparTexto, secaoDoTester } from './itens-teste.mjs'

const tag = process.argv[2]
if (!/^v[0-9A-Za-z][0-9A-Za-z.+-]*-tester\.\d+$/.test(tag ?? '')) {
  console.error('uso: notas-teste.mjs v<versão>-tester.<n> [--itens]')
  process.exit(1)
}

const ler = (formato) => execFileSync('git', ['for-each-ref', `--format=${formato}`, `refs/tags/${tag}`], { encoding: 'utf8' }).trim()
// Tag leve não tem texto próprio: o conteúdo seria o do commit.
const corpo = ler('%(objecttype)') === 'tag' ? ler('%(contents)') : ''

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

/** A página da release. Os detalhes do item ficam de fora: eles aparecem no launcher. */
function notas(itens) {
  const versao = tag.slice(1)
  const resumo = limparTexto(corpo.split('\n')[0], 1000) || `Versão de teste ${versao} do Ligeirinho Launcher.`
  const minecraft = /^Minecraft:[ \t]*(.+)$/m.exec(corpo)?.[1].trim()
  const lista = itens.length ? itens : [{ titulo: 'Versão completa', descricao: 'Use o launcher normalmente e conte o que não funcionar como esperado.' }]
  return `${resumo}

Esta é uma versão de teste do Ligeirinho Launcher, feita para os testers. Ela pode ter falhas. Para jogar no dia a dia, use a versão estável.

## Versões do Minecraft

${minecraft ? `Teste nestas versões: ${minecraft}.` : 'Teste na versão do Minecraft que você costuma jogar.'}

## Como instalar

1. Abra o launcher, entre em **Configurações**, escolha **Ativar key** e ative a sua key de tester.
2. Atualize pelo próprio launcher ou baixe o instalador do seu sistema nos arquivos desta página.
3. Abra a aba **Testes** na barra lateral, confira cada item e envie as suas respostas.

## O que conferir

${lista.map((item, i) => `### ${i + 1}. ${limparTexto(item.titulo, 256).replace(/\n/g, ' ')}\n\n${limparTexto(secaoDoTester(item.descricao), 1000) || 'Confira se funciona como o título descreve.'}`).join('\n\n')}`
}

const itens = lerItens()
console.log(process.argv.includes('--itens') ? JSON.stringify(itens.map(itemParaApi)) : notas(itens))
