// Jogar junto (Amigos): salas LAN P2P. O núcleo cuida do túnel; aqui ficam os tipos e as chamadas.
import { invoke } from '@tauri-apps/api/core'
import { useJogo } from '~/composables/useJogo'
import type { Compativel, PresencaInstancia } from '~/composables/useAmigos'

export type ViaSala = 'direto' | 'relay'
export type FaseSala = 'conectando' | 'aberta' | 'reconectando' | 'fechada'

export interface InfoConvidado {
  slot: number
  uuid: string
  nome: string
  via: ViaSala | null
  pingMs: number | null
}

export interface EstadoSala {
  anfitriao: boolean
  codigo: string
  fase: FaseSala
  aviso: string | null
  dono: { uuid: string; nome: string } | null
  instancia: PresencaInstancia | null
  mundo: { motd: string; porta: number } | null
  portaManual: number | null
  convidados: InfoConvidado[]
  vagas: number
  via: ViaSala | null
  pingMs: number | null
  endereco: string | null
}

export interface ResumoSala {
  codigo: string
  dono: { uuid: string; nome: string }
  instancia: PresencaInstancia
  convidados: number
  vagas: number
}

export interface OlharSala {
  sala: ResumoSala
  instancias: Compativel[]
  instalar: string | null
}

export const useSala = () => useState<EstadoSala | null>('sala', () => null)

export async function atualizarSala() {
  useSala().value = await invoke<EstadoSala | null>('sala_estado')
}

export async function abrirSala(instanciaId: string, porta: number | null) {
  useSala().value = await invoke<EstadoSala>('sala_abrir', { instanciaId, porta })
}

export const olharSala = (codigo: string) => invoke<OlharSala>('sala_olhar', { codigo })

export async function entrarNaSala(codigo: string) {
  useSala().value = await invoke<EstadoSala>('sala_entrar', { codigo })
}

export async function sairDaSala() {
  await invoke('sala_sair')
  useSala().value = null
}

export const portaDaSala = (porta: number | null) => invoke('sala_porta', { porta })
export const expulsarDaSala = (slot: number) => invoke('sala_expulsar', { slot })
export const convidarParaSala = (uuid: string) => invoke('sala_convidar', { uuid })

/** Abre a instância já entrando na sala; a tela de jogo mostra o progresso. */
export async function jogarNaSala(instanciaId: string) {
  const estado = useJogo()
  estado.value = { ...estado.value, fase: 'preparando', instancia: instanciaId, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
  try {
    await invoke('sala_jogar', { instanciaId })
  } catch (e) {
    estado.value = { ...estado.value, fase: 'falhou', mensagem: String(e) }
    throw e
  }
}

export { codigoValido, normalizarCodigo, salaDoConvite } from '~/lib/salas'
