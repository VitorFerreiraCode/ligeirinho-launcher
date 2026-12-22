import { describe, expect, it } from 'vitest'
import type { Particulas } from './modelo'
import { calcularParticula, DESENHOS, ehDesenhada, lerCor, quantasDesenhadas, type EstadoParticula, type FormaDesenhada } from './particulas'

const FORMAS = Object.keys(DESENHOS) as FormaDesenhada[]
const particulas = (forma: FormaDesenhada): Particulas => ({ cor: '#a78bfa', cor2: '#7c3aed', quantidade: 9, forma, altura: [4, 30], raio: 10, velocidade: 1 })
const novo = (): EstadoParticula => ({ x: 0, y: 0, z: 0, tamanho: 0, giro: 0, alfa: 0, cor: [0, 0, 0] })

describe('partículas com desenho', () => {
  it('só as formas novas; os desenhos são quadrados', () => {
    for (const f of ['faisca', 'orbita', 'chama', 'neve', 'toString']) expect(ehDesenhada(f)).toBe(false)
    for (const f of FORMAS) for (const d of DESENHOS[f]) for (const l of d) expect(l).toHaveLength(d.length)
  })

  it('anda sem saltar enquanto aparece', () => {
    const a = novo(), b = novo(), c = lerCor('#a78bfa')
    for (const f of FORMAS) {
      const p = particulas(f)
      for (let i = 0; i < quantasDesenhadas(p); i++) {
        for (let q = 0; q < 600; q++) {
          calcularParticula(p, c, c, i, q / 60, a)
          calcularParticula(p, c, c, i, (q + 1) / 60, b)
          if (Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z) > 1.6) expect(a.alfa).toBeLessThan(0.2)
          expect(a.cor.every((n) => n >= 0 && n <= 1)).toBe(true)
        }
      }
    }
  })

  // Os mesmos números estão em ParticulasDesenhadasTest.java, no mod: a prévia tem de bater com o jogo.
  it('faz a mesma conta do mod', () => {
    const e = novo(), c = lerCor('#a78bfa')
    const s = FORMAS.map((f) => {
      calcularParticula(particulas(f), c, c, 5, 12.5, e)
      return `${f} ${[e.x, e.y, e.z, e.tamanho, e.alfa].map((n) => n.toFixed(2)).join(' ')};`
    }).join('')
    expect(s).toBe('orbe -0.73 30.95 9.07 2.05 1.00;critico -5.91 20.31 -4.21 1.95 1.00;encanto -9.29 10.36 0.38 1.81 0.95;')
  })
})
