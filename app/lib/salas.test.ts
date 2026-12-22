import { describe, expect, it } from 'vitest'
import { codigoValido, normalizarCodigo, salaDoConvite } from './salas'

describe('salas', () => {
  it('normaliza e valida o código', () => {
    expect(normalizarCodigo(' abc-234 ')).toBe('ABC234')
    expect(codigoValido('ABC234')).toBe(true)
    expect(codigoValido('ABC10O')).toBe(false)
    expect(codigoValido('ABC23')).toBe(false)
  })

  it('reconhece o convite para a sala', () => {
    expect(salaDoConvite('sala-abc234.ligeirinho.invalid')).toBe('ABC234')
    expect(salaDoConvite('mush.com.br')).toBeNull()
    expect(salaDoConvite('sala-abc100.ligeirinho.invalid')).toBeNull()
  })
})
