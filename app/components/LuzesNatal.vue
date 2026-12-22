<script setup lang="ts">
// Pisca-pisca de blocos: um fio com lâmpadas que acendem em dois grupos.
const CORES = ['#f87171', '#fbbf24', '#4ade80', '#60a5fa', '#a78bfa']
</script>

<template>
  <div class="luzes" aria-hidden="true">
    <i v-for="n in 12" :key="n" :style="{ background: CORES[(n - 1) % CORES.length] }" />
  </div>
</template>

<style scoped>
.luzes { flex: none; display: flex; justify-content: space-between; margin: 0 2px 12px; padding: 0 6px; border-top: 2px solid #1f3d2b; pointer-events: none; }
.luzes i { width: 5px; height: 6px; }
.luzes i:nth-child(3n) { height: 8px; }
@media (prefers-reduced-motion: no-preference) {
  .luzes i { animation: piscar 2.4s steps(1) infinite; }
  .luzes i:nth-child(even) { animation-delay: -1.2s; }
}
@keyframes piscar { 50% { opacity: 0.35; } }
</style>
