// Premium por keys (decisão 0023). A API decide; aqui só mostra (as keys entram por useConta).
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

/** Do menor para o maior: só dá para trocar por uma key mais à direita. `selo` é a tag do nível. */
export const NIVEIS: { tipo: TipoPremium; selo: string; nome: string; texto: string }[] = [
  { tipo: 'beta', selo: 'beta', nome: _t('Premium Beta'), texto: _t('Para quem testa o Ligeirinho antes de todo mundo.') },
  { tipo: 'vitalicia', selo: 'premium', nome: _t('Premium Vitalício'), texto: _t('Todos os benefícios do Premium, para sempre.') },
  { tipo: 'dev', selo: 'dev', nome: _t('Dev'), texto: _t('Equipe de desenvolvimento.') },
  { tipo: 'admin', selo: 'admin', nome: _t('Admin'), texto: _t('Administração: gera e revoga keys até Dev.') },
  { tipo: 'owner', selo: 'owner', nome: _t('Owner'), texto: _t('Dono do Ligeirinho.') },
]
export const nivelDe = (t: TipoPremium | null) => (t ? NIVEIS.findIndex((n) => n.tipo === t) : -1)

export const usePremium = () => useState<Premium | null>('premium', () => null)

export async function carregarPremium() {
  usePremium().value = await invoke<Premium>('premium_meu')
}
