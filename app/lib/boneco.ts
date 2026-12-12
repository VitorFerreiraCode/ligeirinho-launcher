// Ligeirinho Launcher — GPL-3.0-only
// Boneco do jogador em three.js, com a skin 64x64 e os cosméticos no formato de
// client/docs/cosmeticos.md (caixas com UV em caixa, ossos cabeca/corpo/pet, pivô, rotação, filhos,
// animações capa/asas/flutuar/nuvem/gorro/pet-boneco/pet-slime e partículas das auras e pets).
//
// Unidades em pixels do Minecraft. Coordenadas do jogador: origem no chão entre os pés, +y para
// cima, +z para a frente e +x para a esquerda do jogador (as mesmas do three.js com o boneco
// olhando para +z).
import * as THREE from 'three'
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

/** Arquivo do servidor de cosméticos pelo núcleo (sem CORS): data URL de PNG ou texto JSON. */
const arquivoPeloNucleo = (url: string) => invoke<string>('cosmeticos_arquivo', { url })

// --- Formato dos cosméticos -------------------------------------------------------------------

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

export interface Particulas {
  cor: string
  cor2: string
  quantidade: number
  forma: 'faisca' | 'orbita' | 'chama' | 'neve'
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

const LIMITE_CAIXAS = 256
const LIMITE_MEDIDA = 128
const LIMITE_PROFUNDIDADE = 8

function numeros(v: unknown, n: number, onde: string): number[] {
  if (!Array.isArray(v) || v.length !== n || !v.every((x) => typeof x === 'number' && Number.isFinite(x) && Math.abs(x) <= LIMITE_MEDIDA * 4)) {
    throw new Error(`${onde}: esperava ${n} números`)
  }
  return v as number[]
}

/** Confere o JSON de um modelo antes de montar (ele vem da rede). */
export function validarModelo(json: unknown): Modelo {
  if (!json || typeof json !== 'object') throw new Error('modelo vazio')
  const m = json as Record<string, unknown>
  const textura = numeros(m.textura, 2, 'textura') as [number, number]
  if (textura[0] < 1 || textura[1] < 1) throw new Error('textura: tamanho inválido')
  const animacao = ANIMACOES.find((a) => a === m.animacao) ?? 'nenhuma'
  let caixas = 0
  const parte = (p: unknown, osso: Osso | null, profundidade: number): Parte => {
    if (profundidade > LIMITE_PROFUNDIDADE) throw new Error('filhos demais')
    const o = (p ?? {}) as Record<string, unknown>
    const ossoParte = osso ?? (o.osso === 'cabeca' || o.osso === 'corpo' || o.osso === 'pet' ? o.osso : null)
    if (!ossoParte) throw new Error('parte sem osso')
    const lista = Array.isArray(o.caixas) ? o.caixas : []
    caixas += lista.length
    if (caixas > LIMITE_CAIXAS) throw new Error('caixas demais')
    return {
      nome: typeof o.nome === 'string' ? o.nome : '',
      osso: ossoParte,
      pivo: numeros(o.pivo, 3, 'pivo') as Vec3,
      rotacao: (o.rotacao === undefined ? [0, 0, 0] : numeros(o.rotacao, 3, 'rotacao')) as Vec3,
      caixas: lista.map((c) => {
        const k = (c ?? {}) as Record<string, unknown>
        const tamanho = numeros(k.tamanho, 3, 'tamanho') as Vec3
        if (tamanho.some((t) => t < 0 || t > LIMITE_MEDIDA)) throw new Error('tamanho fora do limite')
        return {
          de: numeros(k.de, 3, 'de') as Vec3,
          tamanho,
          uv: numeros(k.uv, 2, 'uv') as [number, number],
          inflar: typeof k.inflar === 'number' && Number.isFinite(k.inflar) ? Math.max(-4, Math.min(4, k.inflar)) : 0,
          espelhar: k.espelhar === true,
        }
      }),
      // Filhos herdam o osso da pai.
      filhos: Array.isArray(o.filhos) ? o.filhos.map((f) => parte(f, ossoParte, profundidade + 1)) : undefined,
    }
  }
  const partes = Array.isArray(m.partes) ? m.partes.map((p) => parte(p, null, 0)) : []
  let particulas: Particulas | null = null
  if (m.particulas && typeof m.particulas === 'object') {
    const p = m.particulas as Record<string, unknown>
    const cor = typeof p.cor === 'string' ? p.cor : '#a78bfa'
    const altura = Array.isArray(p.altura) ? numeros(p.altura, 2, 'altura') : [4, 30]
    particulas = {
      cor,
      cor2: typeof p.cor2 === 'string' ? p.cor2 : cor,
      quantidade: Math.max(0, Math.min(60, Number(p.quantidade) || 0)),
      forma: p.forma === 'orbita' || p.forma === 'chama' || p.forma === 'neve' ? p.forma : 'faisca',
      altura: [altura[0]!, altura[1]!],
      raio: Math.max(0, Math.min(48, Number(p.raio) || 10)),
      velocidade: Math.max(0, Math.min(10, Number(p.velocidade) || 1)),
    }
  }
  const quadros = typeof m.quadros === 'number' && m.quadros >= 1 ? Math.min(64, Math.floor(m.quadros)) : undefined
  const msPorQuadro = typeof m.msPorQuadro === 'number' && m.msPorQuadro >= 16 ? m.msPorQuadro : 100
  const escala = typeof m.escala === 'number' && m.escala > 0 ? Math.min(4, m.escala) : undefined
  return { textura, animacao, partes, particulas, quadros, msPorQuadro, escala }
}

// --- Geometria: caixa com UV em caixa do Minecraft --------------------------------------------

/** Sombra por face, como a luz fixa do Minecraft (sem luzes na cena: fica nítido e barato). */
const SOMBRA = { cima: 1, baixo: 0.55, frente: 0.88, tras: 0.88, direita: 0.72, esquerda: 0.72 }

interface OpcoesCaixa {
  /** Tamanho de UM quadro da textura, em pixels. */
  texW: number
  texH: number
  inflar?: number
  espelhar?: boolean
}

/**
 * Caixa `w×h×d` com o canto mínimo em `de` e a textura desdobrada a partir de `uv`:
 *
 * | Face          | Origem          | Tamanho |
 * | cima          | (u+d, v)        | w×d |
 * | baixo         | (u+d+w, v)      | w×d |
 * | direita (−x)  | (u, v+d)        | d×h |
 * | frente (+z)   | (u+d, v+d)      | w×h |
 * | esquerda (+x) | (u+d+w, v+d)    | d×h |
 * | trás (−z)     | (u+2d+w, v+d)   | w×h |
 *
 * Cada face é desenhada como quem olha para ela de fora (a esquerda da região na textura fica à
 * esquerda de quem olha). `espelhar` inverte a textura na horizontal e troca as faces laterais.
 */
export function geometriaCaixa(de: Vec3, tamanho: Vec3, uv: [number, number], o: OpcoesCaixa): THREE.BufferGeometry {
  const [w, h, d] = tamanho
  const [u, v] = uv
  const g = o.inflar ?? 0
  const x0 = de[0] - g, y0 = de[1] - g, z0 = de[2] - g
  const x1 = de[0] + w + g, y1 = de[1] + h + g, z1 = de[2] + d + g
  type P = [number, number, number]
  // Cantos de cada face: sup-esq, sup-dir, inf-dir, inf-esq, vistos de fora.
  const faces: { cantos: [P, P, P, P]; regiao: [number, number, number, number]; normal: P; sombra: number }[] = [
    { cantos: [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], regiao: [u + d, v + d, w, h], normal: [0, 0, 1], sombra: SOMBRA.frente },
    { cantos: [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], regiao: [u + 2 * d + w, v + d, w, h], normal: [0, 0, -1], sombra: SOMBRA.tras },
    { cantos: [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], regiao: o.espelhar ? [u + d + w, v + d, d, h] : [u, v + d, d, h], normal: [-1, 0, 0], sombra: SOMBRA.direita },
    { cantos: [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], regiao: o.espelhar ? [u, v + d, d, h] : [u + d + w, v + d, d, h], normal: [1, 0, 0], sombra: SOMBRA.esquerda },
    { cantos: [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], regiao: [u + d, v, w, d], normal: [0, 1, 0], sombra: SOMBRA.cima },
    { cantos: [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], regiao: [u + d + w, v, w, d], normal: [0, -1, 0], sombra: SOMBRA.baixo },
  ]
  const pos: number[] = [], uvs: number[] = [], nor: number[] = [], cor: number[] = [], idx: number[] = []
  faces.forEach((f, i) => {
    const [ru, rv, rw, rh] = f.regiao
    let esq = ru / o.texW, dir = (ru + rw) / o.texW
    if (o.espelhar) [esq, dir] = [dir, esq]
    const topo = 1 - rv / o.texH, base = 1 - (rv + rh) / o.texH
    const cantosUv = [[esq, topo], [dir, topo], [dir, base], [esq, base]]
    f.cantos.forEach((c, k) => {
      pos.push(...c)
      uvs.push(...cantosUv[k]!)
      nor.push(...f.normal)
      cor.push(f.sombra, f.sombra, f.sombra)
    })
    const b = i * 4
    // sup-esq, inf-esq, inf-dir / sup-esq, inf-dir, sup-dir: anti-horário visto de fora.
    idx.push(b, b + 3, b + 2, b, b + 2, b + 1)
  })
  const geo = new THREE.BufferGeometry()
  geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3))
  geo.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2))
  geo.setAttribute('normal', new THREE.Float32BufferAttribute(nor, 3))
  geo.setAttribute('color', new THREE.Float32BufferAttribute(cor, 3))
  geo.setIndex(idx)
  return geo
}

// --- Texturas ---------------------------------------------------------------------------------

export function texturaPixelada(fonte: HTMLImageElement | HTMLCanvasElement): THREE.Texture {
  const t = fonte instanceof HTMLCanvasElement ? new THREE.CanvasTexture(fonte) : new THREE.Texture(fonte)
  t.magFilter = THREE.NearestFilter
  t.minFilter = THREE.NearestFilter
  t.generateMipmaps = false
  t.colorSpace = THREE.SRGBColorSpace
  t.needsUpdate = true
  return t
}

const imagens = new Map<string, Promise<HTMLImageElement>>()

/** Carrega uma imagem com CORS (o WebGL não aceita textura de outra origem sem ele). */
export function carregarImagem(url: string): Promise<HTMLImageElement> {
  let p = imagens.get(url)
  if (!p) {
    p = new Promise<string>((resolve, reject) => {
      if (noTauri() && /^https?:/.test(url) && !url.startsWith('https://textures.minecraft.net/')) {
        arquivoPeloNucleo(url).then(resolve, reject)
      } else resolve(url)
    }).then(
      (src) =>
        new Promise<HTMLImageElement>((resolve, reject) => {
          const img = new Image()
          img.crossOrigin = 'anonymous'
          img.decoding = 'async'
          img.onload = () => resolve(img)
          img.onerror = () => reject(new Error(`não carregou ${url.slice(0, 200)}`))
          img.src = src
        }),
    )
    p.catch(() => imagens.delete(url))
    imagens.set(url, p)
  }
  return p
}

const modelos = new Map<string, Promise<Modelo>>()

export function carregarModelo(url: string): Promise<Modelo> {
  let p = modelos.get(url)
  if (!p) {
    p = noTauri()
      ? arquivoPeloNucleo(url).then((t) => validarModelo(JSON.parse(t)))
      : fetch(url).then(async (r) => {
          if (!r.ok) throw new Error(`modelo ${r.status}`)
          return validarModelo(await r.json())
        })
    p.catch(() => modelos.delete(url))
    modelos.set(url, p)
  }
  return p
}

/**
 * Skin padrão do Ligeirinho, desenhada aqui (não é a Steve nem a Alex): silhueta neutra e
 * escura, com olhos e detalhes lilás da identidade.
 */
export function skinPadrao(): HTMLCanvasElement {
  const c = document.createElement('canvas')
  c.width = 64
  c.height = 64
  const g = c.getContext('2d')!
  const ret = (x: number, y: number, w: number, h: number, cor: string) => {
    g.fillStyle = cor
    g.fillRect(x, y, w, h)
  }
  // Pinta as seis faces de uma caixa no desdobramento padrão.
  const caixa = (u: number, v: number, w: number, h: number, d: number, lados: string, frente = lados, cima = lados) => {
    ret(u + d, v, w, d, cima)
    ret(u + d + w, v, w, d, lados)
    ret(u, v + d, d, h, lados)
    ret(u + d, v + d, w, h, frente)
    ret(u + d + w, v + d, d, h, lados)
    ret(u + 2 * d + w, v + d, w, h, lados)
  }
  const pele = '#2a2438', peleClara = '#3a3350', roupa = '#1d1829', roupaEscura = '#15121f', calca = '#100d18'
  caixa(0, 0, 8, 8, 8, pele, pele, peleClara) // cabeça
  caixa(16, 16, 8, 12, 4, roupa) // corpo
  caixa(40, 16, 4, 12, 4, roupa) // braço direito
  caixa(32, 48, 4, 12, 4, roupa) // braço esquerdo
  caixa(0, 16, 4, 12, 4, calca) // perna direita
  caixa(16, 48, 4, 12, 4, calca) // perna esquerda
  // Mãos e pés.
  for (const [u, v] of [[40, 16], [32, 48]] as const) {
    ret(u, v + 4 + 9, 16, 3, pele)
    ret(u + 8, v, 4, 4, pele)
  }
  for (const [u, v] of [[0, 16], [16, 48]] as const) ret(u, v + 4 + 10, 16, 2, roupaEscura)
  // Rosto: olhos lilás com brilho e sombra no queixo.
  ret(9, 12, 2, 1, '#a78bfa')
  ret(13, 12, 2, 1, '#a78bfa')
  ret(9, 12, 1, 1, '#ede9fe')
  ret(14, 12, 1, 1, '#ede9fe')
  ret(8, 15, 8, 1, '#221d2f')
  // Gola e faixa roxa no peito (lembra o raio da marca).
  ret(20, 20, 8, 1, '#3a3350')
  ret(22, 23, 1, 1, '#7c3aed')
  ret(23, 24, 2, 1, '#7c3aed')
  ret(25, 25, 1, 1, '#7c3aed')
  ret(20, 31, 8, 1, '#7c3aed') // cinto
  // Ruído leve, fixo, para não parecer chapado.
  const dados = g.getImageData(0, 0, 64, 64)
  let s = 7
  for (let i = 0; i < dados.data.length; i += 4) {
    s = (s * 1103515245 + 12345) & 0x7fffffff
    if (dados.data[i + 3] === 0) continue
    const delta = ((s >> 16) % 9) - 4
    for (let k = 0; k < 3; k++) dados.data[i + k] = Math.max(0, Math.min(255, dados.data[i + k]! + delta))
  }
  g.putImageData(dados, 0, 0)
  return c
}

/**
 * Ajusta a skin como o Minecraft faz ao carregar: a camada de base fica opaca e, nas skins antigas
 * (64x32), um chapéu todo opaco é ignorado (muitas skins antigas pintavam o chapéu de preto).
 */
export function prepararSkin(img: HTMLImageElement | HTMLCanvasElement): HTMLCanvasElement {
  const antiga = img.height < 64
  const c = document.createElement('canvas')
  c.width = 64
  c.height = antiga ? 32 : 64
  const g = c.getContext('2d', { willReadFrequently: true })!
  g.drawImage(img, 0, 0, 64, c.height)
  const opaco = (x: number, y: number, w: number, h: number) => {
    const d = g.getImageData(x, y, w, h)
    for (let i = 3; i < d.data.length; i += 4) d.data[i] = 255
    g.putImageData(d, x, y)
  }
  opaco(0, 0, 32, 16)
  opaco(0, 16, 64, 16)
  if (!antiga) opaco(16, 48, 32, 16)
  else {
    const chapeu = g.getImageData(32, 0, 32, 16).data
    let todoOpaco = true
    for (let i = 3; i < chapeu.length && todoOpaco; i += 4) if (chapeu[i]! < 128) todoOpaco = false
    if (todoOpaco) g.clearRect(32, 0, 32, 16)
  }
  return c
}

/** Braços finos (modelo Alex): na skin 64x64, a região 50–51 × 16–19 fica vazia. */
export function skinFina(img: HTMLImageElement | HTMLCanvasElement): boolean {
  if (img.height < 64) return false
  try {
    const c = document.createElement('canvas')
    c.width = 64
    c.height = 64
    const g = c.getContext('2d', { willReadFrequently: true })!
    g.drawImage(img, 0, 0, 64, 64)
    const d = g.getImageData(50, 16, 2, 4).data
    for (let i = 3; i < d.length; i += 4) if (d[i] !== 0) return false
    return true
  } catch {
    return false
  }
}

// --- Jogador ----------------------------------------------------------------------------------

export interface Jogador {
  grupo: THREE.Group
  /** Ossos em que os cosméticos se prendem; os dois têm o pivô no pescoço (0, 24, 0). */
  cabeca: THREE.Group
  corpo: THREE.Group
  bracoDireito: THREE.Group
  bracoEsquerdo: THREE.Group
  descartar(): void
}

const PESCOCO = new THREE.Vector3(0, 24, 0)

export function montarJogador(original: HTMLImageElement | HTMLCanvasElement, fina = skinFina(original)): Jogador {
  let skin: HTMLImageElement | HTMLCanvasElement = original
  try {
    skin = prepararSkin(original)
  } catch {
    // Canvas bloqueado (imagem sem CORS): usa a skin como veio.
  }
  const textura = texturaPixelada(skin)
  const antiga = skin.height < 64 // skin 64x32 (antes da 1.8): sem segunda camada além do chapéu
  const texH = antiga ? 32 : 64
  const base = new THREE.MeshBasicMaterial({ map: textura, vertexColors: true, alphaTest: 0.5 })
  const camada = new THREE.MeshBasicMaterial({ map: textura, vertexColors: true, alphaTest: 0.5, side: THREE.DoubleSide })
  const geos: THREE.BufferGeometry[] = []
  const malha = (de: Vec3, tam: Vec3, uv: [number, number], extra: { inflar?: number; espelhar?: boolean; camada?: boolean } = {}) => {
    const geo = geometriaCaixa(de, tam, uv, { texW: 64, texH, inflar: extra.inflar, espelhar: extra.espelhar })
    geos.push(geo)
    return new THREE.Mesh(geo, extra.camada ? camada : base)
  }
  const grupo = new THREE.Group()
  const osso = (pivo: Vec3) => {
    const o = new THREE.Group()
    o.position.set(...pivo)
    grupo.add(o)
    return o
  }
  // Cada parte e sua camada externa (chapéu 0.5, resto 0.25), relativas ao pivô do osso.
  const cabeca = osso([0, 24, 0])
  cabeca.add(malha([-4, 0, -4], [8, 8, 8], [0, 0]), malha([-4, 0, -4], [8, 8, 8], [32, 0], { inflar: 0.5, camada: true }))

  const corpo = osso([0, 24, 0])
  corpo.add(malha([-4, -12, -2], [8, 12, 4], [16, 16]))
  if (!antiga) corpo.add(malha([-4, -12, -2], [8, 12, 4], [16, 32], { inflar: 0.25, camada: true }))

  const b = fina ? 3 : 4
  const bracoDireito = osso([-5, 22, 0])
  bracoDireito.add(malha([-b + 1, -10, -2], [b, 12, 4], [40, 16]))
  if (!antiga) bracoDireito.add(malha([-b + 1, -10, -2], [b, 12, 4], [40, 32], { inflar: 0.25, camada: true }))
  const bracoEsquerdo = osso([5, 22, 0])
  if (antiga) bracoEsquerdo.add(malha([-1, -10, -2], [4, 12, 4], [40, 16], { espelhar: true }))
  else bracoEsquerdo.add(malha([-1, -10, -2], [b, 12, 4], [32, 48]), malha([-1, -10, -2], [b, 12, 4], [48, 48], { inflar: 0.25, camada: true }))

  const pernaDireita = osso([-2, 12, 0])
  pernaDireita.add(malha([-2, -12, -2], [4, 12, 4], [0, 16]))
  if (!antiga) pernaDireita.add(malha([-2, -12, -2], [4, 12, 4], [0, 32], { inflar: 0.25, camada: true }))
  const pernaEsquerda = osso([2, 12, 0])
  if (antiga) pernaEsquerda.add(malha([-2, -12, -2], [4, 12, 4], [0, 16], { espelhar: true }))
  else pernaEsquerda.add(malha([-2, -12, -2], [4, 12, 4], [16, 48]), malha([-2, -12, -2], [4, 12, 4], [0, 48], { inflar: 0.25, camada: true }))

  return {
    grupo,
    cabeca,
    corpo,
    bracoDireito,
    bracoEsquerdo,
    descartar() {
      geos.forEach((g) => g.dispose())
      base.dispose()
      camada.dispose()
      textura.dispose()
    },
  }
}

// --- Cosméticos -------------------------------------------------------------------------------

const RAD = Math.PI / 180

interface ParteMontada {
  nome: string
  /** No pivô, com a rotação base; as animações somam ao ângulo base. */
  ancora: THREE.Group
  yBase: number
  rotacao: Vec3
}

export interface Cosmetico {
  /** Grupos para pendurar nos ossos do jogador; `pet` vai na raiz, ao lado dele (já com as partículas do pet). */
  porOsso: { cabeca: THREE.Group; corpo: THREE.Group; pet: THREE.Group }
  /** Grupo das partículas, preso à raiz do jogador (nulo nos pets: as deles vão no grupo `pet`). */
  particulas: THREE.Group | null
  /** `t` em segundos desde o começo; `dt` desde o quadro anterior. */
  animar(t: number, dt: number): void
  descartar(): void
}

/**
 * Monta um cosmético. `rotacao` em graus, matriz Rz·Ry·Rx (Euler `ZYX` do three.js, igual ao
 * `ModelRenderer` e ao mod): a rotação em x é aplicada primeiro ao vértice. As animações somam ao
 * ângulo base antes de montar a matriz.
 */
export function montarCosmetico(modelo: Modelo, imagem: HTMLImageElement | HTMLCanvasElement | null): Cosmetico {
  const quadros = modelo.quadros ?? 1
  const [texW, texH] = modelo.textura
  const textura = imagem ? texturaPixelada(imagem) : null
  if (textura && quadros > 1) textura.repeat.set(1, 1 / quadros)
  const ehPet = modelo.partes.some((p) => p.osso === 'pet')
  const material = new THREE.MeshBasicMaterial({
    map: textura,
    color: textura ? 0xffffff : 0xa78bfa,
    vertexColors: true,
    alphaTest: 0.1,
    side: THREE.DoubleSide,
    // Pets podem ter casca translúcida (slime): as caixas saem na ordem do modelo, o núcleo antes da casca.
    transparent: ehPet,
  })
  let ordem = 0
  const geos: THREE.BufferGeometry[] = []
  const porOsso = { cabeca: new THREE.Group(), corpo: new THREE.Group(), pet: new THREE.Group() }
  porOsso.pet.scale.setScalar(modelo.escala ?? 1)
  const topo: ParteMontada[] = []
  // Partes de qualquer nível que as animações de gorro e boneco mexem, pelo nome.
  const nomeadas: ParteMontada[] = []
  const ANIMADAS = /^(gomo-\d+|pompom|braco-esquerda|braco-direita|cabeca-pet)$/
  // Antebraços das asas (filhas): dobram atrasados em relação ao bater, como no mod.
  const pontas: ParteMontada[] = []

  const montar = (p: Parte, pai: THREE.Object3D, pivoPai: THREE.Vector3) => {
    const ancora = new THREE.Group()
    ancora.position.set(p.pivo[0] - pivoPai.x, p.pivo[1] - pivoPai.y, p.pivo[2] - pivoPai.z)
    girar(ancora, p.rotacao)
    for (const c of p.caixas) {
      const geo = geometriaCaixa(c.de, c.tamanho, c.uv, { texW, texH, inflar: c.inflar, espelhar: c.espelhar })
      geos.push(geo)
      const malha = new THREE.Mesh(geo, material)
      if (ehPet) malha.renderOrder = ordem++
      ancora.add(malha)
    }
    // O pivô dos filhos é relativo ao da pai.
    for (const f of p.filhos ?? []) {
      const filha = montar(f, ancora, new THREE.Vector3(0, 0, 0))
      if (f.nome === 'ponta-esquerda' || f.nome === 'ponta-direita') pontas.push({ nome: f.nome, ancora: filha, yBase: filha.position.y, rotacao: f.rotacao })
      if (ANIMADAS.test(f.nome)) nomeadas.push({ nome: f.nome, ancora: filha, yBase: filha.position.y, rotacao: f.rotacao })
    }
    pai.add(ancora)
    return ancora
  }
  for (const p of modelo.partes) {
    // Os ossos do jogador têm o pivô no pescoço; o do pet fica no chão, embaixo dele.
    const ancora = montar(p, porOsso[p.osso], p.osso === 'pet' ? new THREE.Vector3(0, 0, 0) : PESCOCO)
    topo.push({ nome: p.nome, ancora, yBase: ancora.position.y, rotacao: p.rotacao })
  }

  const particulas = modelo.particulas ? new Aura(modelo.particulas) : null
  if (particulas && ehPet) porOsso.pet.add(particulas.grupo)

  let ultimoQuadro = -1
  return {
    porOsso,
    particulas: ehPet ? null : (particulas?.grupo ?? null),
    animar(t, dt) {
      if (textura && quadros > 1) {
        const q = Math.floor((t * 1000) / (modelo.msPorQuadro ?? 100)) % quadros
        if (q !== ultimoQuadro) {
          textura.offset.set(0, 1 - (q + 1) / quadros)
          ultimoQuadro = q
        }
      }
      for (const p of topo) {
        const [rx, ry, rz] = p.rotacao
        if (modelo.animacao === 'capa') {
          // Oscila de leve afastando a barra do corpo. Com a capa virada (y ≈ 180°, a arte para
          // trás), o x local aponta ao contrário, então o sinal acompanha o y base.
          const sinal = Math.cos(ry * RAD) < 0 ? -1 : 1
          girar(p.ancora, [rx + sinal * (7 + 4 * Math.sin(t * 1.7)), ry, rz])
        } else if (modelo.animacao === 'asas') {
          const bater = 20 * Math.sin(t * RITMO_ASAS)
          if (p.nome === 'asa-esquerda') girar(p.ancora, [rx, ry + bater, rz])
          else if (p.nome === 'asa-direita') girar(p.ancora, [rx, ry - bater, rz])
        } else if (modelo.animacao === 'flutuar') {
          p.ancora.position.y = p.yBase + Math.sin((t * Math.PI * 2) / 2)
          girar(p.ancora, [rx, ry + ((t * 0.6) / RAD) % 360, rz])
        } else if (modelo.animacao === 'nuvem') {
          p.ancora.position.y = p.yBase + 0.8 * Math.sin(t * 1.4)
          girar(p.ancora, [rx, ry + 8.6 * Math.sin(t * 0.5), rz])
        } else if (modelo.animacao === 'pet-boneco' && p.nome === 'boneco') {
          girar(p.ancora, [rx, ry, rz + 3 * Math.sin(t * 1.6)])
        } else if (modelo.animacao === 'pet-slime' && p.nome === 'slime') {
          // Pula e amassa ao tocar o chão, como no DesenhoCosmetico do mod (parado: 5 px).
          const alto = Math.sin(((t * 1.1) % 1) * Math.PI)
          const amassa = Math.max(0, 1 - alto * 4) * 0.22
          p.ancora.position.y = p.yBase + 5 * alto
          p.ancora.scale.set(1 + amassa, 1 - amassa + 0.06 * alto, 1 + amassa)
        }
      }
      if (modelo.animacao === 'gorro' || modelo.animacao === 'pet-boneco') {
        // Mesmos ângulos do mod: a ponta do gorro balança com cada gomo atrasado; o boneco acena.
        for (const p of nomeadas) {
          const [rx, ry, rz] = p.rotacao
          let dz = 0
          if (p.nome === 'pompom') dz = 7 * Math.sin(t * 2.2 - 1.2)
          else if (p.nome.startsWith('gomo-')) dz = 7 * Math.sin(t * 2.2 - Number(p.nome.slice(5)) * 0.4)
          else if (p.nome === 'braco-esquerda') dz = 22 * Math.max(0, Math.sin(t * 2.4))
          else if (p.nome === 'braco-direita') dz = -6 * Math.sin(t * 1.6)
          else if (p.nome === 'cabeca-pet') dz = -4 * Math.sin(t * 1.6 + 0.6)
          girar(p.ancora, [rx, ry, rz + dz])
        }
      }
      if (modelo.animacao === 'asas') {
        // Mesmo atraso (0,9 rad) e amplitude parada (16°) do DesenhoCosmetico do mod.
        const dobra = 16 * Math.sin(t * RITMO_ASAS - 0.9)
        for (const p of pontas) {
          const [rx, ry, rz] = p.rotacao
          girar(p.ancora, [rx, p.nome === 'ponta-esquerda' ? ry + dobra : ry - dobra, rz])
        }
      }
      particulas?.animar(t, dt)
    },
    descartar() {
      geos.forEach((g) => g.dispose())
      material.dispose()
      textura?.dispose()
      particulas?.descartar()
    },
  }
}

/** Frequência das asas em rad/s, constante (só do tempo). No mod, DesenhoCosmetico.parte deve usar o mesmo valor: andar só aumenta a amplitude, nunca a frequência. */
const RITMO_ASAS = 4

/** Pose parada para `prefers-reduced-motion` e miniaturas: capa um pouco afastada do corpo. */
export function poseParada(c: Cosmetico) {
  c.animar(0, 0)
}

/** Rotação em graus, matriz Rz·Ry·Rx (contrato: client/docs/cosmeticos.md). */
function girar(o: THREE.Object3D, graus: Vec3) {
  o.rotation.set(graus[0] * RAD, graus[1] * RAD, graus[2] * RAD, 'ZYX')
}

// --- Partículas das auras ---------------------------------------------------------------------

interface Faisca {
  malha: THREE.Mesh
  material: THREE.MeshBasicMaterial
  vida: number
  duracao: number
  vel: THREE.Vector3
  angulo: number
  altura: number
  /** Neve: raio e fase fixos de cada floco. */
  raio?: number
  fase?: number
}

/** Aura com partículas simples: cubinhos de 1 px que sobem e somem, ou orbitam o jogador. */
class Aura {
  grupo = new THREE.Group()
  private geo = new THREE.BoxGeometry(1, 1, 1)
  private pool: Faisca[] = []
  private acumulado = 0
  private semente = 1

  constructor(private p: Particulas) {
    const maximo = p.forma === 'orbita' ? Math.max(1, Math.round(p.quantidade)) : Math.ceil(p.quantidade * 2.5) + 2
    const c1 = new THREE.Color(p.cor), c2 = new THREE.Color(p.cor2)
    for (let i = 0; i < maximo; i++) {
      const material = new THREE.MeshBasicMaterial({ color: c1.clone().lerp(c2, this.aleatorio()), transparent: true, depthWrite: false })
      const malha = new THREE.Mesh(this.geo, material)
      malha.visible = false
      this.grupo.add(malha)
      this.pool.push({ malha, material, vida: 0, duracao: 0, vel: new THREE.Vector3(), angulo: 0, altura: 0 })
    }
    if (p.forma === 'neve') {
      // Flocos fixos que só dependem do tempo, como no mod.
      this.pool.forEach((f) => {
        f.angulo = this.aleatorio() * Math.PI * 2
        f.raio = p.raio * (0.45 + 0.55 * this.aleatorio())
        f.fase = this.aleatorio()
        f.malha.visible = true
        f.malha.scale.setScalar(0.8)
      })
      this.animar(0.5, 0)
    } else if (p.forma === 'orbita') {
      this.pool.forEach((f, i) => {
        f.angulo = (i / this.pool.length) * Math.PI * 2
        f.altura = p.altura[0] + ((p.altura[1] - p.altura[0]) * (i + 0.5)) / this.pool.length
        f.malha.visible = true
        f.material.opacity = 0.9
        f.malha.scale.setScalar(0.9)
      })
    } else {
      // Começa com algumas no ar para a pré-visualização já abrir com a aura.
      for (let i = 0; i < Math.min(this.pool.length, Math.ceil(p.quantidade)); i++) {
        this.nascer(this.pool[i]!)
        this.pool[i]!.vida = this.aleatorio() * this.pool[i]!.duracao
        this.posicionar(this.pool[i]!)
      }
    }
  }

  private aleatorio() {
    // Gerador simples e determinístico: a miniatura sai sempre igual.
    this.semente = (this.semente * 16807) % 2147483647
    return (this.semente - 1) / 2147483646
  }

  private nascer(f: Faisca) {
    const { altura, raio, velocidade, forma } = this.p
    const a = this.aleatorio() * Math.PI * 2
    const r = raio * (0.55 + 0.45 * this.aleatorio())
    const chama = forma === 'chama'
    f.angulo = a
    f.altura = chama ? altura[0] + (altura[1] - altura[0]) * 0.3 * this.aleatorio() : altura[0] + (altura[1] - altura[0]) * this.aleatorio()
    f.malha.position.set(Math.cos(a) * r, f.altura, Math.sin(a) * r)
    f.vel.set((this.aleatorio() - 0.5) * 0.6, (chama ? 6 : 2.5) * velocidade * (0.6 + 0.8 * this.aleatorio()), (this.aleatorio() - 0.5) * 0.6)
    f.duracao = chama ? 1.1 : 1.6 + this.aleatorio()
    f.vida = 0
    f.malha.visible = true
  }

  private posicionar(f: Faisca) {
    f.malha.position.addScaledVector(f.vel, f.vida)
    this.aparencia(f)
  }

  private aparencia(f: Faisca) {
    const k = f.vida / f.duracao
    // Acende rápido e apaga devagar; a chama encolhe.
    f.material.opacity = Math.min(1, k * 6) * (1 - k)
    f.malha.scale.setScalar(this.p.forma === 'chama' ? 1.1 * (1 - k * 0.7) : 0.8)
  }

  animar(t: number, dt: number) {
    if (this.p.forma === 'neve') {
      // Cai de altura[1] a altura[0] (~6 s com velocidade 1), balançando de lado.
      const [h0, h1] = this.p.altura
      this.pool.forEach((f, i) => {
        const k = (((f.fase ?? 0) + t * this.p.velocidade * 0.16) % 1 + 1) % 1
        f.malha.position.set(
          Math.cos(f.angulo) * (f.raio ?? 0) + Math.sin(t * 1.3 + i * 1.7) * 1.4,
          h1 - (h1 - h0) * k,
          Math.sin(f.angulo) * (f.raio ?? 0) + Math.cos(t * 1.1 + i) * 0.8,
        )
        f.material.opacity = Math.min(1, k * 8, (1 - k) * 6)
      })
      return
    }
    if (this.p.forma === 'orbita') {
      this.pool.forEach((f) => {
        const a = f.angulo + t * this.p.velocidade
        f.malha.position.set(Math.cos(a) * this.p.raio, f.altura + Math.sin(t * 2 + f.angulo) * 0.8, Math.sin(a) * this.p.raio)
      })
      return
    }
    this.acumulado += dt * this.p.quantidade
    for (const f of this.pool) {
      if (!f.malha.visible) {
        if (this.acumulado >= 1) {
          this.acumulado -= 1
          this.nascer(f)
        }
        continue
      }
      f.vida += dt
      if (f.vida >= f.duracao) {
        f.malha.visible = false
        continue
      }
      f.malha.position.addScaledVector(f.vel, dt)
      this.aparencia(f)
    }
    this.acumulado = Math.min(this.acumulado, 2)
  }

  descartar() {
    this.geo.dispose()
    this.pool.forEach((f) => f.material.dispose())
  }
}

// --- Cena -------------------------------------------------------------------------------------

export interface Equipado {
  modelo: Modelo
  imagem: HTMLImageElement | HTMLCanvasElement | null
}

const ALVO = new THREE.Vector3(0, 17, 0)

/** Cena do preview grande: boneco, cosméticos, câmera, giro com o mouse e laço de animação. */
export class Cena {
  readonly renderer: THREE.WebGLRenderer
  private cena = new THREE.Scene()
  private camera = new THREE.PerspectiveCamera(30, 1, 1, 1000)
  private raiz = new THREE.Group()
  private jogador: Jogador | null = null
  private cosmeticos: { c: Cosmetico }[] = []
  private anterior = 0
  private quadro = 0
  private t = 0
  /** Giro em y (radianos): o do usuário e o automático. */
  giro = -0.5
  private alvoGiro: number | null = null
  private arrastando = false
  private ultimoArraste = -Infinity
  private reduzido = false

  constructor(private canvas: HTMLCanvasElement) {
    this.renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: false, powerPreference: 'low-power' })
    this.renderer.setClearColor(0x000000, 0)
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2))
    this.cena.add(this.raiz)
    this.camera.position.set(0, 26, 92)
    this.camera.lookAt(ALVO)
  }

  definirJogador(skin: HTMLImageElement | HTMLCanvasElement) {
    this.cosmeticos.forEach(({ c }) => this.soltar(c))
    if (this.jogador) {
      this.raiz.remove(this.jogador.grupo)
      this.jogador.descartar()
    }
    this.jogador = montarJogador(skin)
    this.raiz.add(this.jogador.grupo)
    this.cosmeticos.forEach(({ c }) => this.prender(c))
    this.desenhar()
  }

  definirCosmeticos(lista: Equipado[]) {
    this.cosmeticos.forEach(({ c }) => {
      this.soltar(c)
      c.descartar()
    })
    this.cosmeticos = lista.map((e) => ({ c: montarCosmetico(e.modelo, e.imagem) }))
    this.cosmeticos.forEach(({ c }) => {
      this.prender(c)
      if (this.reduzido) poseParada(c)
    })
    this.desenhar()
  }

  private prender(c: Cosmetico) {
    if (!this.jogador) return
    this.jogador.cabeca.add(c.porOsso.cabeca)
    this.jogador.corpo.add(c.porOsso.corpo)
    // O pet fica ao lado do jogador, à direita dele, um pouco para trás.
    c.porOsso.pet.position.set(-13, 0, -2)
    this.raiz.add(c.porOsso.pet)
    if (c.particulas) this.raiz.add(c.particulas)
  }

  private soltar(c: Cosmetico) {
    c.porOsso.cabeca.removeFromParent()
    c.porOsso.corpo.removeFromParent()
    c.porOsso.pet.removeFromParent()
    c.particulas?.removeFromParent()
  }

  /** Gira devagar até um ângulo (ex.: mostrar as costas ao escolher uma capa). */
  olharPara(angulo: number) {
    // Pelo caminho mais curto.
    const volta = Math.PI * 2
    const atual = ((this.giro % volta) + volta) % volta
    let delta = (((angulo - atual) % volta) + volta) % volta
    if (delta > Math.PI) delta -= volta
    if (this.reduzido) {
      this.giro += delta
      this.desenhar()
    } else {
      this.alvoGiro = this.giro + delta
    }
  }

  arrastar(dx: number) {
    this.alvoGiro = null
    this.giro += dx * 0.012
    this.ultimoArraste = this.t
    this.desenhar()
  }

  set segurando(v: boolean) {
    this.arrastando = v
    if (!v) this.ultimoArraste = this.t
  }

  set movimentoReduzido(v: boolean) {
    this.reduzido = v
    if (v) {
      this.parar()
      this.cosmeticos.forEach(({ c }) => poseParada(c))
      if (this.jogador) {
        this.jogador.bracoDireito.rotation.set(0, 0, 0)
        this.jogador.bracoEsquerdo.rotation.set(0, 0, 0)
      }
      this.desenhar()
    } else {
      this.comecar()
    }
  }

  redimensionar(largura: number, altura: number) {
    if (largura < 1 || altura < 1) return
    this.renderer.setSize(largura, altura, false)
    this.camera.aspect = largura / altura
    // Cabe o boneco com auréola e asas abertas, mesmo em telas estreitas.
    const vertical = 23 / Math.tan((this.camera.fov / 2) * RAD)
    const horizontal = 18 / Math.tan((this.camera.fov / 2) * RAD) / this.camera.aspect
    const dist = Math.max(vertical, horizontal)
    this.camera.position.set(0, ALVO.y + dist * 0.16, dist)
    this.camera.lookAt(ALVO)
    this.camera.updateProjectionMatrix()
    this.desenhar()
  }

  comecar() {
    if (this.quadro || this.reduzido) return
    const passo = (agora: number) => {
      this.quadro = requestAnimationFrame(passo)
      const dt = this.anterior ? Math.min((agora - this.anterior) / 1000, 0.1) : 0
      this.anterior = agora
      this.t += dt
      this.atualizar(dt)
      this.desenhar()
    }
    this.quadro = requestAnimationFrame(passo)
  }

  parar() {
    cancelAnimationFrame(this.quadro)
    this.quadro = 0
    this.anterior = 0
  }

  private atualizar(dt: number) {
    if (this.alvoGiro !== null) {
      const falta = this.alvoGiro - this.giro
      this.giro += falta * Math.min(1, dt * 4)
      if (Math.abs(falta) < 0.002) this.alvoGiro = null
    } else if (!this.arrastando && this.t - this.ultimoArraste > 2.5) {
      this.giro += dt * 0.35
    }
    if (this.jogador) {
      // Respiração dos braços, como o jogador parado no Minecraft.
      const balanco = Math.sin(this.t * 1.2) * 0.05
      this.jogador.bracoDireito.rotation.z = -(0.05 + balanco)
      this.jogador.bracoEsquerdo.rotation.z = 0.05 + balanco
    }
    this.cosmeticos.forEach(({ c }) => c.animar(this.t, dt))
  }

  desenhar() {
    this.raiz.rotation.y = this.giro
    this.renderer.render(this.cena, this.camera)
  }

  descartar() {
    this.parar()
    this.cosmeticos.forEach(({ c }) => c.descartar())
    this.jogador?.descartar()
    this.renderer.dispose()
  }
}

// --- Miniaturas -------------------------------------------------------------------------------

let rendererMiniaturas: THREE.WebGLRenderer | null = null
let skinMiniaturas: HTMLCanvasElement | null = null

/**
 * Desenha a miniatura de um cosmético (PNG em data URL) com um único renderer escondido, para não
 * abrir um contexto WebGL por card. O item aparece num boneco com a skin padrão, enquadrado nele.
 */
export function miniatura(tipo: string, e: Equipado, tamanho = 192): string {
  if (!rendererMiniaturas) {
    rendererMiniaturas = new THREE.WebGLRenderer({ alpha: true, antialias: false, preserveDrawingBuffer: true, powerPreference: 'low-power' })
    rendererMiniaturas.setClearColor(0x000000, 0)
  }
  skinMiniaturas ??= skinPadrao()
  const r = rendererMiniaturas
  r.setSize(tamanho, tamanho, false)
  const cena = new THREE.Scene()
  const raiz = new THREE.Group()
  cena.add(raiz)
  const jogador = montarJogador(skinMiniaturas, false)
  const c = montarCosmetico(e.modelo, e.imagem)
  jogador.cabeca.add(c.porOsso.cabeca)
  jogador.corpo.add(c.porOsso.corpo)
  // O pet aparece sozinho no card.
  if (tipo === 'pet') raiz.add(c.porOsso.pet)
  else raiz.add(jogador.grupo)
  if (c.particulas) raiz.add(c.particulas)
  poseParada(c)
  if (c.particulas) for (let i = 0; i < 30; i++) c.animar(i / 30, 1 / 30)
  // Capas e asas de costas; o resto de frente, em três quartos.
  raiz.rotation.y = tipo === 'capa' || tipo === 'asas' ? Math.PI + 0.6 : -0.6
  raiz.updateMatrixWorld(true)

  const caixa = new THREE.Box3()
  if (tipo === 'aura' || tipo === 'pet') caixa.setFromObject(raiz)
  else {
    caixa.expandByObject(c.porOsso.cabeca)
    caixa.expandByObject(c.porOsso.corpo)
  }
  if (caixa.isEmpty()) caixa.setFromObject(raiz)
  const centro = caixa.getCenter(new THREE.Vector3())
  const raio = caixa.getBoundingSphere(new THREE.Sphere()).radius * (tipo === 'cabeca' ? 1.9 : 1.15)
  const camera = new THREE.PerspectiveCamera(30, 1, 0.5, 1000)
  const dist = raio / Math.sin(15 * RAD)
  camera.position.set(centro.x, centro.y + dist * 0.25, centro.z + dist)
  camera.lookAt(centro)
  r.render(cena, camera)
  const url = r.domElement.toDataURL('image/png')
  c.descartar()
  jogador.descartar()
  return url
}
