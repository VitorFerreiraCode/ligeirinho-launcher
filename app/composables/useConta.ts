// Conta do jogador na API do Ligeirinho: cargos, premium, selos e keys. O token fica no núcleo.
import { invoke } from '@tauri-apps/api/core'
import { contaAtiva, useContas } from '~/composables/useContas'
import { _t } from '~/composables/useIdioma'
import { noTauri } from '~/composables/useNucleo'

export interface ContaApi {
  uuid: string
  nome: string
  cargos: string[]
  premium: { ativo: boolean; vitalicio: boolean; ate: string | null }
  selos: string[]
  discordId?: string | null
  nivel?: string | null
  /** `ativo: false` = este computador saiu da lista da conta. */
  dispositivo?: { ativo: boolean; removidoEm?: string | null } | null
}

export const SELOS: Record<string, { nome: string; texto: string }> = {
  beta: { nome: _t('Beta'), texto: _t('Está no Ligeirinho desde o começo.') },
  premium: { nome: _t('Premium'), texto: _t('Tem o Premium do Ligeirinho.') },
  tester: { nome: _t('Tester'), texto: _t('Testa as versões novas antes de todo mundo.') },
  dev: { nome: _t('Dev'), texto: _t('Equipe de desenvolvimento.') },
  admin: { nome: _t('Admin'), texto: _t('Administração do Ligeirinho.') },
  owner: { nome: _t('Owner'), texto: _t('Dono do Ligeirinho.') },
}

/** Do maior para o menor. */
const ORDEM_SELOS = ['owner', 'admin', 'dev', 'tester', 'premium']

/** Só o maior nível e o Beta, que aparece sempre. */
export function reduzirSelos(selos: string[]): string[] {
  const maior = ORDEM_SELOS.find((s) => selos.includes(s))
  return [...(maior ? [maior] : []), ...(selos.includes('beta') ? ['beta'] : [])]
}

/** null = ninguém entrou na API (sem conta do Minecraft ou sem internet na primeira vez). */
export const useConta = () => useState<ContaApi | null>('conta-api', () => null)

const limpo = (uuid: string) => uuid.replaceAll('-', '').toLowerCase()

/** Entra na API com a conta do Minecraft ativa. Sem internet, fica com a última resposta guardada. */
export async function entrarConta() {
  if (!noTauri()) return
  const conta = useConta()
  const ativa = contaAtiva(useContas().value)
  const guardada = async () => {
    const c = await invoke<ContaApi | null>('conta_estado').catch(() => null)
    return c && ativa && limpo(c.uuid) === limpo(ativa.id) ? c : null
  }
  conta.value = await guardada()
  try {
    conta.value = await invoke<ContaApi | null>('conta_entrar', { forcar: false })
  } catch (e) {
    console.warn('[conta]', e)
    conta.value = await guardada()
  }
}

/** Entra de novo e volta para a lista de computadores da conta. */
export async function entrarDeNovo() {
  useConta().value = await invoke<ContaApi | null>('conta_entrar', { forcar: true })
}

/** Ativa a key e devolve a mensagem do que foi liberado. */
export async function ativarKey(key: string): Promise<string> {
  const r = await invoke<{ tipo: string; conta: ContaApi }>('conta_ativar_key', { key })
  useConta().value = r.conta
  return textoAtivacao(r.tipo, r.conta)
}

const dia = (iso: string) => new Date(iso).toLocaleDateString(localidade(), { day: '2-digit', month: '2-digit', year: 'numeric' })

function textoAtivacao(tipo: string, conta: ContaApi): string {
  switch (tipo) {
    case 'tester':
      return t('Agora você é tester.')
    case 'dev':
      return t('Agora você é dev.')
    case 'admin':
      return t('Agora você é admin.')
    case 'owner':
      return t('Agora você é owner.')
  }
  if (tipo === 'premium_vitalicio' || conta.premium.vitalicio) return t('Premium vitalício ativado.')
  if (conta.premium.ate) return t('Premium ativado até {data}.', { data: dia(conta.premium.ate) })
  return conta.premium.ativo ? t('Premium ativado.') : t('Key ativada.')
}

export function textoPremium(p: ContaApi['premium']): string {
  if (p.vitalicio) return t('Premium vitalício')
  if (p.ativo) return p.ate ? t('Premium até {data}', { data: dia(p.ate) }) : t('Premium ativo')
  return t('Sem Premium')
}
