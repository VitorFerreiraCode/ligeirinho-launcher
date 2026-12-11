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
export const pingServidor = async (endereco: string) => {
  const st = await invoke<Status>('servidores_ping', { endereco })
  guardarIcone(endereco, st.icone)
  return st
}
export const adicionarServidor = (nome: string, endereco: string) => invoke<Servidor>('servidores_adicionar', { nome, endereco })
export const editarServidor = (endereco: string, nome: string, novoEndereco: string) => invoke<Servidor>('servidores_editar', { endereco, nome, novoEndereco })
export const moverServidor = (endereco: string, delta: number) => invoke<void>('servidores_mover', { endereco, delta })
export const removerServidor =(endereco: string) => invoke<void>('servidores_remover', { endereco })

/** Só o host: a porta nunca aparece na interface (continua no endereço usado para conectar). */
export function hostDe(endereco: string): string {
  const e = endereco.trim()
  if (e.startsWith('[')) return e.slice(0, e.indexOf(']') + 1) || e
  const i = e.lastIndexOf(':')
  return i > 0 && e.indexOf(':') === i ? e.slice(0, i) : e
}

const CHAVE_ICONES = 'ligeirinho.iconesServidores'
function lerIcones(): Record<string, string> {
  try { return JSON.parse(localStorage.getItem(CHAVE_ICONES) ?? '{}') } catch { return {} }
}
/** Favicon guardado do último ping, para a logo aparecer mesmo offline. */
export const iconeGuardado = (endereco: string): string | null => lerIcones()[endereco.toLowerCase()] ?? null
export function guardarIcone(endereco: string, icone: string | null) {
  if (!icone) return
  try {
    const m = lerIcones()
    m[endereco.toLowerCase()] = icone
    localStorage.setItem(CHAVE_ICONES, JSON.stringify(m))
  } catch { /* sem armazenamento: só não guarda */ }
}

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
