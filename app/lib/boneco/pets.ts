// Ligeirinho Launcher — GPL-3.0-only
// Animação dos pets na prévia: as mesmas contas do mod (client/mod/core, pacote core.pets: Especie, AnimacaoPet e
// PosePet). Mudou lá, mude aqui. Puro: devolve ângulos em graus e deslocamentos em px; quem aplica é o boneco.ts.
import type { Modelo } from './modelo'

const RAD = Math.PI / 180

/** Medidas das pernas em px: têm de ser as do modelo, porque é com elas que as patas encostam no chão. */
interface Pernas {
  osso: number
  quadrilY: number
  quadrilZ: number
  meiaLargura: number
  barriga: number
  salto: number
  arfagem: number
  galope: number
  /** Descansa sentado (gato) ou deitado (rena). */
  senta: boolean
}

interface Especie {
  /** Radianos da passada por bloco andado. */
  passo: number
  pernas?: Pernas
}

export const ESPECIES = {
  rena: { passo: 4, pernas: { osso: 3, quadrilY: 6, quadrilZ: 3.6, meiaLargura: 2.7, barriga: 5, salto: 2.6, arfagem: 7, galope: 1, senta: false } },
  gato: { passo: 4.8, pernas: { osso: 2, quadrilY: 4, quadrilZ: 3.5, meiaLargura: 2.8, barriga: 3, salto: 1.1, arfagem: 4, galope: 0.7, senta: true } },
  boneco: { passo: 3.2 },
  slime: { passo: 3.4 },
  dragao: { passo: 3 },
  fantasma: { passo: 3 },
} satisfies Record<string, Especie>

export type NomeEspecie = keyof typeof ESPECIES

/** Pela parte da raiz. Quadrúpede de modelo antigo (sem pernas separadas) só balança, como o boneco. */
export function especieDoModelo(m: Modelo): NomeEspecie {
  for (const p of m.partes) {
    if (p.nome === 'slime' || p.nome === 'dragao' || p.nome === 'fantasma') return p.nome
    if ((p.nome === 'rena' || p.nome === 'gato') && p.filhos?.some((f) => f.nome === 'perna-1')) return p.nome
  }
  return 'boneco'
}

/** Velocidade (blocos/s) da prévia: parado, andando, correndo e parado até descansar, em ciclos de 22 s. */
export function velocidadeDeMostra(t: number) {
  const s = t % 22
  return s < 3 ? 0 : s < 6.5 ? 1.8 : s < 11 ? 5.2 : 0
}

/** Segundos parado até sentar ou deitar. */
export const ESPERA_DESCANSO = 6
/** Abaixo disto (blocos/s) o pet conta como parado. */
const PARADO = 0.12
/** No trote as pernas andam em diagonal; no galope, as duas da frente e depois as duas de trás. */
const TROTE = [0, Math.PI, Math.PI, 0]
const GALOPE = [0, 0.5, Math.PI, 0.5 - Math.PI]

const limitar = (x: number, max: number) => Math.max(-max, Math.min(max, x))
const suave = (x: number) => {
  const k = Math.max(0, Math.min(1, x))
  return k * k * (3 - 2 * k)
}

/** O que somar à parte: sobe/desce, giro em graus e escala. */
export interface MovimentoParte {
  y: number
  x: number
  giro: number
  z: number
  largura: number
  altura: number
}

/** Pose de um pet num instante. Pernas: 0 e 1 na frente, 2 e 3 atrás. Um objeto só, reaproveitado a cada quadro. */
export class PosePet {
  corpo: MovimentoParte = { y: 0, x: 0, giro: 0, z: 0, largura: 1, altura: 1 }
  cabecaX = 0
  cabecaY = 0
  cabecaZ = 0
  coxa = [0, 0, 0, 0]
  /** Joelho: 0 = perna reta; só dobra para trás (positivo). */
  canela = [0, 0, 0, 0]
  raboX = 0
  raboY = 0
  /** Rabo em gomos ("rabo-2" a "rabo-4"): cada um repete o movimento do anterior, atrasado. */
  gomoRaboX = [0, 0, 0]
  gomoRaboY = [0, 0, 0]
  orelhaEsquerda = 0
  orelhaDireita = 0
  olhos = 1
  asa = 0
  /** Patas do dragão no voo ("pata-0" a "pata-3"). */
  pata = [0, 0, 0, 0]
  /** Dobra da ponta da asa do dragão. */
  pontaAsa = 0
  bracoEsquerdo = 0
  bracoDireito = 0
  /** Ponta do gorro: três gomos e o pompom. */
  gomo = [0, 0, 0, 0]
  private saida: MovimentoParte = { y: 0, x: 0, giro: 0, z: 0, largura: 1, altura: 1 }

  zerar() {
    Object.assign(this.corpo, { y: 0, x: 0, giro: 0, z: 0, largura: 1, altura: 1 })
    this.cabecaX = this.cabecaY = this.cabecaZ = this.raboX = this.raboY = 0
    this.orelhaEsquerda = this.orelhaDireita = this.asa = this.pontaAsa = this.bracoEsquerdo = this.bracoDireito = 0
    this.olhos = 1
    this.coxa.fill(0)
    this.canela.fill(0)
    this.gomo.fill(0)
    this.gomoRaboX.fill(0)
    this.pata.fill(0)
    this.gomoRaboY.fill(0)
  }

  /** Movimento de uma parte pelo nome; `null` quando ela não se mexe. O objeto devolvido vale até a próxima chamada. */
  parte(nome: string): MovimentoParte | null {
    const s = this.saida
    s.y = s.x = s.giro = s.z = 0
    s.largura = s.altura = 1
    const perna = /^(perna|canela)-([1-4])$/.exec(nome)
    if (perna) {
      s.x = (perna[1] === 'perna' ? this.coxa : this.canela)[Number(perna[2]) - 1]!
      return s
    }
    switch (nome) {
      case 'rena': case 'gato': case 'boneco': case 'slime': case 'dragao': case 'fantasma':
        return this.corpo
      case 'cabeca-pet':
        s.x = this.cabecaX
        s.giro = this.cabecaY
        s.z = this.cabecaZ
        return s
      case 'rabo':
        s.x = this.raboX
        s.giro = this.raboY
        return s
      case 'rabo-2': case 'rabo-3': case 'rabo-4': {
        const i = Number(nome[5]) - 2
        s.x = this.gomoRaboX[i]!
        s.giro = this.gomoRaboY[i]!
        return s
      }
      case 'orelha-esquerda': s.z = this.orelhaEsquerda; return s
      case 'orelha-direita': s.z = this.orelhaDireita; return s
      case 'olhos-pet': s.altura = this.olhos; return s
      case 'asa-pet-esquerda': s.z = this.asa; return s
      case 'asa-pet-direita': s.z = -this.asa; return s
      case 'pata-0': case 'pata-1': case 'pata-2': case 'pata-3': s.x = this.pata[Number(nome[5])]!; return s
      case 'ponta-pet-esquerda': s.z = this.pontaAsa; return s
      case 'ponta-pet-direita': s.z = -this.pontaAsa; return s
      case 'braco-esquerda': case 'braco-pet-esquerda': s.z = this.bracoEsquerdo; return s
      case 'braco-direita': case 'braco-pet-direita': s.z = this.bracoDireito; return s
      case 'gomo-1': s.z = this.gomo[0]!; return s
      case 'gomo-2': s.z = this.gomo[1]!; return s
      case 'gomo-3': s.z = this.gomo[2]!; return s
      case 'pompom': s.z = this.gomo[3]!; return s
      default: return null
    }
  }
}

export class AnimacaoPet {
  readonly pose = new PosePet()
  private dados: Especie
  private tempo = 0
  fase = 0
  private andar = 0
  private correr = 0
  /** 0 de pé, 1 sentado ou deitado. */
  descanso = 0
  private olharX = 0
  private olharY = 0
  private voo = 0
  private olhos = 1
  private paradoHa = 0
  private olharEm = 2
  private alvoX = 0
  private alvoY = 0
  private piscarEm = 3
  private tiqueEm = 4
  private tiqueHa = 100
  private tique = 0

  constructor(readonly especie: NomeEspecie, private sorte = 7) {
    this.dados = ESPECIES[especie]
  }

  private sortear() {
    this.sorte = (Math.imul(this.sorte, 1103515245) + 12345) | 0
    return ((this.sorte >>> 16) & 0x7fff) / 32768
  }

  /** Avança `dt` segundos andando a `velocidade` blocos por segundo. */
  avancar(dt: number, velocidade: number) {
    const parado = velocidade < PARADO
    // Aproxima do alvo com o mesmo resultado em qualquer taxa de quadros.
    const perto = (de: number, alvo: number, ritmo: number) => de + (alvo - de) * (1 - Math.exp(-ritmo * dt))
    this.paradoHa = parado ? this.paradoHa + dt : 0
    this.tempo += dt
    this.fase = (this.fase + velocidade * this.dados.passo * dt) % (4 * Math.PI)
    this.andar = perto(this.andar, Math.min(1, velocidade / 1.6), 9)
    this.correr = perto(this.correr, (this.dados.pernas?.galope ?? 0) * suave((velocidade - 2.2) / 2), 6)
    this.descanso = perto(this.descanso, this.paradoHa > ESPERA_DESCANSO ? 1 : 0, parado ? 2.2 : 10)
    this.voo = (this.voo + dt * (5 + 5 * this.andar - 1.5 * this.descanso)) % (2 * Math.PI)

    // De vez em quando olha para um lado; metade das vezes volta para a frente.
    if ((this.olharEm -= dt) <= 0) {
      this.olharEm = 1.5 + 3.5 * this.sortear()
      const frente = this.sortear() < 0.45
      this.alvoY = frente ? 0 : (this.sortear() - 0.5) * 90
      this.alvoX = frente ? 0 : (this.sortear() - 0.5) * 22
    }
    this.olharX = perto(this.olharX, parado ? this.alvoX : 0, 4.5)
    this.olharY = perto(this.olharY, parado ? this.alvoY : 0, 4.5)

    if ((this.piscarEm -= dt) <= -0.14) this.piscarEm = 2 + 3.5 * this.sortear()
    this.olhos = perto(this.olhos, this.piscarEm <= 0 ? 0.12 : 1, 35)

    this.tiqueHa += dt
    if ((this.tiqueEm -= dt) <= 0) {
      this.tiqueEm = 2.5 + 4 * this.sortear()
      this.tique = Math.floor(this.sortear() * 3)
      this.tiqueHa = 0
    }
  }

  /** Pose do instante atual (o mesmo objeto a cada chamada). */
  posar(): PosePet {
    const p = this.pose, t = this.tempo, a = this.andar, d = suave(this.descanso), respiro = Math.sin(t * 1.8)
    p.zerar()
    p.olhos = this.olhos
    p.cabecaX = this.olharX
    p.cabecaY = this.olharY * (1 - 0.4 * d)
    for (let i = 0; i < 4; i++) p.gomo[i] = (7 + 4 * a) * Math.sin(t * 2.2 - (i + 1) * 0.4)
    const pernas = this.dados.pernas
    if (pernas) this.quadrupede(p, pernas, t, a, d, respiro)
    else if (this.especie === 'slime') this.slime(p, a, d, respiro)
    else if (this.especie === 'dragao') this.dragao(p, t, a, d)
    else if (this.especie === 'fantasma') this.fantasma(p, t, a, d)
    else this.boneco(p, t, a, d, respiro)
    return p
  }

  private quadrupede(p: PosePet, e: Pernas, t: number, a: number, d: number, respiro: number) {
    const g = this.correr, fase = this.fase
    // Um tremido curto na orelha esquerda, na direita ou no rabo, que morre sozinho.
    const tremor = this.tiqueHa > 3 ? 0 : Math.sin(this.tiqueHa * 26) * Math.exp(-this.tiqueHa * 4)
    const tique = (qual: number) => (this.tique === qual ? tremor : 0)
    // Parado, os joelhos cedem de leve com a respiração, com as patas no lugar.
    const folga = (13 + 5 * respiro) * (1 - a) + 8 * a
    const amplitude = (24 + 12 * g) * a, dobra = (42 + 30 * g) * a
    for (let i = 0; i < 4; i++) {
      const f = fase + TROTE[i]! + (GALOPE[i]! - TROTE[i]!) * g
      const erguida = Math.max(0, Math.cos(f))
      const coxa = -folga - amplitude * Math.sin(f) - 12 * a * erguida
      const canela = 2 * folga + dobra * erguida
      // Gato sentado mantém as patas da frente esticadas.
      const estica = e.senta && i < 2
      p.coxa[i] = coxa + ((estica ? 22 : e.senta ? -66 : -88) - coxa) * d
      p.canela[i] = canela + ((estica ? 0 : 176) - canela) * d
    }
    const salto = fase + 1.2
    p.corpo.x = (e.senta ? -22 * d : 0) - e.arfagem * g * a * Math.cos(salto)
    p.corpo.y = apoio(p, e) + e.salto * a * (1 - d) * ((1 - g) * 0.3 * Math.abs(Math.sin(fase)) + g * Math.max(0, Math.sin(salto)))
    p.corpo.altura = 1 + 0.018 * respiro * (1 - a) * (1 - 0.5 * d)
    p.cabecaX += -0.8 * p.corpo.x + 3 * a * Math.sin(2 * fase) + (e.senta ? 0 : 6 * d)
    p.orelhaEsquerda = 20 * tique(0) - 8 * a * g
    p.orelhaDireita = -20 * tique(1) + 8 * a * g
    if (e.senta) {
      p.raboX = 6 * Math.sin(t * 2) - 18 * d - 12 * a
      p.raboY = 22 * Math.sin(t * 1.7) * (1 - 0.5 * a) + 30 * d
      // Sentado, o rabo se enrola para o lado e só a ponta mexe.
      for (let i = 0; i < 3; i++) {
        p.gomoRaboX[i] = 7 * Math.sin(t * 2 - (i + 1) * 0.8) * (1 - 0.6 * d) - 14 * d
        p.gomoRaboY[i] = 13 * Math.sin(t * 1.7 - (i + 1) * 0.9) * (1 - 0.4 * d) + 16 * d
      }
    } else {
      p.raboX = 14 * a * Math.sin(fase)
      p.raboY = 45 * tique(2) + 8 * a * Math.sin(fase)
    }
  }

  /** Desliza com leve balanço; parado, acena e, descansando, assenta na neve. */
  private boneco(p: PosePet, t: number, a: number, d: number, respiro: number) {
    const c = p.corpo, balanco = Math.sin(this.fase * 0.5)
    c.x = 5 * a
    c.z = 3 * a * balanco + 1.2 * (1 - a) * Math.sin(t * 1.1)
    c.altura = 1 + 0.012 * respiro - 0.05 * d
    c.largura = 1 - 0.006 * respiro + 0.03 * d
    p.cabecaX -= 3 * a
    p.cabecaZ = -0.8 * c.z
    const aceno = Math.max(0, Math.sin(t * 0.7))
    p.bracoEsquerdo = (1 - a) * (1 - d) * aceno * (24 + 14 * Math.sin(t * 7)) - 14 * d + 8 * a * balanco
    p.bracoDireito = 5 * Math.sin(t * 1.6) * (1 - d) + 14 * d + 8 * a * balanco
    c.y = 5 * (Math.abs(Math.sin(c.x * RAD)) + Math.abs(Math.sin(c.z * RAD)))
  }

  /** Pula conforme anda e amassa ao cair; parado, só respira; descansando, se espalha. */
  private slime(p: PosePet, a: number, d: number, respiro: number) {
    const c = p.corpo, s = Math.sin(this.fase), alto = Math.max(0, s) * a, amassa = Math.max(0, -s) * a
    c.y = 7 * alto
    c.giro = 0.5 * p.cabecaY
    c.altura = 1 + 0.1 * alto - 0.24 * amassa + 0.035 * respiro * (1 - a) - 0.2 * d
    c.largura = 1 - 0.05 * alto + 0.16 * amassa - 0.02 * respiro * (1 - a) + 0.1 * d
  }

  private dragao(p: PosePet, t: number, a: number, d: number) {
    p.corpo.y = 1.9 * Math.sin(t * 2) - 3 * d
    p.corpo.x = 10 * a
    p.asa = (30 + 8 * a - 10 * d) * Math.sin(this.voo)
    // A ponta dobra atrasada, como numa asa de verdade.
    p.pontaAsa = (26 + 4 * a - 8 * d) * Math.sin(this.voo - 0.9)
    // As patas remam no ar, em diagonal, e vão para trás quando ele acelera.
    for (let i = 0; i < 4; i++) p.pata[i] = 10 + 26 * a - 6 * d + (14 - 8 * d) * Math.sin(t * 3 + (i === 0 || i === 3 ? 0 : Math.PI))
    p.cabecaX += -8 * a + 12 * d
    p.raboX = 8 * Math.sin(t * 1.5) + 6 * a
    p.raboY = (22 - 10 * d) * Math.sin(t * 2)
    for (let i = 0; i < 3; i++) {
      p.gomoRaboX[i] = 5 * Math.sin(t * 1.5 - (i + 1) * 0.8)
      p.gomoRaboY[i] = (10 - 4 * d) * Math.sin(t * 2 - (i + 1) * 0.9)
    }
  }

  private fantasma(p: PosePet, t: number, a: number, d: number) {
    p.corpo.y = 1.6 * Math.sin(t * 1.8) - 2 * d
    p.corpo.x = 14 * a
    p.corpo.giro = 0.5 * p.cabecaY
    p.corpo.z = 3.4 * Math.sin(t * 1.8)
    p.olhos *= 1 - 0.65 * d
    p.bracoEsquerdo = 22 * Math.sin(t * 4) * (1 - 0.7 * d) + 20 * a
    p.bracoDireito = -22 * Math.sin(t * 4 + 1) * (1 - 0.7 * d) - 20 * a
  }
}

/** Quanto o corpo sobe ou desce para a parte mais baixa encostar no chão, sem atravessar. */
function apoio(p: PosePet, e: Pernas) {
  const s = Math.sin(p.corpo.x * RAD), c = Math.cos(p.corpo.x * RAD)
  let menor = e.barriga * c - 5 * Math.abs(s)
  for (let i = 0; i < 4; i++) {
    const coxa = (p.corpo.x + p.coxa[i]!) * RAD, canela = coxa + p.canela[i]! * RAD
    const z = i < 2 ? e.quadrilZ : -e.quadrilZ
    menor = Math.min(menor, e.quadrilY * c - z * s - e.osso * (Math.cos(coxa) + Math.cos(canela)) - Math.abs(Math.sin(canela)))
  }
  return e.meiaLargura * Math.abs(Math.sin(limitar(p.corpo.z, 90) * RAD)) - menor
}
