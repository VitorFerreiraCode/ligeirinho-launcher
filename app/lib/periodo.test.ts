import { describe, expect, it } from 'vitest'
import { eventoAberto, eventosAnteriores, itensNaTela, nomeDoEvento, noPeriodo } from './periodo'

const natal = { disponivelDe: '2026-12-01T00:00:00-03:00', disponivelAte: '2027-01-06T23:59:59-03:00' }
const em = (iso: string) => Date.parse(iso)

describe('período dos itens de evento', () => {
  it('abre e fecha no horário de Brasília', () => {
    expect(noPeriodo(natal, em('2026-12-01T02:59:59Z'))).toBe(false)
    expect(noPeriodo(natal, em('2026-12-01T03:00:00Z'))).toBe(true)
    expect(noPeriodo(natal, em('2027-01-07T02:59:59Z'))).toBe(true)
    expect(noPeriodo(natal, em('2027-01-07T03:00:00Z'))).toBe(false)
  })

  it('só um dos limites também vale', () => {
    expect(noPeriodo({ disponivelDe: natal.disponivelDe }, em('2030-01-01T00:00:00Z'))).toBe(true)
    expect(noPeriodo({ disponivelAte: natal.disponivelAte }, em('2020-01-01T00:00:00Z'))).toBe(true)
  })

  it('sem período (o núcleo manda nulo) ou com data ilegível, o item aparece', () => {
    expect(noPeriodo({})).toBe(true)
    expect(noPeriodo({ disponivelDe: null, disponivelAte: null })).toBe(true)
    expect(noPeriodo({ disponivelDe: 'dezembro', disponivelAte: 'janeiro' })).toBe(true)
  })
})

describe('eventos anteriores', () => {
  const item = (id: string, evento: string | null, disponivelDe: string | null, disponivelAte: string | null) => ({ id, evento, disponivelDe, disponivelAte })
  const catalogo = [
    item('capa-livre', null, null, null),
    item('capa-abobora', 'halloween-2026', '2026-10-20T00:00:00-03:00', '2026-10-31T23:59:59-03:00'),
    item('pet-morcego', 'halloween-2026', '2026-10-15T00:00:00-03:00', '2026-11-02T23:59:59-03:00'),
    item('capa-natal', 'natal-2026', natal.disponivelDe, natal.disponivelAte),
    item('capa-pascoa', 'pascoa-2027', '2027-03-20T00:00:00-03:00', '2027-03-30T23:59:59-03:00'),
  ]
  const semNada = () => true
  const resumo = (agora: string, filtro: (i: { id: string }) => boolean = semNada) =>
    eventosAnteriores(catalogo, filtro, em(agora)).map((e) => [e.id, e.itens.map((i) => i.id)])

  it('só os encerrados: antes de acabar, o atual e o futuro ficam de fora', () => {
    expect(resumo('2026-10-25T12:00:00Z')).toEqual([])
    expect(resumo('2026-12-17T12:00:00Z')).toEqual([['halloween-2026', ['capa-abobora', 'pet-morcego']]])
    expect(resumo('2027-01-07T02:59:59Z')).toEqual([['halloween-2026', ['capa-abobora', 'pet-morcego']]])
  })

  it('o evento entra na linha assim que acaba, com o mais recente primeiro', () => {
    expect(resumo('2027-01-07T03:00:00Z').map(([id]) => id)).toEqual(['natal-2026', 'halloween-2026'])
  })

  it('mostra só o que a pessoa não tem; quem tem tudo não vê o evento', () => {
    const sem = (...meus: string[]) => (i: { id: string }) => !meus.includes(i.id)
    expect(resumo('2026-12-17T12:00:00Z', sem('capa-abobora'))).toEqual([['halloween-2026', ['pet-morcego']]])
    expect(resumo('2026-12-17T12:00:00Z', sem('capa-abobora', 'pet-morcego'))).toEqual([])
  })

  it('o período do evento vai do primeiro início ao último fim dos itens', () => {
    const [halloween] = eventosAnteriores(catalogo, semNada, em('2026-12-17T12:00:00Z'))
    expect(halloween).toMatchObject({ de: '2026-10-15T00:00:00-03:00', ate: '2026-11-02T23:59:59-03:00' })
  })

  it('item sem evento, sem fim ou com data ilegível não vira evento anterior', () => {
    const soltos = [item('a', null, null, '2020-01-01T00:00:00Z'), item('b', 'x', '2020-01-01T00:00:00Z', null), item('c', 'y', null, 'ontem')]
    expect(eventosAnteriores(soltos, semNada, em('2030-01-01T00:00:00Z'))).toEqual([])
  })

  it('com a linha fechada, só a aba pede miniatura; aberta, os eventos também', () => {
    const daAba = [catalogo[0]!]
    const anteriores = eventosAnteriores(catalogo, semNada, em('2026-12-17T12:00:00Z'))
    expect(itensNaTela(daAba, anteriores, false).map((i) => i.id)).toEqual(['capa-livre'])
    expect(itensNaTela(daAba, anteriores, true).map((i) => i.id)).toEqual(['capa-livre', 'capa-abobora', 'pet-morcego'])
  })

  it('evento novo tira o nome do id', () => {
    expect(nomeDoEvento('halloween-2027')).toBe('Halloween 2027')
    expect(nomeDoEvento('festa-junina-2027')).toBe('Festa Junina 2027')
  })
})

describe('evento aberto no Início', () => {
  const itens = [
    { id: 'capa', evento: 'natal-2026', requer: null, ...natal },
    { id: 'insignia', evento: 'natal-2026', requer: 'tester', ...natal },
    { id: 'livre', evento: null, requer: null },
  ]
  const livres = (i: { requer: string | null }) => !i.requer

  it('traz só os itens que passam no filtro', () => {
    expect(eventoAberto(itens, livres, em('2026-12-24T12:00:00Z'))).toEqual({ id: 'natal-2026', ate: natal.disponivelAte, itens: [itens[0]] })
  })

  it('some fora do período ou sem item para mostrar', () => {
    expect(eventoAberto(itens, livres, em('2027-01-07T03:00:00Z'))).toBeNull()
    expect(eventoAberto([itens[1]!], livres, em('2026-12-24T12:00:00Z'))).toBeNull()
  })
})
