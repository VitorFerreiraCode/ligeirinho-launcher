// Amigos e presença (API do Ligeirinho, mesmo login dos cosméticos).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

export interface Amigo {
  uuid: string
  nome: string
  online: boolean
  status: 'launcher' | 'jogando' | null
  instancia: string | null
  servidor: string | null
  desde: string | null
}
export interface PedidoAmizade {
  uuid: string
  nome: string
  em: string
}
export interface ListaAmigos {
  amigos: Amigo[]
  recebidos: PedidoAmizade[]
  enviados: PedidoAmizade[]
}

export const useAmigos = () => useState<ListaAmigos | null>('amigos', () => null)
export const useErroAmigos = () => useState('amigos-erro', () => '')

export async function carregarAmigos() {
  if (!noTauri()) return
  const lista = useAmigos()
  const erro = useErroAmigos()
  try {
    const l = await invoke<ListaAmigos>('amigos_listar')
    l.amigos.sort((a, b) => Number(b.online) - Number(a.online) || a.nome.localeCompare(b.nome))
    lista.value = l
    erro.value = ''
  } catch (e) {
    erro.value = String(e)
  }
}

export function textoAmigo(a: Amigo) {
  if (!a.online) return 'Offline'
  if (a.status === 'jogando') {
    if (a.servidor) return t('Jogando {instancia} · {servidor}', { instancia: a.instancia ?? '', servidor: a.servidor })
    return a.instancia ? t('Jogando {instancia}', { instancia: a.instancia }) : t('Jogando')
  }
  return t('No launcher')
}

