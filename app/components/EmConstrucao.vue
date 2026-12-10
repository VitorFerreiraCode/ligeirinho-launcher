<script setup lang="ts">
defineProps<{ titulo: string; sub: string; fase: string }>()
</script>

<template>
  <Cabecalho :titulo="titulo" :sub="sub" />
  <section class="cartao aviso">
    <img src="/mascote-cabeca.svg" alt="" width="72" height="82">
    <div>
      <p class="rotulo">{{ t('Em construção') }}</p>
      <p>{{ t('Esta tela entra na {fase}. O desenho aprovado está no canvas de identidade visual.', { fase }) }}</p>
    </div>
  </section>
</template>

<style scoped>
.aviso { display: flex; gap: 24px; align-items: center; padding: 32px; }
.aviso p { margin: 0; }
.aviso p + p { margin-top: 8px; color: var(--texto-2); }
</style>
