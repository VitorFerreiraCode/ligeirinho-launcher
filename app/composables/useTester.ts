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

/** Explicação do botão "Não entendi". Parte vazia não aparece. */
export interface DetalhesItem {
  feito: string
  objetivo: string
  oQueTestar: string
  passos: string[]
}

export interface ItemDoTeste {
  id: string
  titulo: string
  descricao: string
  detalhes?: DetalhesItem | null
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

/** Última lista de testes recebida: a tela Testes e o botão da barra lateral usam a mesma. */
export const useTestes = () => useState<Teste[]>('testes', () => [])

export const testeAberto = (teste: Teste) => !teste.status || teste.status === 'aberto'

/** Há teste aberto com item que o tester ainda não respondeu (o botão Testes só aparece assim). */
export function useTestePendente() {
  const testes = useTestes()
  const pendente = (i: ItemDoTeste) => !i.meuRelato && i.status !== 'aprovado' && i.status !== 'reprovado'
  return computed(() => testes.value.some((teste) => testeAberto(teste) && teste.itens.some(pendente)))
}

/** Lê o acesso guardado e confere na API (acesso removido desliga sozinho). Com `lista`, busca os testes também. */
export async function carregarTester(lista = true) {
  if (!noTauri()) return
  const t = useTester()
  t.value = await invoke<AcessoTester | null>('tester_estado')
  if (t.value) t.value = await invoke<AcessoTester | null>('tester_eu').catch(() => t.value)
  if (!t.value) useTestes().value = []
  else if (lista) await atualizarTestes()
}

/** Busca a lista de novo para a barra lateral; sem resposta, fica a última. */
export async function atualizarTestes() {
  if (!useTester().value) return
  await listarTestes().then((l) => (useTestes().value = l)).catch(() => {})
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

/** Testes com o que falta responder. O item já enviado sai aqui também: a lista salva para o modo offline pode ser antiga. */
export async function listarTestes() {
  const lista = await comAcesso(invoke<Teste[]>('tester_testes'))
  return lista.map((teste) => ({ ...teste, itens: teste.itens.filter((i) => !i.meuRelato) })).filter((teste) => teste.itens.length)
}

/** "Ainda não entendi": a equipe recebe o pedido no canal de testes. */
export const enviarDuvida = (id: string, item: string, mensagem: string) => comAcesso(invoke<void>('tester_duvida', { id, item, mensagem }))

/** Manda as respostas. O núcleo anexa o sistema, as versões e, com `anexarLog`, o log (da instância ou da última jogada). */
export const enviarRelato = (id: string, itens: RespostaItem[], instancia: string | null, anexarLog: boolean) =>
  comAcesso(invoke<void>('tester_relatar', { id, itens, instancia, anexarLog }))

/** Ids das instâncias que estão com esta versão de teste do mod. */
export const instanciasComModDeTeste = (manifesto: string) => invoke<string[]>('tester_mod_instalado', { manifesto })

/** Põe o mod oficial de volta na instância. */
export const voltarModOficial = (instancia: string) => invoke<void>('tester_voltar_mod', { instancia })

export const instalarModDeTeste = (instancia: string, manifesto: string) => invoke<unknown>('tester_instalar_mod', { instancia, manifesto })
