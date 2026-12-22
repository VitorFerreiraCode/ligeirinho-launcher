<script setup lang="ts">
// Gorro de blocos sobre a orelha do gato, na mesma projeção dos SVGs do mascote. Cobre a imagem
// do gato: o pai precisa ser `position: relative` e ter a proporção dela.
const props = defineProps<{ inteiro?: boolean }>()
const caixa = computed(() => (props.inteiro ? '0 0 408 440' : '0 0 199 227'))
</script>

<template>
  <svg class="gorro" :viewBox="caixa" aria-hidden="true">
    <g :transform="inteiro ? 'translate(194.5 135.9)' : undefined">
      <polygon points="138.5,69.5 191.0,39.1 138.5,8.7 86.1,39.1" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="138.5,90.3 191.0,59.9 191.0,39.1 138.5,69.5" fill="#EDE9FE" stroke="#EDE9FE" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="138.5,90.3 86.1,59.9 86.1,39.1 138.5,69.5" fill="#C4B5FD" stroke="#C4B5FD" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="138.5,32.7 177.2,10.3 138.5,-12.1 99.9,10.3" fill="#F0525A" stroke="#F0525A" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="138.5,61.5 177.2,39.1 177.2,10.3 138.5,32.7" fill="#DC2F3C" stroke="#DC2F3C" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="138.5,61.5 99.9,39.1 99.9,10.3 138.5,32.7" fill="#9F1D2B" stroke="#9F1D2B" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="142.7,3.1 173.0,-14.5 142.7,-32.1 112.3,-14.5" fill="#F0525A" stroke="#F0525A" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="142.7,25.5 173.0,7.9 173.0,-14.5 142.7,3.1" fill="#DC2F3C" stroke="#DC2F3C" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="142.7,25.5 112.3,7.9 112.3,-14.5 142.7,3.1" fill="#9F1D2B" stroke="#9F1D2B" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="151.0,-22.5 175.8,-36.9 151.0,-51.3 126.1,-36.9" fill="#F0525A" stroke="#F0525A" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="151.0,-4.9 175.8,-19.3 175.8,-36.9 151.0,-22.5" fill="#DC2F3C" stroke="#DC2F3C" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="151.0,-4.9 126.1,-19.3 126.1,-36.9 151.0,-22.5" fill="#9F1D2B" stroke="#9F1D2B" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="170.3,-36.9 191.0,-48.9 170.3,-60.9 149.6,-48.9" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="170.3,-12.9 191.0,-24.9 191.0,-48.9 170.3,-36.9" fill="#EDE9FE" stroke="#EDE9FE" stroke-width="0.6" stroke-linejoin="round" />
      <polygon points="170.3,-12.9 149.6,-24.9 149.6,-48.9 170.3,-36.9" fill="#C4B5FD" stroke="#C4B5FD" stroke-width="0.6" stroke-linejoin="round" />
    </g>
  </svg>
</template>

<style scoped>
.gorro { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
</style>
