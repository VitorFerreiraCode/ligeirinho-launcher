// Contas Microsoft (M4). Os tokens nunca saem do núcleo: o front só vê nome, UUID e skin.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { comLinkLogin } from '~/composables/useLinkLogin'
import { noTauri } from '~/composables/useNucleo'

export interface Conta {
  id: string
  nome: string
  skin: string | null
  ativa: boolean
  adicionadaEm: string
}

export interface CodigoLogin {
  userCode: string
  verificationUri: string
  expiresIn: number
}

export type FaseLogin = 'parado' | 'navegador' | 'codigo'

interface EstadoContas {
  lista: Conta[]
  carregada: boolean
  login: FaseLogin
  codigo: CodigoLogin | null
  erro: string
}

export const useContas = () =>
  useState<EstadoContas>('contas', () => ({ lista: [], carregada: false, login: 'parado', codigo: null, erro: '' }))

export const contaAtiva = (e: EstadoContas) => e.lista.find((c) => c.ativa) ?? null

export async function carregarContas() {
  const e = useContas()
  if (!noTauri()) return
  try {
    e.value.lista = await invoke<Conta[]>('listar_contas')
  } catch (err) {
    e.value.erro = String(err)
  }
  e.value.carregada = true
}

/** Login pelo navegador (padrão) ou por código. Cancelar não conta como erro. */
export async function entrar(modo: 'navegador' | 'codigo') {
  const e = useContas()
  e.value.erro = ''
  e.value.codigo = null
  e.value.login = modo
  const pararDeOuvir = modo === 'codigo'
    ? await listen<CodigoLogin>('login-codigo', ({ payload }) => (e.value.codigo = payload))
    : null
  try {
    await comLinkLogin('microsoft', () => invoke<Conta>(modo === 'navegador' ? 'entrar_navegador' : 'entrar_codigo'))
    await carregarContas()
  } catch (err) {
    const msg = String(err)
    if (msg !== 'Login cancelado.') e.value.erro = msg
  } finally {
    pararDeOuvir?.()
    e.value.login = 'parado'
    e.value.codigo = null
  }
}

export const cancelarLogin = () => invoke('cancelar_login')

export async function ativarConta(id: string) {
  await invoke('ativar_conta', { id })
  await carregarContas()
}

export async function removerConta(id: string) {
  await invoke('remover_conta', { id })
  await carregarContas()
}
