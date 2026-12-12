// Cosméticos (Fase 5). O núcleo fala com o backend (login, catálogo, equipar); o webview só
// busca os modelos e texturas pelas URLs do catálogo.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

export type TipoCosmetico = 'capa' | 'asas' | 'cabeca' | 'aura' | 'pet'

export interface ItemCatalogo {
  id: string
  tipo: TipoCosmetico
  nome: string
  modelo: string
  textura: string | null
}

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
]

interface EstadoCosmeticos {
  itens: ItemCatalogo[]
  eu: Eu | null
  carregando: boolean
  carregado: boolean
  erro: string
}

const vazio = (): Equipados => ({ capa: null, asas: null, cabeca: null, aura: null, pet: null })

export const useCosmeticos = () =>
  useState<EstadoCosmeticos>('cosmeticos', () => ({ itens: [], eu: null, carregando: false, carregado: false, erro: '' }))

export const equipadosDe = (e: EstadoCosmeticos): Equipados => e.eu?.equipados ?? vazio()

/** Catálogo e o que o jogador tem. O catálogo é público; `eu` exige login no backend. */
export async function carregarCosmeticos() {
  const e = useCosmeticos()
  if (!noTauri() || e.value.carregando) return
  e.value.carregando = true
  e.value.erro = ''
  try {
    const catalogo = await invoke<{ versao: number; itens: ItemCatalogo[] }>('cosmeticos_catalogo')
    e.value.itens = catalogo.itens
    e.value.eu = await invoke<Eu>('cosmeticos_eu')
    e.value.carregado = true
  } catch (err) {
    e.value.erro = String(err)
  } finally {
    e.value.carregando = false
  }
}

/** Equipa (ou esvazia, com `id = null`) o slot do tipo. */
export async function equipar(tipo: TipoCosmetico, id: string | null) {
  const e = useCosmeticos()
  const equipados = await invoke<Equipados>('cosmeticos_equipar', { tipo, id })
  if (e.value.eu) e.value.eu = { ...e.value.eu, equipados: { ...vazio(), ...equipados } }
}
