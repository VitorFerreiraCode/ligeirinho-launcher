// Instâncias: as duas prontas e as criadas pelo jogador. Uma lista só, usada pelo Início,
// pela tela Instâncias e pela tela Mods e conteúdo.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import type { Perfil } from '~/composables/useConfig'
import type { Pagina } from '~/composables/useConteudo'

export type Loader = 'vanilla' | 'fabric' | 'forge' | 'neoforge' | 'quilt'

export interface Instancia {
  id: string
  nome: string
  versao: string
  loader: Loader
  /** Versão do loader fixada pelo modpack; sem ela, vale a recomendada. */
  versaoLoader?: string | null
  descricao: string
  fixa: boolean
  criadaEm: string | null
  modpack: { projeto: string | null; versao: string; nome: string } | null
  /** `bloco:<id>` (lib/blocos.ts) ou `imagem` (então `iconeDados` traz o PNG em data URL). */
  icone: string
  iconeDados?: string | null
  /** Última vez que o jogo abriu (ISO), para o "continuar jogando". */
  ultimoJogo?: string | null
  tempoJogadoS?: number
  /** Perfil de desempenho só desta instância; sem ele, vale o das Configurações. */
  perfil?: Perfil | null
}

/** Mais recentes primeiro; as nunca jogadas mantêm a ordem (prontas primeiro). */
export function porUltimoJogo(lista: Instancia[]): Instancia[] {
  return lista
    .map((i, n) => ({ i, n }))
    .sort((a, b) => (b.i.ultimoJogo ?? '').localeCompare(a.i.ultimoJogo ?? '') || a.n - b.n)
    .map(({ i }) => i)
}

/** "agora há pouco", "há 3 h", "ontem", "há 5 dias". */
export function haQuanto(iso: string | null | undefined, agora = Date.now()): string {
  if (!iso) return ''
  const min = Math.max(0, Math.round((agora - Date.parse(iso)) / 60000))
  if (min < 5) return t('agora há pouco')
  if (min < 60) return t('há {n} min', { n: min })
  const h = Math.round(min / 60)
  if (h < 24) return t('há {n} h', { n: h })
  const d = Math.round(h / 24)
  if (d === 1) return t('ontem')
  if (d < 30) return t('há {n} dias', { n: d })
  const m = Math.round(d / 30)
  return m === 1 ? t('há 1 mês') : t('há {n} meses', { n: m })
}

/** 4500 → "1 h 15 min". */
export function tempoJogado(s: number | undefined): string {
  if (!s || s < 60) return ''
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  return h ? (m ? t('{h} h {m} min', { h, m }) : t('{h} h', { h })) : t('{m} min', { m })
}

export const LOADERS: { id: Loader; rotulo: string; dica: string }[] = [
  { id: 'fabric', rotulo: 'Fabric', dica: _t('Mods modernos e o Boost de desempenho. Qualquer versão a partir da 1.14.') },
  { id: 'forge', rotulo: 'Forge', dica: _t('Da 1.7.10 à versão mais nova. Os mods clássicos e os modpacks grandes.') },
  { id: 'neoforge', rotulo: 'NeoForge', dica: _t('A continuação do Forge, da 1.20.1 em diante. Aceita shaders com o Iris.') },
  { id: 'quilt', rotulo: 'Quilt', dica: _t('Parecido com o Fabric e roda a maioria dos mods dele.') },
  { id: 'vanilla', rotulo: 'Vanilla', dica: _t('O jogo puro, sem mods. Aceita resource packs.') },
]

/** Loaders de mod que a instância carrega (igual a `conteudo::loaders_de_mod`): o Quilt roda mods
 *  de Fabric e o NeoForge da 1.20.1 ainda roda os de Forge. */
export function loadersDeMod(loader: string, versao: string): string[] {
  if (loader === 'quilt') return ['quilt', 'fabric']
  if (loader === 'neoforge' && versao === '1.20.1') return ['neoforge', 'forge']
  return [loader]
}

export const rotuloLoader = (l: string) => LOADERS.find((x) => x.id === l)?.rotulo ?? l
/** Nome para mostrar: as duas prontas têm nome traduzido; as do jogador ficam como ele escreveu. */
export const nomeInstancia = (i: Instancia) => (i.fixa ? t(i.nome) : i.nome)
export const rotuloInstancia = (i: Instancia) => `${nomeInstancia(i)} · ${i.versao} ${rotuloLoader(i.loader)}`

/** As duas prontas, para quando o núcleo não está disponível (navegador). Nome e descrição iguais aos do núcleo (traduzidos na tela). */
const PADRAO: Instancia[] = [
  { id: 'pvp-classico', nome: _t('PvP clássico'), versao: '1.8.9', loader: 'forge', descricao: _t('Ligeirinho Client com seus mods Forge de PvP.'), fixa: true, criadaEm: null, modpack: null, icone: 'bloco:obsidiana' },
  { id: 'mais-recente', nome: _t('Mais recente'), versao: '26.3', loader: 'fabric', descricao: _t('A versão nova do jogo, com o Boost de desempenho.'), fixa: true, criadaEm: null, modpack: null, icone: 'bloco:ametista' },
]

export const useInstancias = () => useState<Instancia[]>('instancias', () => PADRAO)

export async function carregarInstancias() {
  if (!noTauri()) return
  useInstancias().value = await invoke<Instancia[]>('instancias_listar')
}

export const versoes = (loader: Loader) => invoke<string[]>('instancias_versoes', { loader })

export async function criarInstancia(nome: string, versao: string, loader: Loader) {
  const i = await invoke<Instancia>('instancias_criar', { nome, versao, loader })
  await carregarInstancias()
  return i
}
/** Loader que a instância terá com o Ligeirinho (vanilla → fabric); null = sem versão do mod para ela. */
export const varianteLigeirinho = (versao: string, loader: Loader) => invoke<Loader | null>('ligeirinho_variante', { versao, loader })
/** Baixa o jar certo, confere o SHA-256, instala as dependências e, se preciso, passa a vanilla para Fabric. */
export async function instalarLigeirinho(id: string) {
  const i = await invoke<Instancia>('instancias_instalar_ligeirinho', { id })
  await carregarInstancias()
  return i
}
export async function renomearInstancia(id: string, nome: string) {
  await invoke<Instancia>('instancias_renomear', { id, nome })
  await carregarInstancias()
}
export async function duplicarInstancia(id: string) {
  const i = await invoke<Instancia>('instancias_duplicar', { id })
  await carregarInstancias()
  return i
}
export async function removerInstancia(id: string) {
  await invoke<void>('instancias_remover', { id })
  await carregarInstancias()
}
export async function definirIcone(id: string, icone: string, imagem?: string) {
  await invoke<Instancia>('instancias_icone', { id, icone, imagem: imagem ?? null })
  await carregarInstancias()
}
/** Perfil de desempenho só desta instância; null volta a seguir as Configurações. */
export async function definirPerfil(id: string, perfil: Perfil | null) {
  await invoke<Instancia>('instancias_perfil', { id, perfil })
  await carregarInstancias()
}
export const abrirPastaInstancia = (id: string) => invoke<void>('instancias_abrir_pasta', { id })
/** Atalho na área de trabalho que abre o launcher já jogando esta instância. Devolve o caminho. */
export const criarAtalho = (id: string) => invoke<string>('instancias_atalho', { id })

export const buscarModpacks = (termo: string, ordem: string, offset: number, quantidade = 25) =>
  invoke<Pagina>('modpack_buscar', { termo, ordem, offset, quantidade })
export async function instalarModpack(projeto: string) {
  const i = await invoke<Instancia>('modpack_instalar', { projeto })
  await carregarInstancias()
  return i
}
export async function importarModpack(caminho: string) {
  const i = await invoke<Instancia>('modpack_importar', { caminho })
  await carregarInstancias()
  return i
}
/** Abre a janela do sistema para escolher um .mrpack. `null` se o jogador cancelar. */
export const escolherModpack = () => invoke<string | null>('modpack_escolher')
export const exportarModpack = (id: string) => invoke<string>('modpack_exportar', { id })
