// Configurações gerais (`<dados>/config.json`, crates/core/src/config.rs).
import { invoke } from '@tauri-apps/api/core'

export interface VinculoDiscord {
  id: string
  usuario: string
  nomeExibicao: string
  avatarUrl: string | null
  vinculadoEm: string
}

export interface Config {
  memoriaMb: number | null
  largura: number
  altura: number
  telaCheia: boolean
  jvmExtra: string
  aoJogar: 'manter' | 'minimizar' | 'esconder'
  backupAutomatico: boolean
  discord: boolean
  mostrarServidor: boolean
  bandeja: boolean
  guiaConcluido: boolean
  gpuDedicada: boolean
  relatorioCrash: boolean
  online: boolean
  discordVinculo: VinculoDiscord | null
  discordPerguntado: boolean
  escolhaPrivacidade: { data: string; versaoPolitica: string; online: boolean; mostrarServidor: boolean; relatorioCrash: boolean } | null
}

export interface ConfigTela {
  config: Config
  memoriaTotalMb: number
  memoriaAutomaticaMb: number
}

export const lerConfig = () => invoke<ConfigTela>('config_ler')
/** Grava e devolve a config corrigida pelo núcleo. */
export const gravarConfig = (config: Config) => invoke<Config>('config_gravar', { config })
