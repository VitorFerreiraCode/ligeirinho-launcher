// Modo tester: o token fica cifrado no núcleo; aqui só o acesso, os testes e os relatos.
import { invoke } from '@tauri-apps/api/core'
import { _t } from '~/composables/useIdioma'
import { noTauri } from '~/composables/useNucleo'

export interface AcessoTester {
  nome: string
  desde?: string | null
}

export type StatusRelato = 'funcionando' | 'com_bug' | 'nao_funciona'

export const OPCOES_RELATO: { id: StatusRelato; rotulo: string; pergunta?: string }[] = [
  { id: 'funcionando', rotulo: _t('Funcionando') },
  { id: 'com_bug', rotulo: _t('Com bug'), pergunta: _t('Qual é o bug?') },
  { id: 'nao_funciona', rotulo: _t('Não funciona'), pergunta: _t('O que está acontecendo?') },
]

export interface ItemDoTeste {
  id: string
  titulo: string
  descricao: string
  pr?: { url?: string | null } | null
  status: string
  meuRelato?: { status: StatusRelato; mensagem: string; em?: string | null } | null
}

export interface Teste {
  id: string
  produto: 'launcher' | 'mod'
  versao: string
  titulo: string
  criadoEm: string | null
  status: string
  downloads: { releaseUrl?: string | null; manifestoUrl?: string | null }
  itens: ItemDoTeste[]
}

/** O que o tester está preenchendo num item. `print` é a imagem em data URL. */
export interface RascunhoItem {
  status: StatusRelato | null
  mensagem: string
  print: string | null
  nomePrint: string
}

export interface RespostaItem {
  itemId: string
  status: StatusRelato
  mensagem: string
  print: string | null
}

/** null = modo tester desligado. */
export const useTester = () => useState<AcessoTester | null>('tester', () => null)

/** Lê o acesso guardado e confere na API (acesso removido desliga sozinho). */
export async function carregarTester() {
  if (!noTauri()) return
  const t = useTester()
  t.value = await invoke<AcessoTester | null>('tester_estado')
  if (t.value) t.value = await invoke<AcessoTester | null>('tester_eu').catch(() => t.value)
}

/** Desliga o acesso antigo (token de antes das contas). */
export async function sairTester() {
  await invoke('tester_sair')
  useTester().value = await invoke<AcessoTester | null>('tester_estado')
}

/** Roda um pedido do tester; se o acesso caiu (401/403), o núcleo desliga o modo e a tela acompanha. */
async function comAcesso<T>(pedido: Promise<T>): Promise<T> {
  try {
    return await pedido
  } catch (e) {
    useTester().value = await invoke<AcessoTester | null>('tester_estado').catch(() => null)
    throw e
  }
}

export const listarTestes = () => comAcesso(invoke<Teste[]>('tester_testes'))

/** Manda as respostas. O núcleo anexa o log, o sistema e as versões (da instância ou da última jogada). */
export const enviarRelato = (id: string, itens: RespostaItem[], instancia: string | null) => comAcesso(invoke<void>('tester_relatar', { id, itens, instancia }))

export const instalarModDeTeste = (instancia: string, manifesto: string) => invoke<unknown>('tester_instalar_mod', { instancia, manifesto })
