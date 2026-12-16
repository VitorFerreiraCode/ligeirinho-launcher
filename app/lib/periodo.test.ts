import { describe, expect, it } from 'vitest'
import { noPeriodo } from './periodo'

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
