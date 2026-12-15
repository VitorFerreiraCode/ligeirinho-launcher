// Servidor do Ligeirinho no Discord. O link abre pelo núcleo, que só conhece este convite.
import { invoke } from '@tauri-apps/api/core'
import { comLinkLogin } from '~/composables/useLinkLogin'
import { noTauri } from '~/composables/useNucleo'
import type { VinculoDiscord } from '~/composables/useConfig'

export const DISCORD_CONVITE = 'https://discord.gg/S6rpXw4njK'

export async function abrirDiscord() {
  if (noTauri()) await invoke('abrir_discord')
  else window.open(DISCORD_CONVITE, '_blank', 'noopener')
}

export interface ResultadoVinculo {
  vinculo: VinculoDiscord
  entrouNoServidor: boolean
  jaEstava: boolean
}

/** Abre o navegador, espera a autorização (até 3 min) e salva o vínculo. Rejeita com a mensagem pronta. */
export const vincularDiscord = () => comLinkLogin('discord', () => invoke<ResultadoVinculo>('discord_vincular'))
export const cancelarVinculoDiscord = () => invoke<void>('discord_cancelar')
export const desvincularDiscord = () => invoke<void>('discord_desvincular')

/** Mensagem curta para o resultado de um vínculo bem-sucedido. */
export function textoVinculo(r: ResultadoVinculo): string {
  return r.jaEstava ? t('Você já estava no servidor Ligeirinho.') : r.entrouNoServidor ? t('Você entrou no servidor Ligeirinho!') : t('Discord vinculado.')
}
