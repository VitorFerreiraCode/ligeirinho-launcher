// Cosméticos (Fase 5). O núcleo fala com o backend (login, catálogo, equipar); o webview só
// busca os modelos e texturas pelas URLs do catálogo.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { carregarImagem, carregarModelo, esquecerArquivo, miniatura } from '~/lib/boneco'

export type TipoCosmetico = 'capa' | 'asas' | 'cabeca' | 'aura' | 'pet' | 'insignia'

export interface ItemCatalogo {
  id: string
  tipo: TipoCosmetico
  nome: string
  /** Nulo nas insígnias, que só têm imagem. */
  modelo: string | null
  textura: string | null
  /** O que libera o item (`premium`, `tester`, `selo:<id>`…); nulo = todo jogador. */
  requer?: string | null
  evento?: string | null
  /** Período em ISO 8601 com fuso; nulo = sem limite. */
  disponivelDe?: string | null
  disponivelAte?: string | null
}

/** Nome de cada evento na tela (a traduzir). */
export const EVENTOS: Record<string, string> = { 'natal-2026': _t('Natal 2026') }

/** Se o item está no período dele. Data ilegível não esconde o item: a API é quem decide. */
export const noPeriodo = (i: ItemCatalogo, agora = Date.now()) =>
  !(i.disponivelDe && agora < Date.parse(i.disponivelDe)) && !(i.disponivelAte && agora > Date.parse(i.disponivelAte))

const LIBERA:Record<string, string> = {
  tester: _t('Tester ou maior'),
  participante: _t('Quem jogou no beta'),
  vitalicia: _t('Premium vitalício'),
  nunca: _t('Em breve'),
  'selo:cacador': _t('Conquista: Caçador de bugs'),
  'selo:tester_ouro': _t('Conquista: Tester de ouro'),
}

/** O que libera o item (texto a traduzir), para mostrar ao lado do cadeado. */
export const oQueLibera = (i: ItemCatalogo) =>
  LIBERA[i.requer ?? ''] ?? (i.requer?.startsWith('selo:') ? _t('Conquista') : _t('Premium'))

export type Equipados = Record<TipoCosmetico, string | null>

export interface Eu {
  uuid: string
  nome: string
  itens: string[]
  equipados: Equipados
}

export const TIPOS: { tipo: TipoCosmetico; rotulo: string; singular: string }[] = [
  { tipo: 'capa', rotulo: _t('Capas'), singular: _t('Capa') },
  { tipo: 'asas', rotulo: _t('Asas'), singular: _t('Asas') },
  { tipo: 'cabeca', rotulo: _t('Cabeça'), singular: _t('Cabeça') },
  { tipo: 'aura', rotulo: _t('Auras'), singular: _t('Aura') },
  { tipo: 'pet', rotulo: _t('Pets'), singular: _t('Pet') },
  { tipo: 'insignia', rotulo: _t('Insígnias'), singular: _t('Insígnia') },
]

/** A insígnia de quem tirou a sua: a API volta para ela, então não há o que remover. */
export const INSIGNIA_PADRAO = 'insignia-gato'

interface EstadoCosmeticos {
  itens: ItemCatalogo[]
  eu: Eu | null
  /** Data URL por id de item. */
  miniaturas: Record<string, string>
  carregando: boolean
  carregado: boolean
  erro: string
}

const vazio = (): Equipados => ({ capa: null, asas: null, cabeca: null, aura: null, pet: null, insignia: null })

export const useCosmeticos = () =>
  useState<EstadoCosmeticos>('cosmeticos', () => ({ itens: [], eu: null, miniaturas: {}, carregando: false, carregado: false, erro: '' }))

export const equipadosDe = (e: EstadoCosmeticos): Equipados => e.eu?.equipados ?? vazio()

interface Catalogo { versao: number; itens: ItemCatalogo[] }

/** O que ficou no disco da última vez; as miniaturas são data URLs por id de item. */
interface Salvos { catalogo: Catalogo | null; eu: Eu | null; miniaturas: Record<string, string> }

/** Cresce a cada carga: a resposta de uma carga antiga (outra conta) não vale mais. */
let rodada = 0

function definirItens(e: EstadoCosmeticos, itens: ItemCatalogo[]) {
  if (JSON.stringify(e.itens) === JSON.stringify(itens)) return
  // Arquivo com outro endereço é outro desenho.
  const antes = new Map(e.itens.map((i) => [i.id, i]))
  for (const i of itens) {
    const a = antes.get(i.id)
    if (a && (a.modelo !== i.modelo || a.textura !== i.textura)) delete e.miniaturas[i.id]
  }
  e.itens = itens
}

/** Busca o catálogo na API e, sem segurar a tela, confere se algum modelo ou textura mudou. */
async function atualizarCatalogo() {
  const e = useCosmeticos()
  definirItens(e.value, (await invoke<Catalogo>('cosmeticos_catalogo')).itens)
  void invoke<string[]>('cosmeticos_conferir').then((urls) => {
    if (!urls.length) return
    const mudou = new Set(urls)
    urls.forEach(esquecerArquivo)
    for (const i of e.value.itens) {
      if (mudou.has(i.modelo ?? '') || mudou.has(i.textura ?? '')) delete e.value.miniaturas[i.id]
    }
  }).catch(() => {})
}

/**
 * Catálogo e o que o jogador tem: primeiro o que está no disco, depois o da API. O catálogo é
 * público; `eu` exige login no backend.
 */
export async function carregarCosmeticos() {
  if (!noTauri()) return
  const e = useCosmeticos()
  const minha = ++rodada
  const valendo = () => minha === rodada
  e.value.carregando = true
  e.value.erro = ''
  try {
    const salvos = await invoke<Salvos>('cosmeticos_salvos').catch(() => null)
    if (!valendo()) return
    if (salvos?.catalogo && !e.value.itens.length) e.value.itens = salvos.catalogo.itens
    e.value.miniaturas = { ...salvos?.miniaturas, ...e.value.miniaturas }
    e.value.eu = salvos?.eu ?? null
    e.value.carregado = !!e.value.eu && !!e.value.itens.length

    const antes = e.value.eu
    const [, eu] = await Promise.all([atualizarCatalogo(), invoke<Eu>('cosmeticos_eu')])
    if (!valendo()) return
    // Equipou algo enquanto a resposta vinha: ela já está velha.
    if (e.value.eu === antes) e.value.eu = eu
    e.value.carregado = true
  } catch (err) {
    if (valendo()) e.value.erro = String(err)
  } finally {
    if (valendo()) e.value.carregando = false
  }
}

/** Relê em silêncio o catálogo e o equipado (podem ter mudado no jogo); se falhar, fica o que já estava na tela. */
export async function atualizarCosmeticos() {
  const e = useCosmeticos()
  if (!noTauri() || e.value.carregando) return
  if (!e.value.carregado) return carregarCosmeticos()
  const antes = e.value.eu
  try {
    const [, eu] = await Promise.all([atualizarCatalogo(), invoke<Eu>('cosmeticos_eu')])
    // Equipou algo ou trocou de conta enquanto a resposta vinha: ela já está velha.
    if (e.value.eu === antes) e.value.eu = eu
  } catch {
    // Sem internet ou API dormindo: tenta de novo na próxima vez que a tela abrir.
  }
}

/** Desenha (ou lê) a miniatura do item e guarda no disco para a próxima abertura. */
export async function desenharMiniatura(i: ItemCatalogo) {
  const e = useCosmeticos()
  // Insígnia: a própria imagem é a miniatura.
  if (!i.modelo) {
    if (i.textura) e.value.miniaturas[i.id] = (await carregarImagem(i.textura)).src
    return
  }
  const [modelo, imagem] = await Promise.all([carregarModelo(i.modelo), i.textura ? carregarImagem(i.textura) : null])
  const desenho = miniatura(i.tipo, { modelo, imagem })
  e.value.miniaturas[i.id] = desenho
  void invoke('cosmeticos_guardar_miniatura', { id: i.id, imagem: desenho }).catch(() => {})
}

/** Equipa (ou esvazia, com `id = null`) o slot do tipo. */
export async function equipar(tipo: TipoCosmetico, id: string | null) {
  const e = useCosmeticos()
  const equipados = await invoke<Equipados>('cosmeticos_equipar', { tipo, id })
  if (e.value.eu) e.value.eu = { ...e.value.eu, equipados: { ...vazio(), ...equipados } }
}
