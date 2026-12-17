// Leitura do corpo do PR e dos itens extras.
import { describe, expect, it } from 'vitest'
import { itemParaApi, lerExtras, secaoDoTester } from './itens-teste.mjs'

const CORPO = `## Como o tester confere

1. Abra a aba Testes.

## Detalhes para o tester

### O que foi feito
O texto fica **salvo**.

### Para que serve
Não perder o que escreveu.

### O que testar
Se o texto volta.

### Como testar
1. Escreva algo.
2. Saia e volte.

## Checklist
- [x] ok
`

describe('itens de teste', () => {
  it('separa o que conferir dos detalhes', () => {
    expect(itemParaApi({ titulo: 'Rascunho', descricao: CORPO })).toEqual({
      titulo: 'Rascunho', descricao: '1. Abra a aba Testes.',
      detalhes: { feito: 'O texto fica salvo.', objetivo: 'Não perder o que escreveu.', oQueTestar: 'Se o texto volta.', passos: ['Escreva algo.', 'Saia e volte.'] },
    })
    expect(secaoDoTester(CORPO)).not.toContain('Detalhes')
  })

  it('sem a seção, fica só o que conferir', () => {
    expect(itemParaApi({ titulo: 'X', descricao: 'Texto livre.' })).toEqual({ titulo: 'X', descricao: 'Texto livre.' })
  })

  it('itens extras aceitam detalhes com quebras', () => {
    const itens = lerExtras(String.raw`A | confira A | Veja a tela.\n1. Abra\n2. Olhe\nB | confira B`)
    expect(itens).toHaveLength(2)
    expect(itemParaApi(itens[0])).toMatchObject({ descricao: 'confira A', detalhes: { oQueTestar: 'Veja a tela.', passos: ['Abra', 'Olhe'] } })
    expect(itemParaApi(itens[1])).not.toHaveProperty('detalhes')
  })
})
