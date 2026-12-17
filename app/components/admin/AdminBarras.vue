<script setup lang="ts">
// Barras horizontais em SVG, da maior para a menor, com o valor escrito ao lado.
const props = defineProps<{ itens: { nome: string; total: number }[]; vazio: string; ruim?: boolean }>()
const ordem = computed(() => [...props.itens].sort((a, b) => b.total - a.total))
const maximo = computed(() => Math.max(1, ...props.itens.map((i) => i.total)))
</script>

<template>
  <p v-if="!ordem.length" class="apagado">{{ vazio }}</p>
  <ul v-else class="barras" :class="{ ruim }">
    <li v-for="i in ordem" :key="i.nome">
      <span class="nome">{{ i.nome }}</span><strong>{{ i.total }}</strong>
      <svg viewBox="0 0 100 8" preserveAspectRatio="none" aria-hidden="true">
        <rect class="trilho" width="100" height="8" /><rect class="valor" :width="(i.total / maximo) * 100" height="8" />
      </svg>
    </li>
  </ul>
</template>

<style scoped>
.barras { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 14px; max-height: 320px; overflow-y: auto; }
li { display: grid; grid-template-columns: 1fr auto; gap: 6px 12px; font-size: 14px; }
.nome { min-width: 0; overflow-wrap: anywhere; }
strong { font-variant-numeric: tabular-nums; }
svg { grid-column: 1 / -1; display: block; width: 100%; height: 8px; }
.trilho { fill: var(--superficie-2); }
.valor { fill: var(--roxo); }
.ruim .valor { fill: #f87171; }
</style>
