// Enfeites de Natal do launcher: aparecem na época e dá para desligar em Configurações → Geral.
import { ehNatal } from '~/lib/temporada'

const CHAVE = 'ligeirinho.enfeites'

export const useEnfeitesLigados = () =>
  useState<boolean>('enfeites', () => typeof localStorage === 'undefined' || localStorage.getItem(CHAVE) !== 'nao')

/** Se é época de Natal. Confere de novo quando a janela volta: o launcher pode ficar dias na bandeja. */
export const useEpocaNatal = () => useState<boolean>('epoca-natal', () => ehNatal())

export function definirEnfeites(ligados: boolean) {
  useEnfeitesLigados().value = ligados
  localStorage.setItem(CHAVE, ligados ? 'sim' : 'nao')
}

/** Se os enfeites aparecem agora. */
export function useNatal() {
  const ligados = useEnfeitesLigados()
  const epoca = useEpocaNatal()
  return computed(() => epoca.value && ligados.value)
}
