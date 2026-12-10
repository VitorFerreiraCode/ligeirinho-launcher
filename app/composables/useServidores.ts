// Servidores: destaques do Ligeirinho + os salvos pelo jogador, com ping pelo protocolo do jogo.
import { invoke } from '@tauri-apps/api/core'
import type { Instancia } from '~/composables/useInstancias'

export interface Servidor { nome: string; endereco: string; versao: string | null; destaque: boolean }
export interface Status { online: number; max: number; versao: string; motd: string; latenciaMs: number; icone: string | null }
/** Resultado do ping de cada endereço: status, erro, ou `undefined` enquanto mede. */
export type Medicao = { status: Status } | { erro: string }

export interface Ultimo { endereco: string; instancia: string; em: string }
export const ultimoServidor = () => invoke<Ultimo | null>('servidores_ultimo')
export const listarServidores = () => invoke<Servidor[]>('servidores_listar')
export const pingServidor = (endereco: string) => invoke<Status>('servidores_ping', { endereco })
export const adicionarServidor = (nome: string, endereco: string) => invoke<Servidor>('servidores_adicionar', { nome, endereco })
export const removerServidor = (endereco: string) => invoke<void>('servidores_remover', { endereco })

/** Bom (verde) até 80 ms, médio até 150, ruim acima. */
export const nivelPing = (ms: number) => (ms <= 80 ? 'bom' : ms <= 150 ? 'medio' : 'ruim')

/**
 * Instância sugerida para o servidor: a 1.8.9 (PvP clássico) para servidores 1.8,
 * senão a mais recente. O jogador pode trocar na tela.
 */
export function instanciaPara(s: Servidor, instancias: Instancia[]): string {
  const alvo = s.versao ?? ''
  const exata = instancias.find((i) => i.versao === alvo)
  if (exata) return exata.id
  return alvo.startsWith('1.8') ? 'pvp-classico' : 'mais-recente'
}
