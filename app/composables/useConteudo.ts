// Mods e conteúdo (Fase 5). O núcleo mexe nos arquivos e fala com o Modrinth; aqui só a tela.
import { invoke } from '@tauri-apps/api/core'

export type TipoConteudo = 'mod' | 'resourcepack' | 'shader'
export type Ordem = 'relevance' | 'downloads' | 'updated'

export interface Origem {
  projeto: string
  slug: string
  titulo: string
  icone: string | null
  versao: string
}

export interface Instalado {
  arquivo: string
  nome: string
  versao: string | null
  ativo: boolean
  tamanho: number
  protegido: boolean
  origem: Origem | null
}

export interface ResultadoBusca {
  projeto: string
  slug: string
  titulo: string
  descricao: string
  autor: string
  icone: string | null
  downloads: number
  categorias: string[]
}

export interface Pagina {
  itens: ResultadoBusca[]
  total: number
}

export const ABAS: { tipo: TipoConteudo | 'modpack'; rotulo: string }[] = [
  { tipo: 'mod', rotulo: 'Mods' },
  { tipo: 'resourcepack', rotulo: 'Resource packs' },
  { tipo: 'shader', rotulo: 'Shaders' },
  { tipo: 'modpack', rotulo: 'Modpacks' },
]

/** Estado do Boost de uma instância (`conteudo_boost_estado`). */
export interface EstadoBoost { disponivel: boolean; ativo: boolean; mods: string[]; aviso?: string | null }

/** Nome e o que cada mod do Boost faz, para a lista "o que o Boost faz". */
export const MODS_BOOST: Record<string, { nome: string; faz: string }> = {
  sodium: { nome: 'Sodium', faz: 'Reescreve a renderização: mesmo visual, FPS bem maior. Fica no padrão dele, que já é o melhor equilíbrio.' },
  lithium: { nome: 'Lithium', faz: 'Otimiza a lógica do mundo (física, mobs, redstone) sem mudar o comportamento.' },
  'ferrite-core': { nome: 'FerriteCore', faz: 'Gasta bem menos memória RAM com modelos e estados de blocos.' },
  immediatelyfast: { nome: 'ImmediatelyFast', faz: 'Desenha HUD, textos, placas e entidades com menos chamadas à placa de vídeo.' },
  entityculling: { nome: 'EntityCulling', faz: 'Não desenha mobs e baús escondidos atrás de paredes.' },
  'dynamic-fps': { nome: 'Dynamic FPS', faz: 'Janela fora de foco a 30 FPS e minimizada a 0, com o som normal. Parado 5 min, 10 FPS.' },
  badoptimizations: { nome: 'BadOptimizations', faz: 'Evita cálculos repetidos a cada quadro (luz, céu, mapa de cores).' },
}

/** Categorias do Modrinth em português (as que mais aparecem). */
const CATEGORIAS: Record<string, string> = {
  optimization: 'Desempenho',
  utility: 'Utilidade',
  decoration: 'Decoração',
  adventure: 'Aventura',
  technology: 'Tecnologia',
  magic: 'Magia',
  storage: 'Armazenamento',
  equipment: 'Equipamento',
  'game-mechanics': 'Mecânicas',
  'worldgen': 'Geração de mundo',
  library: 'Biblioteca',
  mobs: 'Mobs',
  food: 'Comida',
  transportation: 'Transporte',
  social: 'Social',
  management: 'Gerenciamento',
  minigame: 'Minigame',
  cursed: 'Bizarro',
  economy: 'Economia',
  combat: 'Combate',
  '16x': '16x',
  '32x': '32x',
  'vanilla-like': 'Parecido com o vanilla',
  realistic: 'Realista',
  simplistic: 'Simples',
  themed: 'Temático',
  tweaks: 'Ajustes',
  'gui': 'Interface',
  pvp: 'PvP',
  'semi-realistic': 'Semi-realista',
  fantasy: 'Fantasia',
  cartoon: 'Cartoon',
  potato: 'PC fraco',
  low: 'Leve',
  medium: 'Médio',
  high: 'Pesado',
  screenshot: 'Para prints',
}

/** O Modrinth mistura loaders nas categorias; o selo mostra a categoria de verdade. */
const LOADERS = new Set(['fabric', 'forge', 'neoforge', 'quilt', 'babric', 'bta-babric', 'legacy-fabric', 'ornithe', 'rift', 'liteloader', 'modloader', 'nilloader', 'java-agent', 'iris', 'optifine', 'canvas', 'vanilla', 'minecraft', 'datapack', 'bukkit', 'paper', 'spigot', 'sponge', 'purpur', 'folia', 'velocity', 'bungeecord', 'waterfall'])
export const categoriaPrincipal = (cs: string[]) => cs.find((c) => !LOADERS.has(c)) ?? null

export const categoria = (c: string) => CATEGORIAS[c] ?? c.charAt(0).toUpperCase() + c.slice(1).replace(/-/g, ' ')

export function downloads(n: number) {
  if (n >= 1_000_000) return `${(n / 1_000_000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} mi`
  if (n >= 1_000) return `${Math.round(n / 1_000).toLocaleString('pt-BR')} mil`
  return n.toLocaleString('pt-BR')
}

export const listar = (instancia: string, tipo: TipoConteudo) => invoke<Instalado[]>('conteudo_listar', { instancia, tipo })
export const buscar = (instancia: string, tipo: TipoConteudo, termo: string, ordem: Ordem, offset: number) =>
  invoke<Pagina>('conteudo_buscar', { instancia, tipo, termo, ordem, offset })
export const instalar = (instancia: string, tipo: TipoConteudo, projeto: string) => invoke<string[]>('conteudo_instalar', { instancia, tipo, projeto })
export const alternar = (instancia: string, tipo: TipoConteudo, arquivo: string, ativo: boolean) =>
  invoke<string>('conteudo_alternar', { instancia, tipo, arquivo, ativo })
export const remover = (instancia: string, tipo: TipoConteudo, arquivo: string) => invoke<void>('conteudo_remover', { instancia, tipo, arquivo })
export const adicionar = (instancia: string, tipo: TipoConteudo, caminhos: string[]) => invoke<string[]>('conteudo_adicionar', { instancia, tipo, caminhos })
/** Liga ou desliga; devolve os mods do Boost que não existem para esta versão. */
export const boost = (instancia: string, ligar: boolean) => invoke<string[]>('conteudo_boost', { instancia, ligar })
export const estadoBoost = (instancia: string) => invoke<EstadoBoost>('conteudo_boost_estado', { instancia })
export const abrirPasta = (instancia: string, tipo: TipoConteudo) => invoke<void>('conteudo_abrir_pasta', { instancia, tipo })
