// Escuta os eventos do núcleo uma vez só, para o estado sobreviver à troca de tela.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { LIMITE_LOG, useJogo, type Crash, type EtapaPreparo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias } from '~/composables/useInstancias'

type EventoEstado = { fase: 'preparando' | 'rodando' } | { fase: 'fechado'; codigo: number | null } | { fase: 'falhou'; mensagem: string }

export default defineNuxtPlugin(async () => {
  if (!noTauri()) return
  const jogo = useJogo()

  // A janela pode ter sido recriada no meio de uma partida (voltou da bandeja): o núcleo
  // guarda a fase, a instância e o log.
  const agora = await invoke<{ fase: 'parado' | 'preparando' | 'rodando'; instancia: string | null; log: string[]; crash: [string, Crash] | null }>('jogo_agora').catch(() => null)
  if (agora && agora.fase !== 'parado') {
    jogo.value = { ...jogo.value, fase: agora.fase, instancia: agora.instancia ?? jogo.value.instancia, log: agora.log }
  } else if (agora?.crash) {
    // O jogo caiu com a janela escondida: o aviso espera aqui.
    jogo.value = { ...jogo.value, log: agora.log, crash: { instancia: agora.crash[0], crash: agora.crash[1] } }
  }

  await listen<{ etapa: EtapaPreparo; feitos: number; total: number }>('jogo-progresso', ({ payload }) => {
    jogo.value.etapa = payload.etapa
    jogo.value.feitos = payload.feitos
    jogo.value.total = payload.total
  })

  // Linhas do log chegam em rajadas: junta e aplica uma vez por quadro.
  let pendentes: string[] = []
  let agendado = false
  await listen<string>('jogo-log', ({ payload }) => {
    pendentes.push(payload)
    if (agendado) return
    agendado = true
    requestAnimationFrame(() => {
      const log = jogo.value.log.concat(pendentes)
      jogo.value.log = log.length > LIMITE_LOG ? log.slice(-LIMITE_LOG) : log
      pendentes = []
      agendado = false
    })
  })

  // Jogo aberto pela bandeja ou por um atalho (--jogar): a tela vai para o Início e acompanha.
  await listen<string>('jogo-externo', ({ payload }) => {
    jogo.value = { ...jogo.value, fase: 'preparando', instancia: payload, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
    void navigateTo('/')
  })

  await listen<[string, Crash]>('jogo-crash', ({ payload: [instancia, crash] }) => {
    jogo.value.crash = { instancia, crash }
  })

  await listen<EventoEstado>('jogo-estado', ({ payload }) => {
    if (payload.fase === 'preparando') jogo.value.fase = 'preparando'
    else if (payload.fase === 'rodando') {
      jogo.value.fase = 'rodando'
      void carregarInstancias().catch(() => {})
    }
    else if (payload.fase === 'falhou') {
      jogo.value.fase = 'falhou'
      jogo.value.mensagem = payload.mensagem
    } else {
      jogo.value.fase = 'parado'
      jogo.value.etapa = null
      jogo.value.mensagem = payload.codigo && payload.codigo !== 0 ? t('O jogo fechou com o código {codigo}. Veja o log abaixo.', { codigo: payload.codigo }) : ''
      // Atualiza "jogado há…" e o tempo total.
      void carregarInstancias().catch(() => {})
    }
  })
})
