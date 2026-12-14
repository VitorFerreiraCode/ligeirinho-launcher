import { describe, expect, it } from 'vitest'
import { validarModelo } from './modelo'
import { regioesCaixa } from './uv'

const caixa = { de: [0, 0, 0], tamanho: [2, 2, 2], uv: [0, 0] }

describe('validarModelo', () => {
  it('lê asas com pontas filhas, herdando o osso da pai', () => {
    const m = validarModelo({
      textura: [64, 32],
      animacao: 'asas',
      partes: [{ nome: 'asa-esquerda', osso: 'corpo', pivo: [2, 20, -2], caixas: [caixa], filhos: [{ nome: 'ponta-esquerda', pivo: [8, 0, 0], caixas: [caixa] }] }],
    })
    expect(m.animacao).toBe('asas')
    expect(m.partes[0]!.rotacao).toEqual([0, 0, 0])
    expect(m.partes[0]!.filhos![0]!.osso).toBe('corpo')
    expect(m.partes[0]!.caixas[0]).toEqual({ de: [0, 0, 0], tamanho: [2, 2, 2], uv: [0, 0], inflar: 0, espelhar: false })
    expect(m.particulas).toBeNull()
    expect(m.msPorQuadro).toBe(100)
    expect(m.quadros).toBeUndefined()
  })

  it('usa os padrões e limites das partículas e dos quadros', () => {
    const m = validarModelo({ textura: [16, 16], animacao: 'girar', partes: [], particulas: { cor: '#fff', quantidade: 500 }, quadros: 3.7, msPorQuadro: 8 })
    expect(m.animacao).toBe('nenhuma')
    expect(m.particulas).toEqual({ cor: '#fff', cor2: '#fff', quantidade: 60, forma: 'faisca', altura: [4, 30], raio: 10, velocidade: 1 })
    expect(m.quadros).toBe(3)
    expect(m.msPorQuadro).toBe(100)
  })

  it('recusa JSON inválido', () => {
    expect(() => validarModelo(null)).toThrow('modelo vazio')
    expect(() => validarModelo({ textura: [0, 8] })).toThrow('textura')
    expect(() => validarModelo({ textura: [8, 8], partes: [{ pivo: [0, 0, 0] }] })).toThrow('parte sem osso')
    const muitas = Array.from({ length: 257 }, () => caixa)
    expect(() => validarModelo({ textura: [8, 8], partes: [{ osso: 'cabeca', pivo: [0, 0, 0], caixas: muitas }] })).toThrow('caixas demais')
  })
})

describe('regioesCaixa', () => {
  it('desdobra a cabeça 8×8×8 como o Minecraft', () => {
    expect(regioesCaixa(0, 0, [8, 8, 8])).toEqual({
      cima: [8, 0, 8, 8],
      baixo: [16, 0, 8, 8],
      direita: [0, 8, 8, 8],
      frente: [8, 8, 8, 8],
      esquerda: [16, 8, 8, 8],
      tras: [24, 8, 8, 8],
    })
  })
})
