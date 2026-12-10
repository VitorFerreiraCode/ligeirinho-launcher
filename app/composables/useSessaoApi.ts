// Conta do Ligeirinho em até 2 computadores, um ativo por vez (decisão 0024).
// O núcleo guarda o bloqueio; aqui só lê, mostra e pede "usar neste computador".
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

export interface ComputadorResumo { id: string; nome: string; vistoEm?: string | null }
export type BloqueioSessao = { tipo: 'outroComputador' } | { tipo: 'limite'; dispositivos: ComputadorResumo[] }
export interface Computador extends ComputadorResumo { desde?: string | null; este: boolean }

export const useBloqueioSessao = () => useState<BloqueioSessao | null>('bloqueio-sessao', () => null)

export async function lerBloqueio() {
  if (!noTauri()) return
  useBloqueioSessao().value = await invoke<BloqueioSessao | null>('sessao_api_estado').catch(() => null)
}

/** Entra de novo aqui; com `substituir`, desconecta aquele computador antes. */
export async function usarAqui(substituir?: string) {
  try {
    await invoke('sessao_api_usar_aqui', { substituir: substituir ?? null })
  } finally {
    await lerBloqueio()
  }
}

export const listarComputadores = () => invoke<{ limite: number; dispositivos: Computador[] }>('dispositivos_listar')
export const desconectarComputador = (id: string) => invoke('dispositivos_desconectar', { id })
