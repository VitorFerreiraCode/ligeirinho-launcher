import { beforeEach, describe, expect, it, vi } from 'vitest'
import { apagarRascunhos, chaveDoTeste, guardarComLog, guardarItem, lerRascunhos } from './rascunhos'

const item = (mensagem: string, status: 'com_bug' | null = 'com_bug') => ({ status, mensagem, print: null, nomePrint: '' })
let disco: Map<string, string>

beforeEach(() => {
  disco = new Map()
  vi.stubGlobal('localStorage', { getItem: (k: string) => disco.get(k) ?? null, setItem: (k: string, v: string) => disco.set(k, v) })
})

describe('rascunhos do checklist', () => {
  it('guarda por teste e por item e lê de volta', async () => {
    const teste = chaveDoTeste({ id: '7', versao: '1.0.4-tester.1' })
    expect(guardarItem(teste, '1', item('travou'))).toBe(true)
    guardarItem(teste, '2', item('', null))
    guardarComLog(teste, false)
    expect(await lerRascunhos(teste)).toEqual({ itens: { 1: item('travou') }, comLog: false })
    expect(await lerRascunhos(chaveDoTeste({ id: '7', versao: '1.0.4-tester.2' }))).toEqual({ itens: {}, comLog: true })
  })

  it('apaga só os itens enviados', async () => {
    guardarItem('7@1', '1', item('a'))
    guardarItem('7@1', '2', item('b'))
    await apagarRascunhos('7@1', ['1'])
    expect((await lerRascunhos('7@1')).itens).toEqual({ 2: item('b') })
    await apagarRascunhos('7@1', ['2'])
    expect([...disco.values()]).toEqual(['{}'])
  })

  it('sem o print no disco, mantém o texto e esquece o nome do arquivo', async () => {
    guardarItem('7@1', '1', { status: 'com_bug', mensagem: 'a', print: 'data:', nomePrint: 'tela.png' })
    expect((await lerRascunhos('7@1')).itens[1]).toEqual(item('a'))
  })

  it('avisa quando não dá para gravar e aguenta conteúdo estragado', async () => {
    disco.set('ligeirinho.rascunhos-teste', '{quebrado')
    expect((await lerRascunhos('7@1')).itens).toEqual({})
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => { throw new Error('cheio') } })
    expect(guardarItem('7@1', '1', item('a'))).toBe(false)
  })
})
