// Servidor do Ligeirinho no Discord. O link abre pelo núcleo, que só conhece este convite.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'

export const DISCORD_CONVITE = 'https://discord.gg/S6rpXw4njK'

export async function abrirDiscord() {
  if (noTauri()) await invoke('abrir_discord')
  else window.open(DISCORD_CONVITE, '_blank', 'noopener')
}
