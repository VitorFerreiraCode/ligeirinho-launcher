// Convites para jogar: lista, fila de avisos e as ações (enviar, aceitar, recusar).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { useJogo } from '~/composables/useJogo'
import { salaDoConvite } from '~/lib/salas'

export interface Convite {
  id: string
  uuid: string
  nome: string
  servidor: string
  instancia: string | null
  estado: 'pendente' | 'aceito' | 'recusado' | 'expirado'
  criadoEm: string
  expiraEm: string
}
export interface ListaConvites {
  recebidos: Convite[]
  enviados: Convite[]
}
interface RespostaListar extends ListaConvites {
  servidorAtual: string | null
}
interface RespostaConvite {
  servidor: string
  instancia: string
  noJogo: boolean
  /** Convite para uma sala do Jogar junto: o código para entrar. */
  sala: string | null
}

/** O servidor do convite como aparece na tela (a sala do Jogar junto vira "Sala ABC234"). */
export function textoServidorConvite(servidor: string): string {
  const sala = salaDoConvite(servidor)
  return sala ? t('Sala {codigo}', { codigo: sala }) : servidor
}

export const useConvites = () => useState<ListaConvites | null>('convites', () => null)
export const useServidorAtual = () => useState<string | null>('convites-servidor-atual', () => null)
export const useConvitesNovos = () => useState<Convite[]>('convites-novos', () => [])

export async function carregarConvites() {
  if (!noTauri()) return
  try {
    const r = await invoke<RespostaListar>('convites_listar')
    useConvites().value = { recebidos: r.recebidos, enviados: r.enviados }
    useServidorAtual().value = r.servidorAtual
  } catch {
    // sem login ou sem rede: a tela de amigos já mostra o erro dela
  }
}

export async function convidar(uuid: string) {
  const c = await invoke<Convite>('convites_enviar', { uuid })
  await carregarConvites()
  return c
}

function tirar(id: string) {
  const fila = useConvitesNovos()
  fila.value = fila.value.filter((x) => x.id !== id)
  const l = useConvites()
  if (l.value) l.value = { ...l.value, recebidos: l.value.recebidos.filter((x) => x.id !== id) }
}

export async function responderConvite(c: Convite, aceitar: boolean) {
  const r = await invoke<RespostaConvite | null>('convites_responder', { id: c.id, aceitar })
  tirar(c.id)
  if (r?.sala) {
    // Jogar junto: a tela de amigos procura a sala e mostra o "Entrar".
    await navigateTo({ path: '/amigos', query: { sala: r.sala } })
    return
  }
  if (r && !r.noJogo) {
    const estado = useJogo()
    estado.value = { ...estado.value, fase: 'preparando', instancia: r.instancia, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
    try {
      await invoke('servidores_entrar', { instanciaId: r.instancia, endereco: r.servidor })
    } catch (e) {
      estado.value = { ...estado.value, fase: 'falhou', mensagem: String(e) }
    }
  }
}

/** Tempo que falta para o convite vencer, "m:ss". */
export function tempoRestante(c: Convite, agora = Date.now()): string {
  const s = Math.max(0, Math.ceil((new Date(c.expiraEm).getTime() - agora) / 1000))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}

const ESTADOS: Record<Convite['estado'], string> = {
  pendente: _t('Esperando resposta'),
  aceito: _t('Aceito'),
  recusado: _t('Recusado'),
  expirado: _t('Expirou'),
}
export const textoEstadoConvite = (c: Convite) => t(ESTADOS[c.estado])
