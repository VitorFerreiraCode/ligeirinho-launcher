<script setup lang="ts">
// Carregando, erro com "Tentar de novo" e vazio, iguais em todas as abas. Com dados na tela, um erro
// ao atualizar aparece acima deles sem apagá-los.
defineProps<{ carregando: boolean; erro: string; tem: boolean; vazio: string }>()
defineEmits<{ tentar: [] }>()
</script>

<template>
  <div v-if="erro" class="estado erro" role="alert">
    <p>{{ erro }}</p>
    <button type="button" class="botao-2" @click="$emit('tentar')">{{ t('Tentar de novo') }}</button>
  </div>
  <div v-else-if="carregando && !tem" class="estado" role="status">
    <span class="girando" aria-hidden="true" />{{ t('Carregando…') }}
  </div>
  <p v-else-if="!tem" class="estado apagado">{{ vazio }}</p>
  <slot v-if="tem" />
</template>

<style scoped>
p { margin: 0; overflow-wrap: anywhere; }
.estado { display: flex; align-items: center; gap: 12px; padding: 20px 0; }
.erro { justify-content: space-between; padding: 12px 16px; background: var(--superficie-2); border-left: 3px solid #f87171; color: #fca5a5; }
.erro .botao-2 { flex: none; }
.girando { width: 18px; height: 18px; border: 2px solid var(--borda-forte); border-top-color: var(--roxo); border-radius: 50%; animation: gira 0.8s linear infinite; }
@keyframes gira { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .girando { animation: none; } }
</style>
