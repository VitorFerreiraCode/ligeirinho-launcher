<script setup lang="ts">
// Toast de convite para jogar: aparece quando um amigo chama e some ao vencer.
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { noTauri } from '~/composables/useNucleo'
import { skinDe } from '~/composables/useAmigos'
import { carregarConvites, responderConvite, tempoRestante, textoServidorConvite, useConvites, useConvitesNovos, type Convite, type ListaConvites } from '~/composables/useConvites'

const fila = useConvitesNovos()
const lista = useConvites()
const agora = ref(Date.now())
const ocupado = ref(false)
const erro = ref('')
let relogio: ReturnType<typeof setInterval> | undefined
const soltar: UnlistenFn[] = []

const vivo = (c: Convite) => c.estado === 'pendente' && new Date(c.expiraEm).getTime() > agora.value
const atual = computed(() => fila.value.find(vivo) ?? null)

function enfileirar(c: Convite) {
  if (c.estado !== 'pendente' || fila.value.some((x) => x.id === c.id)) return
  fila.value = [...fila.value, c]
}

onMounted(async () => {
  relogio = setInterval(() => {
    agora.value = Date.now()
    fila.value = fila.value.filter(vivo)
  }, 1000)
  if (!noTauri()) return
  const a = await listen<ListaConvites>('convites', (e) => {
    lista.value = e.payload
    e.payload.recebidos.forEach(enfileirar)
  })
  const b = await listen<Convite>('convite-novo', (e) => enfileirar(e.payload))
  soltar.push(a, b)
  await carregarConvites()
  lista.value?.recebidos.forEach(enfileirar)
})
onBeforeUnmount(() => {
  clearInterval(relogio)
  soltar.forEach((f) => f())
})

watch(atual, () => (erro.value = ''))

async function responder(aceitar: boolean) {
  const c = atual.value
  if (!c) return
  ocupado.value = true
  erro.value = ''
  try {
    await responderConvite(c, aceitar)
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}
</script>

<template>
  <div class="aviso-convite" role="status" aria-live="polite">
    <div v-if="atual" :key="atual.id" class="toast">
      <span class="cabeca" aria-hidden="true"><CabecaSkin :skin="skinDe(atual.uuid)" :tamanho="40" /></span>
      <div class="texto">
        <strong>{{ t('{nome} chamou você para jogar', { nome: atual.nome }) }}</strong>
        <span class="apagado">{{ textoServidorConvite(atual.servidor) }} · {{ t('Expira em {tempo}', { tempo: tempoRestante(atual, agora) }) }}</span>
      </div>
      <div class="acoes">
        <button type="button" class="botao pequeno" :disabled="ocupado" @click="responder(true)">{{ t('Aceitar') }}</button>
        <button type="button" class="botao-2 pequeno" :disabled="ocupado" @click="responder(false)">{{ t('Recusar') }}</button>
      </div>
      <p v-if="erro" class="erro">{{ erro }}</p>
    </div>
  </div>
</template>

<style scoped>
.aviso-convite { position: fixed; right: 20px; bottom: 20px; z-index: 60; max-width: min(380px, calc(100vw - 40px)); }
.toast { display: grid; grid-template-columns: auto 1fr; gap: 12px; align-items: center; padding: 14px 16px; background: var(--superficie-2); border: 1px solid var(--borda-forte); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45); font-size: 14px; }
.texto { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.texto .apagado { font-size: 13px; word-break: break-word; }
.acoes { grid-column: 1 / -1; display: flex; gap: 8px; justify-content: flex-end; }
.acoes button:focus-visible { outline: 2px solid var(--lilas-claro); outline-offset: 2px; }
.erro { grid-column: 1 / -1; margin: 0; color: #fca5a5; font-size: 13px; }
</style>
