<script setup lang="ts">
// Ícone de instância: imagem enviada pelo jogador ou um bloco isométrico (lib/blocos.ts).
import { bloco, sombra } from '~/lib/blocos'

const props = defineProps<{ icone: string; dados?: string | null; tamanho?: number }>()
const t = computed(() => props.tamanho ?? 64)
const b = computed(() => bloco(props.icone.startsWith('bloco:') ? props.icone.slice(6) : 'grama'))
const pixels = (face: string[], f: number) => face.map((c, i) => ({ x: i % 8, y: Math.floor(i / 8), c: f === 1 ? c : sombra(c, f) }))
</script>

<template>
  <img v-if="icone === 'imagem' && dados" :src="dados" alt="" :width="t" :height="t" class="icone-img">
  <svg v-else :width="t" :height="t" viewBox="0 0 64 64" aria-hidden="true" shape-rendering="crispEdges" class="icone-bloco">
    <!-- topo: losango; esquerda e direita mais escuras -->
    <g transform="matrix(4 2 -4 2 32 0)">
      <rect v-for="p in pixels(b.topo, 1)" :key="`t${p.x}-${p.y}`" :x="p.x" :y="p.y" width="1.04" height="1.04" :fill="p.c" />
    </g>
    <g transform="matrix(4 2 0 4 0 16)">
      <rect v-for="p in pixels(b.lado, 0.78)" :key="`e${p.x}-${p.y}`" :x="p.x" :y="p.y" width="1.04" height="1.04" :fill="p.c" />
    </g>
    <g transform="matrix(4 -2 0 4 32 32)">
      <rect v-for="p in pixels(b.lado, 0.6)" :key="`d${p.x}-${p.y}`" :x="p.x" :y="p.y" width="1.04" height="1.04" :fill="p.c" />
    </g>
  </svg>
</template>

<style scoped>
.icone-img { object-fit: cover; image-rendering: auto; display: block; }
.icone-bloco { display: block; }
</style>
