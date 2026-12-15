// Modo tester: o token fica cifrado no núcleo; aqui só nome, testes e vereditos.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

export interface AcessoTester {
  nome: string
  desde?: string | null
}

export type StatusVeredito = 'aprovada' | 'bugada'

export interface Teste {
  id: string
  produto: 'launcher' | 'mod'
  versao: string
  titulo: string
  notas: string
  instrucoes: string
  criadoEm: string | null
  status: string
  downloads: { releaseUrl?: string | null; manifestoUrl?: string | null }
  meuVeredito?: { status: StatusVeredito; mensagem: string; em?: string | null } | null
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

export async function ativarTester(key: string) {
  useTester().value = await invoke<AcessoTester>('tester_resgatar', { key })
}

export async function sairTester() {
  await invoke('tester_sair')
  useTester().value = null
}

/** Lista os testes abertos; se o acesso caiu (401/403), o núcleo desliga o modo tester. */
export async function listarTestes() {
  try {
    return await invoke<Teste[]>('tester_testes')
  } catch (e) {
    useTester().value = await invoke<AcessoTester | null>('tester_estado').catch(() => null)
    throw e
  }
}

export const enviarVeredito = (id: string, status: StatusVeredito, mensagem: string) => invoke<void>('tester_veredito', { id, status, mensagem })

export const instalarModDeTeste = (instancia: string, manifesto: string) => invoke<unknown>('tester_instalar_mod', { instancia, manifesto })
