import { describe, expect, it } from 'vitest'
import { aceita, caminhoCurto, comValorAtual, opcoesMinima } from './java'

describe('Java e memória', () => {
  it('confere a versão do Java contra a faixa da instância', () => {
    expect(aceita({ minimo: 8, maximo: 8 }, 8)).toBe(true)
    expect(aceita({ minimo: 8, maximo: 8 }, 17)).toBe(false)
    expect(aceita({ minimo: 8, maximo: 16 }, 11)).toBe(true)
    expect(aceita({ minimo: 17, maximo: null }, 25)).toBe(true)
    expect(aceita({ minimo: 21, maximo: null }, 17)).toBe(false)
  })

  it('a memória inicial nunca passa da máxima', () => {
    expect(opcoesMinima(4096)).toEqual([512, 1024, 2048, 3072, 4096])
    expect(Math.max(...opcoesMinima(6000))).toBeLessThanOrEqual(6000)
    expect(opcoesMinima(300)).toEqual([300])
    expect(comValorAtual([512, 1024], 768)).toEqual([512, 768, 1024])
    expect(comValorAtual([512, 1024], null)).toEqual([512, 1024])
  })

  it('corta caminhos longos no meio', () => {
    expect(caminhoCurto('/usr/bin/java')).toBe('/usr/bin/java')
    const c = caminhoCurto('/usr/lib/jvm/java-21-openjdk-amd64-com-um-nome-enorme/bin/java', 21)
    expect(c).toHaveLength(21)
    expect(c.endsWith('bin/java')).toBe(true)
  })
})
