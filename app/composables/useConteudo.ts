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
  { tipo: 'mod', rotulo: _t('Mods') },
  { tipo: 'resourcepack', rotulo: _t('Resource packs') },
  { tipo: 'shader', rotulo: _t('Shaders') },
  { tipo: 'modpack', rotulo: _t('Modpacks') },
]

/** Estado do Boost de uma instância (`conteudo_boost_estado`). */
export interface EstadoBoost { disponivel: boolean; ativo: boolean; mods: string[]; aviso?: string | null }

/** Nome e o que cada mod do Boost faz, para a lista "o que o Boost faz". */
export const MODS_BOOST: Record<string, { nome: string; faz: string }> = {
  sodium: { nome: 'Sodium', faz: _t('Reescreve a renderização: mesmo visual, FPS bem maior. Fica no padrão dele, que já é o melhor equilíbrio.') },
  lithium: { nome: 'Lithium', faz: _t('Otimiza a lógica do mundo (física, mobs, redstone) sem mudar o comportamento.') },
  'ferrite-core': { nome: 'FerriteCore', faz: _t('Gasta bem menos memória RAM com modelos e estados de blocos.') },
  immediatelyfast: { nome: 'ImmediatelyFast', faz: _t('Desenha HUD, textos, placas e entidades com menos chamadas à placa de vídeo.') },
  entityculling: { nome: 'EntityCulling', faz: _t('Não desenha mobs e baús escondidos atrás de paredes.') },
  'dynamic-fps': { nome: 'Dynamic FPS', faz: _t('Janela fora de foco a 30 FPS e minimizada a 0, com o som normal. Parado 5 min, 10 FPS.') },
  badoptimizations: { nome: 'BadOptimizations', faz: _t('Evita cálculos repetidos a cada quadro (luz, céu, mapa de cores).') },
}

/** Categorias do Modrinth em português (as que mais aparecem). */
const CATEGORIAS: Record<string, string> = {
  optimization: _t('Desempenho'),
  utility: _t('Utilidade'),
  decoration: _t('Decoração'),
  adventure: _t('Aventura'),
  technology: _t('Tecnologia'),
  magic: _t('Magia'),
  storage: _t('Armazenamento'),
  equipment: _t('Equipamento'),
  'game-mechanics': _t('Mecânicas'),
  'worldgen': _t('Geração de mundo'),
  library: _t('Biblioteca'),
  mobs: _t('Mobs'),
  food: _t('Comida'),
  transportation: _t('Transporte'),
  social: _t('Social'),
  management: _t('Gerenciamento'),
  minigame: _t('Minigame'),
  cursed: _t('Bizarro'),
  economy: _t('Economia'),
  combat: _t('Combate'),
  '16x': '16x',
  '32x': '32x',
  'vanilla-like': _t('Parecido com o vanilla'),
  realistic: _t('Realista'),
  simplistic: _t('Simples'),
  themed: _t('Temático'),
  tweaks: _t('Ajustes'),
  'gui': _t('Interface'),
  pvp: _t('PvP'),
  'semi-realistic': _t('Semi-realista'),
  fantasy: _t('Fantasia'),
  cartoon: _t('Cartoon'),
  potato: _t('PC fraco'),
  low: _t('Leve'),
  medium: _t('Médio'),
  high: _t('Pesado'),
  screenshot: _t('Para prints'),
}

/** O Modrinth mistura loaders nas categorias; o selo mostra a categoria de verdade. */
const LOADERS = new Set(['fabric', 'forge', 'neoforge', 'quilt', 'babric', 'bta-babric', 'legacy-fabric', 'ornithe', 'rift', 'liteloader', 'modloader', 'nilloader', 'java-agent', 'iris', 'optifine', 'canvas', 'vanilla', 'minecraft', 'datapack', 'bukkit', 'paper', 'spigot', 'sponge', 'purpur', 'folia', 'velocity', 'bungeecord', 'waterfall'])
export const categoriaPrincipal = (cs: string[]) => cs.find((c) => !LOADERS.has(c)) ?? null

export const categoria = (c: string) => (CATEGORIAS[c] ? t(CATEGORIAS[c]) : c.charAt(0).toUpperCase() + c.slice(1).replace(/-/g, ' '))

export function downloads(n: number) {
  if (n >= 1_000_000) return t('{n} mi', { n: (n / 1_000_000).toLocaleString(localidade(), { maximumFractionDigits: 1 }) })
  if (n >= 1_000) return t('{n} mil', { n: Math.round(n / 1_000).toLocaleString(localidade()) })
  return n.toLocaleString(localidade())
}

export const listar = (instancia: string, tipo: TipoConteudo) => invoke<Instalado[]>('conteudo_listar', { instancia, tipo })
/** Quantos resultados por página (o núcleo aceita só estes). */
export const QUANTIDADES = [25, 50, 100, 200] as const
export type Quantidade = (typeof QUANTIDADES)[number]

export const buscar = (instancia: string, tipo: TipoConteudo, termo: string, ordem: Ordem, offset: number, quantidade: Quantidade = 25) =>
  invoke<Pagina>('conteudo_buscar', { instancia, tipo, termo, ordem, offset, quantidade })
export interface VersaoProjeto { id: string; nome: string; numero: string; tipo: string; loaders: string[]; jogo: string[]; data: string; downloads: number }
export interface ProjetoCompleto {
  projeto: string
  slug: string
  titulo: string
  descricao: string
  corpo: string
  icone: string | null
  downloads: number
  seguidores: number
  publicado: string
  atualizado: string
  licenca: string | null
  links: { site: string; codigo: string | null; issues: string | null; wiki: string | null; discord: string | null }
  galeria: { url: string; titulo: string | null; descricao: string | null }[]
  versoes: VersaoProjeto[]
}
export const projetoCompleto = (idOuSlug: string) => invoke<ProjetoCompleto>('conteudo_projeto', { idOuSlug })
/** Abre um link https no navegador do sistema (pelo núcleo). */
export const abrirLink = (url: string) => invoke<void>('conteudo_abrir_link', { url })
export const instalar = (instancia: string, tipo: TipoConteudo, projeto: string) => invoke<string[]>('conteudo_instalar', { instancia, tipo, projeto })
export const alternar = (instancia: string, tipo: TipoConteudo, arquivo: string, ativo: boolean) =>
  invoke<string>('conteudo_alternar', { instancia, tipo, arquivo, ativo })
export const remover = (instancia: string, tipo: TipoConteudo, arquivo: string) => invoke<void>('conteudo_remover', { instancia, tipo, arquivo })
export const adicionar = (instancia: string, tipo: TipoConteudo, caminhos: string[]) => invoke<string[]>('conteudo_adicionar', { instancia, tipo, caminhos })
/** Liga ou desliga; devolve os mods do Boost que não existem para esta versão. */
export const boost = (instancia: string, ligar: boolean) => invoke<string[]>('conteudo_boost', { instancia, ligar })
export const estadoBoost = (instancia: string) => invoke<EstadoBoost>('conteudo_boost_estado', { instancia })
export interface AtualizacaoMod { arquivo: string; projeto: string; titulo: string; atual: string; nova: string }
export type EstadoChecagem = 'perigoso' | 'modrinth' | 'ligeirinho' | 'naoConferido'
export interface Checagem { arquivo: string; estado: EstadoChecagem; motivo: string | null }
export interface Verificacao { mods: Checagem[]; rastros: string[] }

export const atualizacoes = (instancia: string, tipo: TipoConteudo) => invoke<AtualizacaoMod[]>('conteudo_atualizacoes', { instancia, tipo })
export const atualizarTodos = (instancia: string, tipo: TipoConteudo) =>
  invoke<{ feitos: string[]; falhas: { titulo: string; erro: string }[] }>('conteudo_atualizar_todos', { instancia, tipo })
export const verificarMods = (instancia: string) => invoke<Verificacao>('conteudo_verificar', { instancia })
export const abrirPasta = (instancia: string, tipo: TipoConteudo) => invoke<void>('conteudo_abrir_pasta', { instancia, tipo })
