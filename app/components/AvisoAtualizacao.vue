<script setup lang="ts">
import { adiarAtualizacao, instalarAtualizacao, useAtualizacao } from '~/composables/useClient'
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
    <span v-if="a.baixando">{{ t('Baixando o Ligeirinho Launcher {versao}… {pct}%. Ele reabre sozinho.', { versao: a.disponivel.versao, pct }) }}</span>
    <span v-else-if="a.erro">{{ t('Não deu para atualizar: {erro}', { erro: a.erro }) }}</span>
    <span v-else-if="a.contagem !== null">{{ t('O launcher vai se atualizar para a {versao} em {s} s e reabrir sozinho.', { versao: a.disponivel.versao, s: a.contagem }) }}</span>
    <span v-else-if="jogando">{{ t('Versão {versao} baixa sozinha quando você fechar o jogo.', { versao: a.disponivel.versao }) }}</span>
    <span v-else-if="a.adiada">{{ t('A versão {versao} entra na próxima vez que o launcher abrir.', { versao: a.disponivel.versao }) }}</span>
    <span class="acoes">
      <button v-if="!a.baixando && !jogando" type="button" class="botao-2 pequeno" @click="instalarAtualizacao()">{{ t('Atualizar agora') }}</button>
      <button v-if="a.contagem !== null" type="button" class="botao-2 pequeno" @click="adiarAtualizacao()">{{ t('Mais tarde') }}</button>
      <button v-else-if="!a.baixando" type="button" class="fechar" :aria-label="t('Fechar aviso')" @click="fechado = true">×</button>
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
