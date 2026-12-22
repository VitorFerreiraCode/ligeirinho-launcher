// Estado do jogo compartilhado entre as telas, alimentado pelos eventos do núcleo (plugins/jogo.client.ts).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from './useNucleo'
import type { Diagnostico } from '~/lib/crashDoctor'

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
  memoriaMb?: number | null
  java?: number | null
  /** O que o Crash Doctor achou (qual mod, dependência, memória, Java, driver). */
  diagnostico?: Diagnostico | null
}

/** Relatório anônimo do crash para o suporte. Só pelo botão: nada vai sozinho. */
export const enviarCrash = (instancia: string, crash: Crash) => invoke<void>('crash_enviar', { instancia, crash })

/** Link da página do mod no Modrinth (ou da busca pelo nome), para abrir com `abrirLink`. */
export const paginaDoMod = (instancia: string, arquivo: string) => invoke<string>('crash_pagina_mod', { instancia, arquivo })

/** Fecha o aviso de crash (e avisa o núcleo, para ele não voltar com a janela). */
export function fecharCrash() {
  useJogo().value.crash = null
  if (noTauri()) void invoke('crash_fechar').catch(() => {})
}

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
  versao: _t('Preparando a versão'),
  bibliotecas: _t('Baixando bibliotecas'),
  assets: _t('Baixando sons e texturas'),
  java: _t('Instalando o Java'),
  iniciando: _t('Abrindo o jogo'),
}

export function textoEtapa(e: EstadoJogo): string {
  if (!e.etapa) return ''
  const nome = t(NOMES[e.etapa])
  if (e.total <= 0) return nome
  return t('{etapa} · {feitos} de {total}', { etapa: nome, feitos: e.feitos.toLocaleString(localidade()), total: e.total.toLocaleString(localidade()) })
}

/** Abre a instância; com `servidor` ("host" ou "host:porta"), entra direto nele. */
export async function jogar(instancia: string, servidor?: string) {
  const estado = useJogo()
  if (!noTauri()) return
  estado.value = { ...estado.value, fase: 'preparando', instancia, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
  try {
    await invoke('jogar', { id: instancia, servidor: servidor ?? null })
  } catch (e) {
    estado.value = { ...estado.value, fase: 'falhou', mensagem: String(e) }
  }
}

export async function fecharJogo() {
  if (noTauri()) await invoke('fechar_jogo')
}
