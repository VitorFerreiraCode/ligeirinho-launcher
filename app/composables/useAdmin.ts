// Painel de admin: a sessão fica cifrada no núcleo; aqui só o nome e os dados das telas.
import { invoke } from '@tauri-apps/api/core'
import { haQuanto } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'

export interface AcessoAdmin { nome: string; expiraEm: string | null }

export interface MembroDiscord {
  id: string
  nome: string
  apelido: string | null
  avatarUrl: string | null
  tester: boolean
  temKeyAtiva: boolean
}

export interface KeyTester {
  id: string
  nota: string
  criadaEm: string | null
  revogada: boolean
  convidado: { nome: string; discordId: string | null } | null
  resgatadaEm: string | null
  resgatadaPor: { nome: string; uuid: string | null; discordId: string | null } | null
  ultimoAcesso: string | null
}

export interface UsuarioOnline {
  nome: string
  uuid: string
  estado: string
  versaoMinecraft: string | null
  loader: string | null
  ligeirinho: string | boolean | null
  servidor: string | null
  desde: string | null
}
export interface Online { launcherAberto: number; jogando: number; usuarios: UsuarioOnline[] }

export interface TesteAdmin {
  id: string
  produto: string
  versao: string
  titulo: string
  status: string
  criadoEm: string | null
  aprovadas: number
  bugadas: number
  /** null = o aviso ainda não foi mandado no canal de testes. */
  avisadoEm: string | null
  vereditos: { tester: string; status: string; mensagem: string; em: string | null }[]
}

export interface ItemFila { id: string; tipo: string; tentativas: number; ultimoErro: string | null; criadoEm: string | null }

/** null = fora do painel. */
export const useAdmin = () => useState<AcessoAdmin | null>('admin', () => null)
/** Por que a sessão caiu (401/403), para mostrar em Configurações › Administração. */
export const useMotivoAdmin = () => useState<string>('admin-motivo', () => '')

/** Pedido do painel. Se a API recusou a sessão, o núcleo já a apagou: sai do painel com o motivo. */
export async function chamarAdmin<T>(comando: string, args?: Record<string, unknown>): Promise<T> {
  const admin = useAdmin()
  const motivo = useMotivoAdmin()
  try {
    return await invoke<T>(comando, args)
  } catch (e) {
    const guardado = await invoke<AcessoAdmin | null>('admin_estado').catch(() => admin.value)
    if (!guardado && admin.value) {
      motivo.value = String(e)
      admin.value = null
    }
    throw e
  }
}

/** Lê a sessão guardada e confere na API (sem internet, segue com a guardada). */
export async function carregarAdmin() {
  if (!noTauri()) return
  const admin = useAdmin()
  admin.value = await invoke<AcessoAdmin | null>('admin_estado')
  if (admin.value) await chamarAdmin('admin_eu').catch(() => {})
}

export async function entrarAdmin() {
  const admin = useAdmin()
  const motivo = useMotivoAdmin()
  motivo.value = ''
  admin.value = await invoke<AcessoAdmin>('admin_entrar')
}

export async function sairAdmin() {
  const admin = useAdmin()
  await invoke('admin_sair')
  admin.value = null
}

/** Dados de uma aba com carregando e erro. Respostas atrasadas de um pedido antigo são descartadas. */
export function useCargaAdmin<T>(buscar: () => Promise<T>) {
  const dados = shallowRef<T | null>(null)
  const carregando = ref(false)
  const erro = ref('')
  let vez = 0
  async function carregar() {
    const minha = ++vez
    carregando.value = true
    erro.value = ''
    try {
      const r = await buscar()
      if (minha === vez) dados.value = r
    } catch (e) {
      if (minha === vez) erro.value = String(e)
    } finally {
      if (minha === vez) carregando.value = false
    }
  }
  function limpar() {
    vez++
    dados.value = null
    carregando.value = false
    erro.value = ''
  }
  return { dados, carregando, erro, carregar, limpar }
}

/** "há 5 min", ou "—" sem data válida. */
export const quandoAdmin = (iso: string | null | undefined) => (iso && !Number.isNaN(Date.parse(iso)) ? haQuanto(iso) : '—')
