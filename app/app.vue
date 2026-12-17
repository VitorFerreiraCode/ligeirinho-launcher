<script setup lang="ts">
import { useVersaoMinima } from '~/composables/useClient'
import { useJogo } from '~/composables/useJogo'

// Lazy: o código destas telas só carrega quando elas aparecem.
const minima = useVersaoMinima()
const jogo = useJogo()
const relatando = useRelatarBug()
</script>

<template>
  <div class="janela">
    <MenuLateral />
    <main class="conteudo">
      <AvisoAtualizacao />
      <AvisoSessao />
      <AvisoOffline />
      <AvisoConvite />
      <NuxtPage />
    </main>
    <Paleta />
    <GuiaInicial />
    <LazyRelatarBug v-if="relatando" />
    <LazyAvisoCrash v-if="jogo.crash" />
    <LazyVersaoMinima v-if="minima" />
  </div>
</template>

<style>
.janela { display: flex; height: 100%; }
.conteudo { flex: 1; min-width: 0; overflow-y: auto; padding: 32px 40px; display: flex; flex-direction: column; gap: 24px; }
.conteudo > * { flex-shrink: 0; }
</style>
