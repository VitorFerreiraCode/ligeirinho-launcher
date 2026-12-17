// Ligeirinho Client (mod da instância PvP) e atualização do próprio launcher, alimentados por app/plugins/client.client.ts.
import { invoke } from '@tauri-apps/api/core'

export type EstadoClient =
  | { fase: 'verificando' }
  | { fase: 'baixando'; feitos: number; total: number | null }
  | { fase: 'pronto'; versao: string; offline: boolean; servidorFora?: boolean; atualizou: boolean }
  | { fase: 'erro'; mensagem: string }

export const useClient = () => useState<EstadoClient | null>('client', () => null)

export interface Atualizacao {
  versao: string
  notas: string | null
}

/** Preenchida quando a API não aceita mais esta versão do launcher. */
export const useVersaoMinima = () => useState<{ minima: string; mensagem: string } | null>('versao-minima', () => null)

export const useAtualizacao = () =>
  useState<{
    disponivel: Atualizacao | null
    baixando: boolean
    feitos: number
    total: number | null
    erro: string
    /** Segundos até atualizar sozinho; null sem contagem (jogo aberto, adiada ou nada novo). */
    contagem: number | null
    /** "Mais tarde": fica para a próxima vez que o launcher abrir. */
    adiada: boolean
  }>('atualizacao', () => ({ disponivel: null, baixando: false, feitos: 0, total: null, erro: '', contagem: null, adiada: false }))

export function textoClient(e: EstadoClient | null): string {
  if (!e) return t('Conferindo o Ligeirinho Client…')
  switch (e.fase) {
    case 'verificando':
      return t('Conferindo o Ligeirinho Client…')
    case 'baixando':
      return e.total ? t('Baixando o Ligeirinho Client… {pct}%', { pct: Math.round((e.feitos / e.total) * 100) }) : t('Baixando o Ligeirinho Client…')
    case 'pronto':
      if (!e.offline) return t('Ligeirinho Client {versao} · atualizado', { versao: e.versao })
      return e.servidorFora
        ? t('Ligeirinho Client {versao} · servidor de downloads fora do ar, usando a última versão baixada', { versao: e.versao })
        : t('Ligeirinho Client {versao} · sem internet, usando a última versão baixada', { versao: e.versao })
    case 'erro':
      return e.mensagem
  }
}

export async function verificarClient() {
  try {
    await invoke('client_verificar')
  } catch {
    // O erro chega pelo evento client-estado.
  }
}

export async function instalarAtualizacao() {
  const a = useAtualizacao()
  pararContagem()
  a.value.baixando = true
  a.value.erro = ''
  try {
    // Instalou, o launcher reabre; voltar daqui quer dizer que não havia nada para baixar.
    await invoke('atualizacao_instalar')
    a.value.baixando = false
  } catch (e) {
    a.value.erro = String(e)
    a.value.baixando = false
  }
}

// --- Atualização automática ---------------------------------------------------------
// Achou versão nova: com o jogo fechado, conta 15 s e atualiza sozinho (baixa, instala e reabre).
// Com o jogo aberto, espera ele fechar. "Mais tarde" deixa para a próxima abertura.
const ESPERA_S = 15
let relogio: ReturnType<typeof setInterval> | undefined

function pararContagem() {
  clearInterval(relogio)
  relogio = undefined
  useAtualizacao().value.contagem = null
}

/** Começa a contagem se der (versão nova, jogo fechado, não adiada). Chamado ao achar e quando o jogo fecha. */
export function agendarAtualizacao(jogoAberto: boolean) {
  const a = useAtualizacao()
  if (!a.value.disponivel || a.value.adiada || a.value.baixando || relogio) return
  if (jogoAberto) return
  a.value.contagem = ESPERA_S
  relogio = setInterval(() => {
    if (a.value.contagem === null) return pararContagem()
    a.value.contagem -= 1
    if (a.value.contagem <= 0) void instalarAtualizacao()
  }, 1000)
}

export function adiarAtualizacao() {
  pararContagem()
  useAtualizacao().value.adiada = true
}
