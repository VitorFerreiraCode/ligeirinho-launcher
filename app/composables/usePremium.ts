// Premium por keys (decisão 0023). A API decide; aqui só mostra e ativa.
import { invoke } from '@tauri-apps/api/core'
import { _t } from '~/composables/useIdioma'

export interface Premium {
  tipo: TipoPremium | null
  key?: string | null
  email?: string | null
  desde?: string | null
  expiraEm?: string | null
}
export type TipoPremium = 'beta' | 'vitalicia' | 'dev' | 'admin' | 'owner'

/** Do menor para o maior: só dá para trocar por uma key mais à direita. */
export const NIVEIS: { tipo: TipoPremium; nome: string; texto: string }[] = [
  { tipo: 'beta', nome: _t('Premium Beta'), texto: _t('Para quem testa o Ligeirinho antes de todo mundo.') },
  { tipo: 'vitalicia', nome: _t('Premium Vitalício'), texto: _t('Todos os benefícios do Premium, para sempre.') },
  { tipo: 'dev', nome: _t('Dev'), texto: _t('Equipe de desenvolvimento.') },
  { tipo: 'admin', nome: _t('Admin'), texto: _t('Administração: gera e revoga keys até Dev.') },
  { tipo: 'owner', nome: _t('Owner'), texto: _t('Dono do Ligeirinho.') },
]
export const nivelDe = (t: TipoPremium | null) => (t ? NIVEIS.findIndex((n) => n.tipo === t) : -1)

export const usePremium = () => useState<Premium | null>('premium', () => null)

export async function carregarPremium() {
  usePremium().value = await invoke<Premium>('premium_meu')
}

export async function ativarPremium(key: string, email: string) {
  usePremium().value = await invoke<Premium>('premium_ativar', { key, email })
}

/** Formata enquanto digita: LIGE-XXXX-XXXX-XXXX-XXXX. */
export function mascaraKey(v: string): string {
  const s = v.toUpperCase().replace(/[^A-Z0-9]/g, '').replace(/^LIGE/, '').slice(0, 16)
  return s ? 'LIGE-' + (s.match(/.{1,4}/g) ?? []).join('-') : ''
}
