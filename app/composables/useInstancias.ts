// Instâncias: as duas prontas e as criadas pelo jogador. Uma lista só, usada pelo Início,
// pela tela Instâncias e pela tela Mods e conteúdo.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import type { Pagina } from '~/composables/useConteudo'

export type Loader = 'vanilla' | 'fabric' | 'forge'

export interface Instancia {
  id: string
  nome: string
  versao: string
  loader: Loader
  descricao: string
  fixa: boolean
  criadaEm: string | null
  modpack: { projeto: string | null; versao: string; nome: string } | null
  /** `bloco:<id>` (lib/blocos.ts) ou `imagem` (então `iconeDados` traz o PNG em data URL). */
  icone: string
  iconeDados?: string | null
}

export const LOADERS: { id: Loader; rotulo: string; dica: string }[] = [
  { id: 'fabric', rotulo: 'Fabric', dica: 'Mods modernos e o Boost de desempenho. Qualquer versão a partir da 1.14.' },
  { id: 'forge', rotulo: 'Forge', dica: 'Mods antigos: 1.7.10, 1.8.9 e 1.12.2.' },
  { id: 'vanilla', rotulo: 'Vanilla', dica: 'O jogo puro, sem mods. Aceita resource packs.' },
]

export const rotuloLoader = (l: string) => LOADERS.find((x) => x.id === l)?.rotulo ?? l
export const rotuloInstancia = (i: Instancia) => `${i.nome} · ${i.versao} ${rotuloLoader(i.loader)}`

/** As duas prontas, para quando o núcleo não está disponível (navegador). */
const PADRAO: Instancia[] = [
  { id: 'pvp-classico', nome: 'PvP clássico', versao: '1.8.9', loader: 'forge', descricao: 'Ligeirinho Client com seus mods Forge de PvP.', fixa: true, criadaEm: null, modpack: null, icone: 'bloco:obsidiana' },
  { id: 'mais-recente', nome: 'Mais recente', versao: '26.3', loader: 'fabric', descricao: 'A versão nova do jogo, com o Boost de desempenho.', fixa: true, criadaEm: null, modpack: null, icone: 'bloco:ametista' },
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
export const abrirPastaInstancia = (id: string) => invoke<void>('instancias_abrir_pasta', { id })

export const buscarModpacks = (termo: string, ordem: string, offset: number) => invoke<Pagina>('modpack_buscar', { termo, ordem, offset })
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
export const exportarModpack = (id: string) => invoke<string>('modpack_exportar', { id })
