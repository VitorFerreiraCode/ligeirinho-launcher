// Ligeirinho Launcher — GPL-3.0-only
// Contas das animações dos cosméticos vestidos (capa, asas, flutuar, nuvem, gorro e quadros da textura); as dos pets
// ficam em ./pets. Puro: devolve ângulos em graus e deslocamentos; quem aplica no three.js é o boneco.ts.
import type { Animacao, Vec3 } from './modelo'

export const RAD = Math.PI / 180

/**
 * Frequência das asas em rad/s, constante (só do tempo). No mod, DesenhoCosmetico.parte deve usar
 * o mesmo valor: andar só aumenta a amplitude, nunca a frequência.
 */
export const RITMO_ASAS = 4

/** Ângulo (graus) somado às asas: 20° de amplitude no ritmo fixo. */
export const batidaAsas = (t: number) => 20 * Math.sin(t * RITMO_ASAS)

/** Dobra das pontas: mesmo atraso (0,9 rad) e amplitude parada (16°) do DesenhoCosmetico do mod. */
export const dobraAsas = (t: number) => 16 * Math.sin(t * RITMO_ASAS - 0.9)

/** Antebraços das asas (filhas), que dobram atrasados em relação ao bater. */
export const ehPonta = (nome: string) => nome === 'ponta-esquerda' || nome === 'ponta-direita'

/** Partes de qualquer nível que a animação do gorro mexe, pelo nome. */
export const ehNomeada = (nome: string) => /^(gomo-\d+|pompom)$/.test(nome)

export interface Pose {
  rotacao: Vec3
  /** Somado ao y base da âncora. */
  deslocamentoY?: number
}

function poseCapa([rx, ry, rz]: Vec3, t: number): Pose {
  // Oscila de leve afastando a barra do corpo. Com a capa virada (y ≈ 180°, a arte para trás), o
  // x local aponta ao contrário, então o sinal acompanha o y base.
  const sinal = Math.cos(ry * RAD) < 0 ? -1 : 1
  return { rotacao: [rx + sinal * (7 + 4 * Math.sin(t * 1.7)), ry, rz] }
}

function poseAsa(nome: string, [rx, ry, rz]: Vec3, t: number): Pose | null {
  const bater = batidaAsas(t)
  if (nome === 'asa-esquerda') return { rotacao: [rx, ry + bater, rz] }
  if (nome === 'asa-direita') return { rotacao: [rx, ry - bater, rz] }
  return null
}

function poseFlutuar([rx, ry, rz]: Vec3, t: number): Pose {
  return { rotacao: [rx, ry + ((t * 0.6) / RAD) % 360, rz], deslocamentoY: Math.sin((t * Math.PI * 2) / 2) }
}

function poseNuvem([rx, ry, rz]: Vec3, t: number): Pose {
  return { rotacao: [rx, ry + 8.6 * Math.sin(t * 0.5), rz], deslocamentoY: 0.8 * Math.sin(t * 1.4) }
}

/** Pose de uma parte do topo no instante `t`; `null` quando a animação não mexe nela. */
export function poseParte(animacao: Animacao, nome: string, rotacao: Vec3, t: number): Pose | null {
  switch (animacao) {
    case 'capa':
      return poseCapa(rotacao, t)
    case 'asas':
      return poseAsa(nome, rotacao, t)
    case 'flutuar':
      return poseFlutuar(rotacao, t)
    case 'nuvem':
      return poseNuvem(rotacao, t)
    default:
      return null
  }
}

/**
 * Rotação de uma parte do gorro no instante `t`, com os mesmos ângulos do mod: a ponta balança com
 * cada gomo atrasado. `null` nas outras animações.
 */
export function poseNomeada(animacao: Animacao, nome: string, [rx, ry, rz]: Vec3, t: number): Vec3 | null {
  if (animacao !== 'gorro') return null
  const atraso = nome === 'pompom' ? 1.2 : Number(nome.slice(5)) * 0.4
  return [rx, ry, rz + 7 * Math.sin(t * 2.2 - atraso)]
}

/** Rotação de uma ponta de asa no instante `t`. */
export function posePonta(nome: string, [rx, ry, rz]: Vec3, t: number): Vec3 {
  const dobra = dobraAsas(t)
  return [rx, nome === 'ponta-esquerda' ? ry + dobra : ry - dobra, rz]
}

/** Quadro da textura animada no instante `t` (segundos). */
export const quadroAtual = (t: number, msPorQuadro: number, quadros: number) => Math.floor((t * 1000) / msPorQuadro) % quadros
