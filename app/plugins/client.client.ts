// Estado do Ligeirinho Client e procura por atualização do launcher, uma vez ao abrir.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useAtualizacao, useClient, type Atualizacao, type EstadoClient } from '~/composables/useClient'
import { noTauri } from '~/composables/useNucleo'

export default defineNuxtPlugin(async () => {
  if (!noTauri()) return
  const client = useClient()
  const atualizacao = useAtualizacao()

  await listen<EstadoClient>('client-estado', ({ payload }) => {
    client.value = payload
  })
  await listen<[number, number | null]>('atualizacao-progresso', ({ payload }) => {
    atualizacao.value.feitos = payload[0]
    atualizacao.value.total = payload[1]
  })
  // O download pode ter começado antes da tela abrir.
  client.value = (await invoke<EstadoClient | null>('client_estado').catch(() => null)) ?? client.value

  // Sem internet ou sem release: segue sem aviso.
  void invoke<Atualizacao | null>('atualizacao_verificar')
    .then((a) => (atualizacao.value.disponivel = a))
    .catch(() => {})
})
