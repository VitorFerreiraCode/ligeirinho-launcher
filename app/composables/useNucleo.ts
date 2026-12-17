// Ponte com o núcleo Rust (comandos Tauri). Fora do Tauri (nuxt dev no navegador) devolve null.
import { invoke } from '@tauri-apps/api/core'

export interface InfoApp {
  versao: string
  pastaDados: string
  sistema: string
  memoriaTotalMb: number
}

/** Versão para mostrar: "1.0.3-tester.6" vira 1.0.3 com o número do teste à parte. */
export function separarVersao(versao: string): { base: string; teste: string | null } {
  const [base, teste] = versao.split('-tester.')
  return { base: base!, teste: teste ?? null }
}

export const noTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

export async function infoApp(): Promise<InfoApp | null> {
  if (!noTauri()) return null
  return await invoke<InfoApp>('info_app')
}
