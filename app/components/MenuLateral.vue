<script setup lang="ts">
const principais = [
  { para: '/', rotulo: 'Início', icone: 'inicio' },
  { para: '/instancias', rotulo: 'Instâncias', icone: 'instancias' },
  { para: '/conteudo', rotulo: 'Mods e conteúdo', icone: 'conteudo' },
  { para: '/mundos', rotulo: 'Mundos', icone: 'mundos' },
  { para: '/amigos', rotulo: 'Amigos', icone: 'amigos' },
  { para: '/cosmeticos', rotulo: 'Cosméticos', icone: 'cosmeticos' },
] as const
const rodape = [
  { para: '/contas', rotulo: 'Contas', icone: 'contas' },
  { para: '/configuracoes', rotulo: 'Configurações', icone: 'configuracoes' },
] as const
const paleta = usePaleta()
</script>

<template>
  <nav class="menu" aria-label="Menu principal">
    <NuxtLink to="/" class="marca">
      <img src="/mascote-cabeca.svg" alt="" width="36" height="41">
      <span class="titulo">LIGEIRINHO</span>
    </NuxtLink>
    <button type="button" class="buscar" title="Paleta de comandos" @click="paleta = true">
      <span>Ir para…</span><kbd>Ctrl K</kbd>
    </button>
    <NuxtLink v-for="i in principais" :key="i.para" :to="i.para" class="item" exact-active-class="ativo">
      <Icone :nome="i.icone" />{{ i.rotulo }}
    </NuxtLink>
    <div class="espaco" />
    <NuxtLink v-for="i in rodape" :key="i.para" :to="i.para" class="item" exact-active-class="ativo">
      <Icone :nome="i.icone" />{{ i.rotulo }}
    </NuxtLink>
  </nav>
</template>

<style scoped>
.menu { width: 240px; flex: none; background: var(--menu); border-right: 1px solid #221d2e; padding: 24px 16px; display: flex; flex-direction: column; gap: 4px; }
.marca { display: flex; align-items: center; gap: 12px; padding: 0 8px 24px; color: var(--texto); text-decoration: none; }
.marca .titulo { font-size: 22px; }
.item { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 12px 12px 12px 15px; color: var(--apagado); text-decoration: none; }
.item:hover { color: var(--texto); background: #17131f; }
.item.ativo { color: var(--texto); background: var(--superficie-2); border-left: 3px solid var(--roxo); padding-left: 12px; font-weight: 600; }
.espaco { flex: 1; }
.buscar { display: flex; justify-content: space-between; align-items: center; margin: 0 0 12px; padding: 8px 12px; background: var(--superficie); border: 1px solid var(--borda); color: var(--apagado); font: inherit; font-size: 14px; cursor: pointer; }
.buscar:hover { color: var(--texto); border-color: var(--borda-forte); }
.buscar kbd { font: inherit; font-size: 11px; padding: 1px 6px; border: 1px solid var(--borda-forte); }
</style>
