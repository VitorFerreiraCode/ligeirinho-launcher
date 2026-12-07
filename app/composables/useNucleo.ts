// Ponte com o núcleo Rust (comandos Tauri). Fora do Tauri (nuxt dev no navegador) devolve null.
import { invoke } from '@tauri-apps/api/core'

export interface InfoApp {
  versao: string
  pastaDados: string
  sistema: string
  memoriaTotalMb: number
}

export const noTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

export async function infoApp(): Promise<InfoApp | null> {
  if (!noTauri()) return null
  return await invoke<InfoApp>('info_app')
}
