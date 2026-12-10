// Estado do jogo compartilhado entre as telas, alimentado pelos eventos do núcleo (plugins/jogo.client.ts).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from './useNucleo'

export type Fase = 'parado' | 'preparando' | 'rodando' | 'falhou'
export type EtapaPreparo = 'versao' | 'bibliotecas' | 'assets' | 'java' | 'iniciando'

export interface EstadoJogo {
  fase: Fase
  instancia: string | null
  etapa: EtapaPreparo | null
  feitos: number
  total: number
  mensagem: string
  log: string[]
  /** Último fechamento com erro (some ao jogar de novo). */
  crash: { instancia: string; crash: Crash } | null
}

export interface Crash {
  resumo: string
  arquivo: string
  codigo: number | null
}

/** Relatório anônimo do crash para o Ligeirinho (botão, quando o envio automático está desligado). */
export const enviarCrash = (instancia: string, crash: Crash) => invoke<void>('crash_enviar', { instancia, crash })

export const LIMITE_LOG = 1000

export const useJogo = () =>
  useState<EstadoJogo>('jogo', () => ({ fase: 'parado', instancia: null, etapa: null, feitos: 0, total: 0, mensagem: '', log: [], crash: null }))

// Faixa de cada etapa na barra de progresso (os assets são a maior parte do download).
const FAIXAS: Record<EtapaPreparo, [number, number]> = {
  versao: [0, 3],
  bibliotecas: [3, 25],
  assets: [25, 80],
  java: [80, 98],
  iniciando: [98, 100],
}

export function porcentagem(e: EstadoJogo): number {
  if (!e.etapa) return 0
  const [ini, fim] = FAIXAS[e.etapa]
  const parte = e.total > 0 ? e.feitos / e.total : 1
  return Math.round(ini + (fim - ini) * parte)
}

const NOMES: Record<EtapaPreparo, string> = {
  versao: 'Preparando a versão',
  bibliotecas: 'Baixando bibliotecas',
  assets: 'Baixando sons e texturas',
  java: 'Instalando o Java',
  iniciando: 'Abrindo o jogo',
}

export function textoEtapa(e: EstadoJogo): string {
  if (!e.etapa) return ''
  const conta = e.total > 0 ? ` · ${e.feitos.toLocaleString('pt-BR')} de ${e.total.toLocaleString('pt-BR')}` : ''
  return NOMES[e.etapa] + conta
}

export async function jogar(instancia: string) {
  const estado = useJogo()
  if (!noTauri()) return
  estado.value = { ...estado.value, fase: 'preparando', instancia, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
  try {
    await invoke('jogar', { id: instancia })
  } catch (e) {
    estado.value = { ...estado.value, fase: 'falhou', mensagem: String(e) }
  }
}

export async function fecharJogo() {
  if (noTauri()) await invoke('fechar_jogo')
}
