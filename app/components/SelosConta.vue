<script setup lang="ts">
// Selos da conta (Beta, Premium, Tester, Dev, Admin, Owner). Selo que o launcher não conhece não aparece.
import { SELOS } from '~/composables/useConta'

const props = defineProps<{ selos: string[] }>()
const conhecidos = computed(() => props.selos.filter((s) => s in SELOS))
</script>

<template>
  <span v-if="conhecidos.length" class="selos" role="list" :aria-label="t('Selos')">
    <span v-for="s in conhecidos" :key="s" role="listitem" class="selo" :class="s" :title="t(SELOS[s]!.texto)">{{ t(SELOS[s]!.nome) }}</span>
  </span>
</template>

<style scoped>
.selos { display: flex; flex-wrap: wrap; gap: 4px; }
.selo { padding: 2px 6px; font-size: 11px; line-height: 1.3; font-weight: 800; font-style: italic; white-space: nowrap; border: 1px solid var(--borda-forte); color: var(--lilas-claro); }
.selo.premium { background: var(--roxo); border-color: var(--roxo); color: #fff; }
.selo.tester { border-color: #4ade80; color: #86efac; }
.selo.dev { border-color: #60a5fa; color: #93c5fd; }
.selo.admin { border-color: #f87171; color: #fca5a5; }
.selo.owner { background: #fbbf24; border-color: #fbbf24; color: #1c1400; }
</style>
