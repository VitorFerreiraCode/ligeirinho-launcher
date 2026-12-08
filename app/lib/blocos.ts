// Blocos para ícone de instância: pixel art própria do Ligeirinho (8×8 por face), gerada por
// código com sementes fixas. Nada de textura da Mojang: só a ideia de "um bloco".

export type Face = string[] // 64 cores, linha por linha

export interface Bloco {
  id: string
  nome: string
  topo: Face
  lado: Face
}

const N = 8

function semente(texto: string) {
  let h = 2166136261
  for (let i = 0; i < texto.length; i++) h = Math.imul(h ^ texto.charCodeAt(i), 16777619)
  return h >>> 0
}

/** Gerador pseudoaleatório determinístico (mulberry32). */
function gerador(texto: string) {
  let a = semente(texto)
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const escolher = (r: () => number, p: string[]) => p[Math.floor(r() * p.length)]!

function ruido(id: string, paleta: string[]): Face {
  const r = gerador(id)
  return Array.from({ length: N * N }, () => escolher(r, paleta))
}

/** Minério: base de pedra com manchas de 2–3 pixels da cor do minério. */
function minerio(id: string, base: string[], cor: string[]): Face {
  const f = ruido(id + 'b', base)
  const r = gerador(id + 'm')
  for (let k = 0; k < 5; k++) {
    const x = Math.floor(r() * 7), y = Math.floor(r() * 7)
    f[y * N + x] = cor[0]!
    if (r() > 0.3) f[y * N + x + 1] = escolher(r, cor)
    if (r() > 0.5) f[(y + 1) * N + x] = escolher(r, cor)
  }
  return f
}

/** Lado com faixa em cima (grama, neve): `linhas` de cima com a outra paleta, borda irregular. */
function comFaixa(id: string, base: string[], faixa: string[], linhas: number): Face {
  const f = ruido(id, base)
  const r = gerador(id + 'f')
  for (let x = 0; x < N; x++) {
    const fundo = linhas + (r() > 0.55 ? 1 : 0)
    for (let y = 0; y < fundo; y++) f[y * N + x] = escolher(r, faixa)
  }
  return f
}

function aneis(id: string, claro: string[], escuro: string[], casca: string[]): Face {
  const r = gerador(id)
  return Array.from({ length: N * N }, (_, i) => {
    const x = i % N, y = Math.floor(i / N)
    if (x === 0 || y === 0 || x === 7 || y === 7) return escolher(r, casca)
    const d = Math.max(Math.abs(x - 3.5), Math.abs(y - 3.5))
    return Math.floor(d) % 2 === 0 ? escolher(r, claro) : escolher(r, escuro)
  })
}

function listras(id: string, paleta: string[], escuro: string, vertical: boolean): Face {
  const r = gerador(id)
  const col = Array.from({ length: N }, () => r() > 0.6)
  return Array.from({ length: N * N }, (_, i) => {
    const x = i % N, y = Math.floor(i / N)
    return col[vertical ? x : y] && r() > 0.25 ? escuro : escolher(r, paleta)
  })
}

function tabuas(id: string, paleta: string[], linha: string): Face {
  const r = gerador(id)
  return Array.from({ length: N * N }, (_, i) => {
    const x = i % N, y = Math.floor(i / N)
    if (y % 4 === 3) return linha
    if ((y < 4 && x === 5) || (y >= 4 && x === 1)) return linha
    return escolher(r, paleta)
  })
}

function tijolos(id: string, paleta: string[], massa: string): Face {
  const r = gerador(id)
  return Array.from({ length: N * N }, (_, i) => {
    const x = i % N, y = Math.floor(i / N)
    if (y % 2 === 1) return massa
    const desloc = Math.floor(y / 2) % 2 === 0 ? 0 : 2
    if ((x + desloc) % 4 === 3) return massa
    return escolher(r, paleta)
  })
}

/** Bloco metálico: moldura clara, miolo liso com brilho na diagonal. */
function metal(id: string, base: string[], claro: string, escuro: string): Face {
  const r = gerador(id)
  return Array.from({ length: N * N }, (_, i) => {
    const x = i % N, y = Math.floor(i / N)
    if (x === 0 || y === 0) return claro
    if (x === 7 || y === 7) return escuro
    if (x + y === 4 || x + y === 5) return claro
    return escolher(r, base)
  })
}

function cristal(id: string, base: string[], brilho: string[]): Face {
  const f = ruido(id, base)
  const r = gerador(id + 'c')
  for (let k = 0; k < 3; k++) {
    const x = 1 + Math.floor(r() * 6)
    for (let y = 1 + Math.floor(r() * 2); y < 7; y++) f[y * N + x] = escolher(r, brilho)
  }
  return f
}

function abobora(id: string): { topo: Face; lado: Face } {
  const laranja = ['#e07a1f', '#d96f14', '#ea8a2c', '#c8620f']
  const topo = ruido(id + 't', laranja)
  for (const [x, y] of [[3, 3], [4, 3], [3, 4], [4, 4]] as const) topo[y * N + x] = '#5b3a1a'
  topo[2 * N + 4] = '#4c7a2a'
  return { topo, lado: listras(id + 'l', laranja, '#b4560c', true) }
}

// Paletas
const PEDRA = ['#7d7d85', '#74747c', '#868690', '#6b6b73']
const TERRA = ['#7a5232', '#6e482b', '#86603d', '#5f3e24']
const GRAMA = ['#5f9e3a', '#56923a', '#6aab42', '#4d8432']

function gerar(): Bloco[] {
  const b = (id: string, nome: string, topo: Face, lado: Face = topo): Bloco => ({ id, nome, topo, lado })
  const ab = abobora('abobora')
  return [
    b('grama', 'Grama', ruido('grama-t', GRAMA), comFaixa('grama-l', TERRA, GRAMA, 2)),
    b('terra', 'Terra', ruido('terra', TERRA)),
    b('pedra', 'Pedra', ruido('pedra', PEDRA)),
    b('areia', 'Areia', ruido('areia', ['#dccf98', '#d4c68c', '#e3d7a4', '#cbbd82'])),
    b('madeira', 'Tronco', aneis('madeira-t', ['#b8894f', '#c4955a'], ['#9c7040', '#a97b48'], ['#5a3f24']), listras('madeira-l', ['#6b4a2b', '#5f4126', '#735030'], '#4a321c', true)),
    b('tabuas', 'Tábuas', tabuas('tabuas', ['#b08550', '#a67c49', '#ba8f59'], '#7d5a33')),
    b('folhas', 'Folhas', ruido('folhas', ['#3f7a2a', '#36692a', '#4a8a30', '#2b5420', '#3f7a2a'])),
    b('neve', 'Neve', ruido('neve-t', ['#f2f6fa', '#e8eef4', '#ffffff']), comFaixa('neve-l', TERRA, ['#f2f6fa', '#e8eef4'], 2)),
    b('gelo', 'Gelo', cristal('gelo', ['#9cc4f0', '#8fb9e8', '#a9cff5'], ['#d6ebff', '#c4e0fc'])),
    b('obsidiana', 'Obsidiana', cristal('obsidiana', ['#16101f', '#1c1428', '#120d19', '#21182f'], ['#3b2566', '#4a2d82'])),
    b('diamante', 'Minério de diamante', minerio('diamante', PEDRA, ['#5fe0d8', '#8af0ea', '#3cc4bc'])),
    b('esmeralda', 'Minério de esmeralda', minerio('esmeralda', PEDRA, ['#3ed16a', '#6de08f', '#24a84d'])),
    b('redstone', 'Minério vermelho', minerio('redstone', PEDRA, ['#e0322b', '#ff5a4f', '#b3201b'])),
    b('ouro', 'Bloco de ouro', metal('ouro', ['#f2c94c', '#eabd3a', '#f7d45e'], '#fff0a8', '#c99a1c')),
    b('ferro', 'Bloco de ferro', metal('ferro', ['#d9d9de', '#cfcfd6', '#e3e3e8'], '#ffffff', '#a8a8b0')),
    b('ametista', 'Cristal roxo', cristal('ametista', ['#7c3aed', '#6d2fd6', '#8b4cf7', '#5b21b6'], ['#c4b5fd', '#a78bfa'])),
    b('tijolos', 'Tijolos', tijolos('tijolos', ['#a5523b', '#9a4a34', '#b05d44'], '#c9b9a6')),
    b('netherrack', 'Pedra vermelha', ruido('netherrack', ['#7a2a2a', '#6d2424', '#873232', '#5e1d1d'])),
    b('fim', 'Pedra clara', ruido('fim', ['#e3e0a8', '#d8d49a', '#ece9b6', '#cfcb8f'])),
    b('abobora', 'Abóbora', ab.topo, ab.lado),
  ]
}

let cache: Bloco[] | null = null
export const blocos = () => (cache ??= gerar())
export const bloco = (id: string) => blocos().find((b) => b.id === id) ?? blocos()[0]!

/** Escurece uma cor #rrggbb (faces de lado do cubo). */
export function sombra(hex: string, f: number) {
  const n = parseInt(hex.slice(1), 16)
  const c = (s: number) => Math.round(((n >> s) & 255) * f).toString(16).padStart(2, '0')
  return `#${c(16)}${c(8)}${c(0)}`
}
