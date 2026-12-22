import { describe, expect, it } from 'vitest'
import { validarModelo, type Parte } from './modelo'
import { AnimacaoPet, ESPECIES, especieDoModelo, ESPERA_DESCANSO, velocidadeDeMostra, type NomeEspecie } from './pets'

const DT = 1 / 60
const andar = (a: AnimacaoPet, segundos: number, velocidade: number) => {
  for (let t = 0; t < segundos; t += DT) a.avancar(DT, velocidade)
}

describe('animação dos pets', () => {
  it('dobra o joelho só para trás, sem a pata atravessar o chão', () => {
    const cos = (g: number) => Math.cos((g * Math.PI) / 180)
    const sen = (g: number) => Math.sin((g * Math.PI) / 180)
    for (const nome of ['rena', 'gato'] as const) {
      const a = new AnimacaoPet(nome), e = ESPECIES[nome].pernas
      let dobra = 0
      for (let t = 0; t < 44; t += DT) {
        a.avancar(DT, velocidadeDeMostra(t))
        const p = a.posar(), c = p.corpo
        for (let i = 0; i < 4; i++) {
          const coxa = c.x + p.coxa[i]!, canela = coxa + p.canela[i]!
          const pata = c.y + e.quadrilY * cos(c.x) - (i < 2 ? 1 : -1) * e.quadrilZ * sen(c.x) - e.osso * (cos(coxa) + cos(canela)) - Math.abs(sen(canela))
          expect(p.canela[i]).toBeGreaterThanOrEqual(0)
          expect(pata).toBeGreaterThan(-0.001)
          if (a.descanso < 0.01) dobra = Math.max(dobra, p.canela[i]!)
        }
      }
      expect(dobra).toBeGreaterThan(45)
    }
  })

  it('o rabo em gomos ondula e as pontas das asas dobram iguais dos dois lados', () => {
    for (const nome of ['gato', 'dragao'] as const) {
      const a = new AnimacaoPet(nome)
      let diferenca = 0
      for (let t = 0; t < 10; t += DT) {
        a.avancar(DT, 0)
        const p = a.posar()
        diferenca = Math.max(diferenca, Math.abs(p.parte('rabo-2')!.giro - p.parte('rabo-4')!.giro))
        expect(p.parte('ponta-pet-esquerda')!.z).toBeCloseTo(-p.parte('ponta-pet-direita')!.z + 0)
      }
      expect(diferenca).toBeGreaterThan(5)
      expect(a.posar().parte('rabo-5')).toBeNull()
    }
  })

  it('as patas do dragão remam no ar', () => {
    const a = new AnimacaoPet('dragao')
    const x: number[] = []
    for (let t = 0; t < 5; t += DT) {
      a.avancar(DT, 0)
      x.push(a.posar().parte('pata-0')!.x)
    }
    expect(Math.max(...x) - Math.min(...x)).toBeGreaterThan(20)
  })

  it('a passada acompanha a velocidade', () => {
    const devagar = new AnimacaoPet('rena'), rapido = new AnimacaoPet('rena')
    devagar.avancar(DT, 2)
    rapido.avancar(DT, 4)
    expect(rapido.fase).toBeCloseTo(2 * devagar.fase)
  })

  it('descansa depois de um tempo parado e levanta para andar', () => {
    for (const nome of Object.keys(ESPECIES) as NomeEspecie[]) {
      const a = new AnimacaoPet(nome)
      andar(a, ESPERA_DESCANSO - 0.5, 0)
      expect(a.descanso).toBe(0)
      andar(a, 4, 0)
      expect(a.descanso).toBeGreaterThan(0.95)
      andar(a, 1, 4)
      expect(a.descanso).toBeLessThan(0.05)
    }
  })

  it('o boneco de neve desliza e o slime só pula andando', () => {
    const boneco = new AnimacaoPet('boneco')
    andar(boneco, 2, 4)
    expect(boneco.posar().corpo.x).toBeGreaterThan(3)
    expect(boneco.posar().parte('perna-1')?.x).toBe(0)
    const slime = new AnimacaoPet('slime')
    andar(slime, 1, 0)
    expect(slime.posar().corpo.y).toBe(0)
    let alto = 0
    for (let t = 0; t < 2; t += DT) {
      slime.avancar(DT, 4)
      alto = Math.max(alto, slime.posar().corpo.y)
    }
    expect(alto).toBeGreaterThan(5)
  })

  it('a prévia passa por parado, andando e correndo', () => {
    expect([1, 5, 9, 15, 23].map(velocidadeDeMostra)).toEqual([0, 1.8, 5.2, 0, 0])
  })

  it('só mexe nas partes conhecidas', () => {
    expect(new AnimacaoPet('gato').posar().parte('chifre-esquerda')).toBeNull()
  })
})

describe('espécie pelo modelo', () => {
  const parte = (nome: string, filhos: Partial<Parte>[] = []) => ({ nome, osso: 'pet', pivo: [0, 0, 0], caixas: [], filhos })
  const perna = parte('perna-1')
  it.each([
    ['rena', [perna], 'rena'],
    ['gato', [perna], 'gato'],
    ['rena', [], 'boneco'], // modelo antigo, sem pernas separadas
    ['boneco', [], 'boneco'],
    ['slime', [], 'slime'],
    ['dragao', [], 'dragao'],
    ['fantasma', [], 'fantasma'],
  ])('%s com %j é %s', (nome, filhos, especie) => {
    expect(especieDoModelo(validarModelo({ textura: [16, 16], partes: [parte(nome, filhos as Partial<Parte>[])] }))).toBe(especie)
  })
})
