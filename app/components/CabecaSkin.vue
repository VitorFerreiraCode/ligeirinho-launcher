<script setup lang="ts">
// Rosto do jogador recortado da textura da skin (64x64): rosto em 8,8 e a camada do chapéu em 40,8.
// Feito com CSS para não precisar de canvas nem de CORS do servidor de texturas.
const props = withDefaults(defineProps<{ skin: string | null; tamanho?: number }>(), { tamanho: 28 })
const estilo = computed(() => {
  if (!props.skin) return {}
  const t = props.tamanho
  const escala = t / 8
  const url = `url("${props.skin}")`
  return {
    backgroundImage: `${url}, ${url}`,
    backgroundSize: `${64 * escala}px auto`,
    backgroundPosition: `${-40 * escala}px ${-8 * escala}px, ${-8 * escala}px ${-8 * escala}px`,
  }
})
</script>

<template>
  <span class="cabeca" :class="{ vazia: !skin }" :style="[{ width: `${tamanho}px`, height: `${tamanho}px` }, estilo]" aria-hidden="true" />
</template>

<style scoped>
.cabeca { display: inline-block; flex-shrink: 0; background-repeat: no-repeat; image-rendering: pixelated; }
.vazia { background: var(--borda) url('/mascote-cabeca.svg') center / 80% no-repeat; }
</style>
