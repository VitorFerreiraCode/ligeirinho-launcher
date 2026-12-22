// Ligeirinho Launcher — GPL-3.0-only
// Formato dos cosméticos (client/docs/cosmeticos.md) e a validação do JSON que vem da rede.
// Puro: sem three.js nem DOM.

export type Vec3 = [number, number, number]

export interface Caixa {
  de: Vec3
  tamanho: Vec3
  uv: [number, number]
  inflar?: number
  espelhar?: boolean
}

/** `pet`: o pet anda ao lado do jogador, em coordenadas próprias (origem no chão embaixo dele). */
export type Osso = 'cabeca' | 'corpo' | 'pet'

export interface Parte {
  nome: string
  osso: Osso
  pivo: Vec3
  rotacao: Vec3
  caixas: Caixa[]
  filhos?: Parte[]
}

/** Forma que esta versão não conhece vira `faisca`. */
const FORMAS = ['faisca', 'orbita', 'chama', 'neve', 'orbe', 'critico', 'encanto'] as const

export interface Particulas {
  cor: string
  cor2: string
  quantidade: number
  forma: (typeof FORMAS)[number]
  altura: [number, number]
  raio: number
  velocidade: number
}

const ANIMACOES = ['nenhuma', 'capa', 'asas', 'flutuar', 'nuvem', 'gorro', 'pet-boneco', 'pet-slime'] as const
export type Animacao = (typeof ANIMACOES)[number]

export interface Modelo {
  textura: [number, number]
  animacao: Animacao
  partes: Parte[]
  particulas: Particulas | null
  quadros?: number
  msPorQuadro?: number
  /** Escala do modelo inteiro em volta da origem (pets). */
  escala?: number
}

type Objeto = Record<string, unknown>

const LIMITE_CAIXAS = 256
const LIMITE_MEDIDA = 128
const LIMITE_PROFUNDIDADE = 8

function numeros(v: unknown, n: number, onde: string): number[] {
  if (!Array.isArray(v) || v.length !== n || !v.every((x) => typeof x === 'number' && Number.isFinite(x) && Math.abs(x) <= LIMITE_MEDIDA * 4)) {
    throw new Error(`${onde}: esperava ${n} números`)
  }
  return v as number[]
}

const limitar = (x: number, min: number, max: number) => Math.max(min, Math.min(max, x))

function lerCaixa(c: unknown): Caixa {
  const k = (c ?? {}) as Objeto
  const tamanho = numeros(k.tamanho, 3, 'tamanho') as Vec3
  if (tamanho.some((t) => t < 0 || t > LIMITE_MEDIDA)) throw new Error('tamanho fora do limite')
  return {
    de: numeros(k.de, 3, 'de') as Vec3,
    tamanho,
    uv: numeros(k.uv, 2, 'uv') as [number, number],
    inflar: typeof k.inflar === 'number' && Number.isFinite(k.inflar) ? limitar(k.inflar, -4, 4) : 0,
    espelhar: k.espelhar === true,
  }
}

const ossoDe = (v: unknown): Osso | null => (v === 'cabeca' || v === 'corpo' || v === 'pet' ? v : null)

/** Lê uma parte e as filhas; `contagem` soma as caixas de todo o modelo. */
function lerParte(p: unknown, osso: Osso | null, profundidade: number, contagem: { caixas: number }): Parte {
  if (profundidade > LIMITE_PROFUNDIDADE) throw new Error('filhos demais')
  const o = (p ?? {}) as Objeto
  const ossoParte = osso ?? ossoDe(o.osso)
  if (!ossoParte) throw new Error('parte sem osso')
  const lista = Array.isArray(o.caixas) ? o.caixas : []
  contagem.caixas += lista.length
  if (contagem.caixas > LIMITE_CAIXAS) throw new Error('caixas demais')
  return {
    nome: typeof o.nome === 'string' ? o.nome : '',
    osso: ossoParte,
    pivo: numeros(o.pivo, 3, 'pivo') as Vec3,
    rotacao: (o.rotacao === undefined ? [0, 0, 0] : numeros(o.rotacao, 3, 'rotacao')) as Vec3,
    caixas: lista.map(lerCaixa),
    // Filhos herdam o osso da pai.
    filhos: Array.isArray(o.filhos) ? o.filhos.map((f) => lerParte(f, ossoParte, profundidade + 1, contagem)) : undefined,
  }
}

function lerParticulas(v: unknown): Particulas | null {
  if (!v || typeof v !== 'object') return null
  const p = v as Objeto
  const cor = typeof p.cor === 'string' ? p.cor : '#a78bfa'
  const altura = Array.isArray(p.altura) ? numeros(p.altura, 2, 'altura') : [4, 30]
  return {
    cor,
    cor2: typeof p.cor2 === 'string' ? p.cor2 : cor,
    quantidade: limitar(Number(p.quantidade) || 0, 0, 60),
    forma: FORMAS.find((f) => f === p.forma) ?? 'faisca',
    altura: [altura[0]!, altura[1]!],
    raio: limitar(Number(p.raio) || 10, 0, 48),
    velocidade: limitar(Number(p.velocidade) || 1, 0, 10),
  }
}

function lerQuadros(m: Objeto): Pick<Modelo, 'quadros' | 'msPorQuadro'> {
  return {
    quadros: typeof m.quadros === 'number' && m.quadros >= 1 ? Math.min(64, Math.floor(m.quadros)) : undefined,
    msPorQuadro: typeof m.msPorQuadro === 'number' && m.msPorQuadro >= 16 ? m.msPorQuadro : 100,
  }
}

/** Confere o JSON de um modelo antes de montar (ele vem da rede). */
export function validarModelo(json: unknown): Modelo {
  if (!json || typeof json !== 'object') throw new Error('modelo vazio')
  const m = json as Objeto
  const textura = numeros(m.textura, 2, 'textura') as [number, number]
  if (textura[0] < 1 || textura[1] < 1) throw new Error('textura: tamanho inválido')
  const animacao = ANIMACOES.find((a) => a === m.animacao) ?? 'nenhuma'
  const contagem = { caixas: 0 }
  const partes = Array.isArray(m.partes) ? m.partes.map((p) => lerParte(p, null, 0, contagem)) : []
  const { quadros, msPorQuadro } = lerQuadros(m)
  const escala = typeof m.escala === 'number' && m.escala > 0 ? Math.min(4, m.escala) : undefined
  return { textura, animacao, partes, particulas: lerParticulas(m.particulas), quadros, msPorQuadro, escala }
}
