<script setup lang="ts">
// A API não aceita mais esta versão: só dá para atualizar (não fecha com Esc).
import { invoke } from '@tauri-apps/api/core'
import { instalarAtualizacao, useAtualizacao, useVersaoMinima, type Atualizacao } from '~/composables/useClient'

const RELEASES = 'https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases/latest'
const minima = useVersaoMinima()
const a = useAtualizacao()
const caixa = ref<HTMLDialogElement | null>(null)
const procurando = ref(false)
const erro = ref('')
const pct = computed(() => (a.value.total ? Math.round((a.value.feitos / a.value.total) * 100) : 0))
const ocupado = computed(() => procurando.value || a.value.baixando)

onMounted(() => caixa.value?.showModal())

async function atualizar() {
  erro.value = ''
  procurando.value = true
  try {
    const nova = await invoke<Atualizacao | null>('atualizacao_verificar')
    if (!nova) {
      erro.value = t('A versão nova ainda não apareceu para este computador. Tente de novo em alguns minutos ou baixe o instalador.')
      return
    }
    a.value.disponivel = nova
    await instalarAtualizacao()
    erro.value = a.value.erro
  } catch (e) {
    erro.value = String(e)
  } finally {
    procurando.value = false
  }
}

const baixar = () => invoke('conteudo_abrir_link', { url: RELEASES }).catch((e) => (erro.value = String(e)))
</script>

<template>
  <dialog ref="caixa" class="minima" aria-labelledby="minima-titulo" aria-describedby="minima-texto" @cancel.prevent @close="caixa?.showModal()">
    <img src="/mascote-cabeca.svg" alt="" width="56" height="64">
    <h2 id="minima-titulo" class="titulo">{{ t('Atualize o launcher para continuar') }}</h2>
    <p id="minima-texto">{{ minima?.mensagem || t('Esta versão do Ligeirinho não funciona mais com os nossos servidores. A atualização é rápida e o launcher reabre sozinho.') }}</p>
    <p v-if="minima?.minima" class="apagado pequeno">{{ t('Versão mínima: {versao}', { versao: minima.minima }) }}</p>
    <div v-if="a.baixando" class="barra" role="progressbar" :aria-valuenow="pct" aria-valuemin="0" aria-valuemax="100" :aria-label="t('Progresso do download')"><div :style="{ width: pct + '%' }" /></div>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <div class="botoes">
      <button type="button" class="botao" :disabled="ocupado" autofocus @click="atualizar">
        {{ a.baixando ? t('Baixando… {pct}%', { pct }) : procurando ? t('Procurando…') : t('Atualizar') }}
      </button>
      <button v-if="erro" type="button" class="botao-2" @click="baixar">{{ t('Baixar o instalador') }}</button>
    </div>
  </dialog>
</template>

<style scoped>
.minima { width: min(460px, calc(100vw - 48px)); padding: 32px; background: var(--superficie); color: var(--texto); border: 1px solid var(--roxo); text-align: center; }
.minima::backdrop { background: rgba(11, 9, 18, 0.92); }
h2 { margin: 12px 0; font-size: 26px; line-height: 1.15; }
p { margin: 0 0 10px; line-height: 1.5; overflow-wrap: anywhere; white-space: pre-line; }
.pequeno { font-size: 13px; }
.erro { color: #fca5a5; font-size: 14px; }
.barra { height: 6px; margin: 14px 0; background: #221d2e; }
.barra div { height: 100%; background: var(--roxo); transition: width 0.2s; }
.botoes { display: flex; justify-content: center; flex-wrap: wrap; gap: 12px; margin-top: 20px; }
</style>
