<script setup lang="ts">
// Neve do destaque: duas imagens que se repetem, movidas só por `transform` (a placa de vídeo faz
// tudo, sem JavaScript por quadro). Para com o jogo aberto e com movimento reduzido no sistema.
defineProps<{ parada?: boolean }>()
</script>

<template>
  <div class="neve" :class="{ parada }" aria-hidden="true"><i class="longe" /><i class="perto" /></div>
</template>

<style scoped>
.neve { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
.neve i { position: absolute; inset: -320px 0 0 -40px; background-repeat: repeat; }
.longe { opacity: 0.22; background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='280' height='320' fill='%23ede9fe' shape-rendering='crispEdges'%3E%3Crect x='77' y='202' width='2' height='2'/%3E%3Crect x='24' y='37' width='3' height='3'/%3E%3Crect x='48' y='187' width='3' height='3'/%3E%3Crect x='29' y='259' width='3' height='3'/%3E%3Crect x='19' y='44' width='2' height='2'/%3E%3Crect x='214' y='35' width='2' height='2'/%3E%3Crect x='46' y='282' width='2' height='2'/%3E%3Crect x='30' y='289' width='2' height='2'/%3E%3Crect x='114' y='298' width='2' height='2'/%3E%3C/svg%3E"); }
.perto { opacity: 0.4; background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='360' height='320' fill='%23ede9fe' shape-rendering='crispEdges'%3E%3Crect x='295' y='299' width='3' height='3'/%3E%3Crect x='25' y='113' width='4' height='4'/%3E%3Crect x='285' y='68' width='3' height='3'/%3E%3Crect x='214' y='73' width='4' height='4'/%3E%3Crect x='292' y='157' width='3' height='3'/%3E%3Crect x='52' y='297' width='3' height='3'/%3E%3C/svg%3E"); }
@media (prefers-reduced-motion: no-preference) {
  .longe { animation: cair 26s linear infinite; }
  .perto { animation: cair 15s linear infinite; }
}
.parada i { animation-play-state: paused; }
/* Um ladrilho inteiro (320 px) por volta: a emenda não aparece. */
@keyframes cair { from { transform: translate3d(0, 0, 0); } to { transform: translate3d(0, 320px, 0); } }
</style>
