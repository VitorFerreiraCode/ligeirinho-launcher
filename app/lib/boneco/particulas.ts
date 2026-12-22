// Ligeirinho Launcher — GPL-3.0-only
// Partículas com desenho próprio (orbe, critico e encanto) na prévia: as mesmas contas do mod (client/mod/core,
// core/cosmeticos/ParticulasDesenhadas.java). Mudou lá, mude aqui. Puro: a posição só depende do tempo.
import type { Particulas } from './modelo'

export type FormaDesenhada = 'orbe' | 'critico' | 'encanto'

/** a = tom escuro, b = tom médio, c = cor cheia. */
export const DESENHOS: Record<FormaDesenhada, string[][]> = {
  orbe: [['..abba..', '.abbbba.', 'abbccbba', 'abccccba', 'abccccba', 'abbccbba', '.abbbba.', '..abba..']],
  critico: [['...bb...', 'b..bb..b', '.bbccbb.', '..cccc..', '..cccc..', '.bbccbb.', 'b..bb..b', '...bb...']],
  encanto: [
    ['bbbb.', 'b..b.', 'bccb.', 'b....', 'b..bb'], ['b.b.b', 'b.c.b', 'bbcbb', '..c..', '..b..'],
    ['bbbbb', '..c..', '.bcb.', 'b.c.b', '..b..'], ['b...b', '.b.b.', '..c..', '.b.b.', 'bbbbb'],
    ['.bbb.', 'b...b', 'b.c.b', 'b....', '.bbb.'], ['b.bbb', 'b.b..', 'bcb..', '..b.b', '..bbb'],
  ],
}

export const TONS: Record<string, number> = { a: 0.54, b: 0.85, c: 1 }

export const ehDesenhada = (forma: string): forma is FormaDesenhada => Object.hasOwn(DESENHOS, forma)

export const quantasDesenhadas = (p: Particulas) =>
  Math.max(1, Math.min(48, Math.round(p.quantidade * (p.forma === 'orbe' ? 2 : 2.5))))

/** Uma partícula num instante. Tamanho em px, giro em radianos e cor de 0 a 1. */
export interface EstadoParticula {
  x: number
  y: number
  z: number
  tamanho: number
  giro: number
  alfa: number
  cor: [number, number, number]
}

export type Rgb = [number, number, number]

export function lerCor(hex: string): Rgb {
  const n = /^#?[0-9a-f]{6}$/i.test(hex) ? parseInt(hex.replace('#', ''), 16) : 0xa78bfa
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** Valor fixo de 0 a 1 para cada par (partícula, sorteio). */
function acaso(i: number, s: number) {
  let n = (Math.imul(i, 374761393) + Math.imul(s, 668265263)) | 0
  n = Math.imul(n ^ (n >>> 13), 1274126177)
  return ((n ^ (n >>> 16)) & 0xffff) / 65535
}

/** Onde está e como aparece a partícula `i` em `t` segundos; escreve em `e`. */
export function calcularParticula(p: Particulas, c1: Rgb, c2: Rgb, i: number, t: number, e: EstadoParticula) {
  const orbe = p.forma === 'orbe', critico = p.forma === 'critico'
  const ciclo = acaso(i, 1) + t * p.velocidade * (orbe ? 0.22 : critico ? 0.75 : 0.36)
  const volta = Math.floor(ciclo), k = ciclo - volta
  // A cada volta a partícula sorteia outro lugar.
  const id = i + volta * 64
  const y0 = p.altura[0] + (p.altura[1] - p.altura[0]) * acaso(id, 3)
  let a = acaso(id, 2) * Math.PI * 2, raio: number, mistura: number, luz = 1, branco = 0
  e.giro = 0
  if (orbe) {
    // Flutua longe e, no fim, acelera para o corpo.
    const puxa = Math.max(0, (k - 0.55) / 0.45) ** 2
    raio = p.raio * (0.75 + 0.25 * acaso(id, 4)) * (1 - puxa * 0.85)
    a += k * 1.6
    e.y = y0 + Math.sin(t * 2.2 + i) * 1.1 * (1 - puxa) + (16 - y0) * puxa
    mistura = 0.5 + 0.5 * Math.sin(t * 6 + i * 1.9)
    e.tamanho = (2 + 1.1 * acaso(id, 5)) * (1 - puxa * 0.6)
    e.alfa = Math.min(1, k * 8, (1 - k) * 8)
  } else if (critico) {
    // Estoura para fora, perde força e cai girando; escurece antes de sumir.
    const v = 1 - (1 - k) ** 2.2
    raio = p.raio * (0.45 + 0.9 * v * (0.6 + 0.4 * acaso(id, 4)))
    e.y = y0 + 5 * v * acaso(id, 6) - 11 * k * k
    mistura = acaso(id, 5) > 0.6 ? 1 : 0
    luz = 1 - 0.45 * k
    e.giro = (acaso(id, 7) - 0.5) * 9 * k
    e.tamanho = (1.7 + 1.1 * acaso(id, 8)) * (1 - k * 0.55)
    e.alfa = Math.min(1, (1 - k) * 4)
  } else {
    // Nasce longe e mergulha em curva até o peito.
    const q = k * k
    raio = p.raio * (1 - q * 0.82)
    a += q * 1.1
    e.y = y0 + 5 * Math.sin(k * Math.PI) * (1 - q) + (19 - y0) * q
    mistura = acaso(id, 5)
    branco = 0.25 * k
    e.tamanho = 1.9 * (1 - q * 0.55)
    e.alfa = 0.95 * Math.min(1, k * 5, (1 - k) * 5)
  }
  e.x = Math.cos(a) * raio
  e.z = Math.sin(a) * raio
  for (let n = 0; n < 3; n++) {
    const c = c1[n]! * (1 - mistura) + c2[n]! * mistura
    e.cor[n] = (c + (1 - c) * branco) * luz
  }
}
