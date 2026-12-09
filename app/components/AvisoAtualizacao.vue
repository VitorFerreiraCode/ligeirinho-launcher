<script setup lang="ts">
import { instalarAtualizacao, useAtualizacao } from '~/composables/useClient'
import { useJogo } from '~/composables/useJogo'

const a = useAtualizacao()
const jogo = useJogo()
const fechado = ref(false)
const pct = computed(() => (a.value.total ? Math.round((a.value.feitos / a.value.total) * 100) : 0))
const jogando = computed(() => jogo.value.fase === 'rodando' || jogo.value.fase === 'preparando')
</script>

<template>
  <div v-if="a.disponivel && !fechado" class="aviso" role="status">
    <span class="ponto" aria-hidden="true" />
    <span v-if="a.baixando">Baixando o Ligeirinho Launcher {{ a.disponivel.versao }}… {{ pct }}%. Ele reabre sozinho.</span>
    <span v-else-if="a.erro">Não deu para atualizar: {{ a.erro }}</span>
    <span v-else>
      Versão nova do launcher: <strong>{{ a.disponivel.versao }}</strong>.
      <template v-if="jogando">Atualize depois de fechar o jogo.</template>
    </span>
    <span class="acoes">
      <button v-if="!a.baixando" type="button" class="botao-2 pequeno" :disabled="jogando" @click="instalarAtualizacao()">Atualizar agora</button>
      <button v-if="!a.baixando" type="button" class="fechar" aria-label="Lembrar depois" @click="fechado = true">×</button>
    </span>
  </div>
</template>

<style scoped>
.aviso {
  display: flex; align-items: center; gap: 12px; padding: 10px 16px; font-size: 14px;
  background: rgba(124, 58, 237, 0.16); border: 1px solid rgba(167, 139, 250, 0.35);
}
.ponto { width: 8px; height: 8px; border-radius: 50%; background: var(--lilas); flex: none; }
.acoes { margin-left: auto; display: flex; align-items: center; gap: 8px; }
.pequeno { min-height: 32px; padding: 0 12px; font-size: 13px; }
.fechar { background: none; border: 0; color: var(--apagado); font-size: 20px; line-height: 1; padding: 0 4px; }
.fechar:hover { color: var(--texto); }
</style>
