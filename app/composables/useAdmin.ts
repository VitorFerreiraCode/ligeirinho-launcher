// Painel de admin: a sessão fica cifrada no núcleo; aqui só o nome e os dados das telas.
import { invoke } from '@tauri-apps/api/core'
import { haQuanto } from '~/composables/useInstancias'
import { _t, t } from '~/composables/useIdioma'
import { noTauri } from '~/composables/useNucleo'

export type NivelAdmin = 'owner' | 'admin' | 'dev'
export interface AcessoAdmin { nome: string; expiraEm: string | null; nivel: NivelAdmin }
export const NOMES_NIVEL: Record<NivelAdmin, string> = { owner: _t('Owner'), admin: _t('Admin'), dev: _t('Dev') }

export interface Metricas {
  jogadoresPorDia: { dia: string; total: number }[]
  versoes: { versao: string; contas: number }[]
  crashesPorVersao: { versao: string; total: number }[]
  keysAtivadas: { dia: string; tipo: string; total: number }[]
  bugs: { novos: number; confirmados: number; resolvidos: number }
  relatos: { total: number; uteis: number }
}

export interface MembroDiscord {
  id: string
  nome: string
  apelido: string | null
  avatarUrl: string | null
  tester: boolean
  temKeyAtiva: boolean
}

export type TipoKey = 'tester' | 'dev' | 'admin' | 'owner' | 'premium_beta' | 'premium_vitalicio'

/** Tipos de key. `soOwner`: só o owner cria e revoga. `perde`: o que some quando a key é revogada. */
export const TIPOS_KEY: { tipo: TipoKey; nome: string; texto: string; perde: string; soOwner?: boolean }[] = [
  { tipo: 'tester', nome: _t('Tester'), texto: _t('Abre a aba Testes e as versões de teste.'), perde: _t('o acesso de tester: a aba Testes, as versões de teste e o selo') },
  { tipo: 'premium_beta', nome: _t('Premium Beta'), texto: _t('Premium até a data de validade.'), perde: _t('o Premium e o selo Beta') },
  { tipo: 'premium_vitalicio', nome: _t('Premium Vitalício'), texto: _t('Premium para sempre.'), perde: _t('o Premium Vitalício e o selo') },
  { tipo: 'dev', nome: _t('Dev'), texto: _t('Aprova itens de teste no painel.'), perde: _t('o acesso de dev ao painel e o selo') },
  { tipo: 'admin', nome: _t('Admin'), texto: _t('Painel completo: keys, contas e publicação.'), perde: _t('o acesso de admin ao painel e o selo'), soOwner: true },
  { tipo: 'owner', nome: _t('Owner'), texto: _t('Tudo, inclusive criar admins e owners.'), perde: _t('o acesso de owner ao painel e o selo'), soOwner: true },
]
export const tipoKey = (tipo: string) => TIPOS_KEY.find((x) => x.tipo === tipo)

/** Só aparece na resposta da criação. */
export interface KeyNova { id: string; key: string; tipo: string }

/** `gerenciavel`: false = o cargo está acima do cargo do bot, que não consegue dá-lo. */
export interface CargoDiscord { id: string; nome: string; cor: string | number | null; gerenciavel: boolean }
export type CargosDiscord = Partial<Record<'owner' | 'admin' | 'dev' | 'premium' | 'beta' | 'tester', string>>

export interface ContaAdmin {
  uuid: string
  nome: string
  cargos: string[]
  premium: { ativo: boolean; vitalicio: boolean; ate: string | null }
  selos: string[]
  primeiroLoginEm: string | null
  discordId: string | null
}

export interface FichaConta {
  uuid: string
  nome: string
  nivel: string
  selos: string[]
  premium: ContaAdmin['premium']
  discordId: string | null
  primeiroLoginEm: string | null
  ultimoAcesso: string | null
  keys: { tipo: string; resgatadaEm: string | null; expiraEm: string | null; revogada: boolean }[]
  dispositivos: { id: string; nome: string; so: string; ultimoUso: string | null; ativo: boolean }[]
  /** `ate` null = sem prazo. */
  suspensa: { motivo: string; ate: string | null } | null
  bugs: number
  relatosUteis: number
}

export interface KeyAdmin {
  id: string
  tipo: string
  nota: string
  criadaEm: string | null
  expiraEm: string | null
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
  /** Só em testes antigos, de antes dos itens. */
  vereditos: { tester: string; status: string; mensagem: string; em: string | null }[]
  itens: ItemAdmin[]
}

export interface ItemAdmin {
  id: string
  titulo: string
  descricao: string
  pr: { repo: string; numero: number | null; url: string; branch: string } | null
  status: 'em_teste' | 'aprovado' | 'reprovado'
  resumo: { funcionando: number; comBug: number; naoFunciona: number }
  relatos: RelatoTeste[]
}

/** Dados soltos da API: texto ou objeto com um valor por campo. */
export type Detalhes = string | Record<string, string | number | null> | null

export interface BugAdmin {
  id: string
  titulo: string
  descricao: string
  onde: string
  conta: { nome: string; uuid: string | null; discordId: string | null } | null
  versoes: Detalhes
  sistema: Detalhes
  printUrl: string | null
  logUrl: string | null
  status: string
  util: boolean
  em: string | null
}

export interface RelatoTeste {
  /** null = a API não mandou: não dá para marcar como útil. */
  id: string | null
  util: boolean
  tester: string
  status: 'funcionando' | 'com_bug' | 'nao_funciona'
  mensagem: string
  printUrl: string | null
  logUrl: string | null
  sistema: string | Record<string, string | null> | null
  em: string | null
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
    if (!guardado && admin.value) motivo.value = String(e)
    // O nível pode ter mudado: o núcleo confere a sessão quando a API recusa um pedido.
    if (admin.value) admin.value = guardado
    throw e
  }
}

/** Lê a sessão guardada e confere na API (sem internet, segue com a guardada). */
export async function carregarAdmin() {
  if (!noTauri()) return
  const admin = useAdmin()
  admin.value = await invoke<AcessoAdmin | null>('admin_estado')
  if (admin.value) await conferirNivel().catch(() => {})
}

/** Nome e nível atuais, direto da API. */
async function conferirNivel() {
  const admin = useAdmin()
  const eu = await chamarAdmin<AcessoAdmin>('admin_eu')
  if (admin.value) admin.value = eu
}

export async function entrarAdmin() {
  const admin = useAdmin()
  const motivo = useMotivoAdmin()
  motivo.value = ''
  admin.value = await invoke<AcessoAdmin>('admin_entrar')
  await conferirNivel()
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

/** Uma ação por vez, com o erro para mostrar no diálogo. */
export function useAcaoAdmin() {
  const ocupado = ref(false)
  const erro = ref('')
  async function agir(acao: () => Promise<void>) {
    if (ocupado.value) return
    ocupado.value = true
    erro.value = ''
    try {
      await acao()
    } catch (e) {
      erro.value = String(e)
    } finally {
      ocupado.value = false
    }
  }
  return { ocupado, erro, agir }
}

/** Busca enquanto digita, com uma pausa curta entre os pedidos. */
export function useBuscaAdmin<T>(fontes: Ref<unknown>[], ativa: () => boolean, buscar: () => Promise<T>) {
  const carga = useCargaAdmin(buscar)
  let espera: ReturnType<typeof setTimeout> | undefined
  watch(fontes, () => {
    clearTimeout(espera)
    carga.limpar()
    if (!ativa()) return
    carga.carregando.value = true
    espera = setTimeout(() => void carga.carregar(), 350)
  })
  onBeforeUnmount(() => clearTimeout(espera))
  return carga
}

/** "01/01/2027", ou "—" sem data válida. */
export const diaAdmin = (iso: string | null | undefined) => (iso && !Number.isNaN(Date.parse(iso)) ? new Date(iso).toLocaleDateString(localidade()) : '—')

/** "Vitalício", "Até 01/01/2027", "Ativo" ou "—". */
export function premiumAdmin(p: ContaAdmin['premium']) {
  if (!p.ativo) return '—'
  if (p.vitalicio) return t('Vitalício')
  return p.ate ? t('Até {data}', { data: diaAdmin(p.ate) }) : t('Ativo')
}

/** "há 5 min", ou "—" sem data válida. */
export const quandoAdmin = (iso: string | null | undefined) => (iso && !Number.isNaN(Date.parse(iso)) ? haQuanto(iso) : '—')
