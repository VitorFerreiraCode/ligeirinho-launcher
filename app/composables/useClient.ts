// Ligeirinho Client (mod da instância PvP) e atualização do próprio launcher, alimentados por app/plugins/client.client.ts.
import { invoke } from '@tauri-apps/api/core'

export type EstadoClient =
  | { fase: 'verificando' }
  | { fase: 'baixando'; feitos: number; total: number | null }
  | { fase: 'pronto'; versao: string; offline: boolean; atualizou: boolean }
  | { fase: 'erro'; mensagem: string }

export const useClient = () => useState<EstadoClient | null>('client', () => null)

export interface Atualizacao {
  versao: string
  notas: string | null
}

export const useAtualizacao = () =>
  useState<{ disponivel: Atualizacao | null; baixando: boolean; feitos: number; total: number | null; erro: string }>('atualizacao', () => ({
    disponivel: null,
    baixando: false,
    feitos: 0,
    total: null,
    erro: '',
  }))

export function textoClient(e: EstadoClient | null): string {
  if (!e) return 'Conferindo o Ligeirinho Client…'
  switch (e.fase) {
    case 'verificando':
      return 'Conferindo o Ligeirinho Client…'
    case 'baixando':
      return e.total ? `Baixando o Ligeirinho Client… ${Math.round((e.feitos / e.total) * 100)}%` : 'Baixando o Ligeirinho Client…'
    case 'pronto':
      return e.offline ? `Ligeirinho Client ${e.versao} · sem internet, usando a última versão baixada` : `Ligeirinho Client ${e.versao} · atualizado`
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
  a.value.baixando = true
  a.value.erro = ''
  try {
    await invoke('atualizacao_instalar')
  } catch (e) {
    a.value.erro = String(e)
    a.value.baixando = false
  }
}
