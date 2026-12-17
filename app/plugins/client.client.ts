// Estado do Ligeirinho Client e procura por atualização do launcher, uma vez ao abrir.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { agendarAtualizacao, useAtualizacao, useClient, useVersaoMinima, type Atualizacao, type EstadoClient } from '~/composables/useClient'
import { useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'

export default defineNuxtPlugin(async () => {
  if (!noTauri()) return
  const client = useClient()
  const atualizacao = useAtualizacao()

  // Sem await: a conferência da versão mínima não entra no caminho de abertura.
  const minima = useVersaoMinima()
  type Minima = NonNullable<typeof minima.value>
  void listen<Minima>('versao-minima', ({ payload }) => (minima.value = payload))
    .then(() => invoke<Minima | null>('versao_minima'))
    .then((m) => { if (m) minima.value = m })
    .catch(() => {})

  await listen<EstadoClient>('client-estado', ({ payload }) => {
    client.value = payload
  })
  await listen<[number, number | null]>('atualizacao-progresso', ({ payload }) => {
    atualizacao.value.feitos = payload[0]
    atualizacao.value.total = payload[1]
  })
  // O download pode ter começado antes da tela abrir.
  client.value = (await invoke<EstadoClient | null>('client_estado').catch(() => null)) ?? client.value

  // Procura ao abrir e a cada 4 h. Sem internet ou sem release: segue sem aviso.
  const jogo = useJogo()
  const jogoAberto = () => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando'
  const procurar = () =>
    invoke<Atualizacao | null>('atualizacao_verificar')
      .then((a) => {
        if (!a) return
        atualizacao.value.disponivel = a
        agendarAtualizacao(jogoAberto())
      })
      .catch(() => {})
  void procurar()
  setInterval(() => { if (!atualizacao.value.disponivel) void procurar() }, 4 * 3600 * 1000)
  // Jogo fechou com atualização esperando: agora é a hora.
  watch(() => jogo.value.fase, () => agendarAtualizacao(jogoAberto()))
})
