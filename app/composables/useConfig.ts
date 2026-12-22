// Configurações gerais (`<dados>/config.json`, crates/core/src/config.rs).
import { invoke } from '@tauri-apps/api/core'
import { _t } from '~/composables/useIdioma'

export interface VinculoDiscord {
  id: string
  usuario: string
  nomeExibicao: string
  avatarUrl: string | null
  vinculadoEm: string
}

/** Perfil de desempenho (crates/core/src/desempenho.rs). */
export type Perfil = 'leve' | 'equilibrado' | 'maximo'

export const PERFIS: { id: Perfil; rotulo: string; detalhe: string }[] = [
  { id: 'leve', rotulo: _t('Perfil Leve'), detalhe: _t('Usa menos memória e deixa metade dos núcleos livre na limpeza de memória. Para PCs fracos ou para jogar com outros programas abertos.') },
  { id: 'equilibrado', rotulo: _t('Equilibrado'), detalhe: _t('O melhor para a maioria: memória pela RAM do PC, pela versão do jogo e pelos mods.') },
  { id: 'maximo', rotulo: _t('Máximo'), detalhe: _t('Usa até metade da RAM e o coletor mais moderno do Java quando o PC aguenta. Para modpacks grandes.') },
]

export interface Config {
  memoriaMb: number | null
  /** Memória inicial (-Xms) de todas as instâncias; null = automática. */
  memoriaMinMb: number | null
  /** Java próprio por versão do Java ("8", "17", "21", "25"): caminho do executável. */
  javas: Record<string, string>
  perfil: Perfil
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
  /** Memória automática de cada perfil, numa versão nova do jogo e sem mods. */
  memoriaPorPerfil: Record<Perfil, number>
}

export const lerConfig = () => invoke<ConfigTela>('config_ler')
/** Grava e devolve a config corrigida pelo núcleo. */
export const gravarConfig = (config: Config) => invoke<Config>('config_gravar', { config })
