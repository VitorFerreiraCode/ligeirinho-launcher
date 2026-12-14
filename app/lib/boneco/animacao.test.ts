import { describe, expect, it } from 'vitest'
import { batidaAsas, dobraAsas, ehPonta, poseParte, posePonta, quadroAtual, RITMO_ASAS } from './animacao'

// Regressão do commit 2ed8222: as asas batiam a 2,4 rad/s; o ritmo passou a 4 rad/s, fixo e só
// função do tempo (igual ao DesenhoCosmetico do mod).
describe('ritmo das asas', () => {
  it('usa 4 rad/s', () => {
    expect(RITMO_ASAS).toBe(4)
  })

  it('chega ao máximo (20°) em t = π/8 e repete a cada π/2 s', () => {
    const pico = Math.PI / 2 / RITMO_ASAS
    expect(pico).toBeCloseTo(Math.PI / 8)
    expect(batidaAsas(Math.PI / 8)).toBeCloseTo(20)
    for (const t of [0.1, 0.7, 1.3]) expect(batidaAsas(t + Math.PI / 2)).toBeCloseTo(batidaAsas(t))
    // Com o ritmo antigo (2,4), em π/8 o ângulo seria 20·sin(0,94) ≈ 16°.
    expect(batidaAsas(Math.PI / 8)).not.toBeCloseTo(20 * Math.sin((Math.PI / 8) * 2.4))
  })

  it('dobra as pontas com 0,9 rad de atraso e 16° de amplitude', () => {
    const t = (Math.PI / 2 + 0.9) / RITMO_ASAS
    expect(dobraAsas(t)).toBeCloseTo(16)
    expect(dobraAsas(0.9 / RITMO_ASAS)).toBeCloseTo(0)
  })

  it('abre as asas em sentidos opostos a partir da rotação base', () => {
    const t = Math.PI / 8
    expect(poseParte('asas', 'asa-esquerda', [1, 10, 2], t)?.rotacao).toEqual([1, 10 + batidaAsas(t), 2])
    expect(poseParte('asas', 'asa-direita', [1, 10, 2], t)?.rotacao).toEqual([1, 10 - batidaAsas(t), 2])
    expect(poseParte('asas', 'corpo', [1, 10, 2], t)).toBeNull()
  })

  it('dobra as pontas em sentidos opostos', () => {
    const t = 1
    expect(posePonta('ponta-esquerda', [0, 5, 0], t)).toEqual([0, 5 + dobraAsas(t), 0])
    expect(posePonta('ponta-direita', [0, 5, 0], t)).toEqual([0, 5 - dobraAsas(t), 0])
    expect(ehPonta('ponta-esquerda') && ehPonta('ponta-direita')).toBe(true)
    expect(ehPonta('asa-esquerda')).toBe(false)
  })
})

describe('outras animações', () => {
  it('capa afasta do corpo, com o sinal seguindo o y base', () => {
    expect(poseParte('capa', 'capa', [0, 0, 0], 0)?.rotacao).toEqual([7, 0, 0])
    expect(poseParte('capa', 'capa', [0, 180, 0], 0)?.rotacao).toEqual([-7, 180, 0])
  })

  it('flutuar sobe e desce 1 px e gira', () => {
    const pose = poseParte('flutuar', 'aureola', [0, 0, 0], 0.5)!
    expect(pose.deslocamentoY).toBeCloseTo(Math.sin(Math.PI / 2))
    expect(pose.rotacao[1]).toBeCloseTo((0.5 * 0.6 * 180) / Math.PI)
  })

  it('nenhuma não mexe nas partes', () => {
    expect(poseParte('nenhuma', 'x', [0, 0, 0], 3)).toBeNull()
  })

  it('troca o quadro da textura no tempo de cada quadro', () => {
    expect(quadroAtual(0, 100, 4)).toBe(0)
    expect(quadroAtual(0.25, 100, 4)).toBe(2)
    expect(quadroAtual(0.45, 100, 4)).toBe(0)
  })
})
