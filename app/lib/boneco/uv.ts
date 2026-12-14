// Ligeirinho Launcher — GPL-3.0-only
// Desdobramento da textura de uma caixa no padrão do Minecraft. Puro.
import type { Vec3 } from './modelo'

export type NomeFace = 'frente' | 'tras' | 'direita' | 'esquerda' | 'cima' | 'baixo'

/** Região na textura: origem (u, v) e tamanho (largura, altura), em pixels. */
export type Regiao = [number, number, number, number]

/**
 * Regiões das seis faces de uma caixa `w×h×d` desdobrada a partir de `(u, v)`:
 *
 * | Face          | Origem          | Tamanho |
 * | cima          | (u+d, v)        | w×d |
 * | baixo         | (u+d+w, v)      | w×d |
 * | direita (−x)  | (u, v+d)        | d×h |
 * | frente (+z)   | (u+d, v+d)      | w×h |
 * | esquerda (+x) | (u+d+w, v+d)    | d×h |
 * | trás (−z)     | (u+2d+w, v+d)   | w×h |
 */
export function regioesCaixa(u: number, v: number, [w, h, d]: Vec3): Record<NomeFace, Regiao> {
  return {
    cima: [u + d, v, w, d],
    baixo: [u + d + w, v, w, d],
    direita: [u, v + d, d, h],
    frente: [u + d, v + d, w, h],
    esquerda: [u + d + w, v + d, d, h],
    tras: [u + 2 * d + w, v + d, w, h],
  }
}
