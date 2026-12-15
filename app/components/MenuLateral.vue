<script setup lang="ts">
import { carregarAdmin, useAdmin } from '~/composables/useAdmin'
import { abrirDiscord } from '~/composables/useDiscord'
import { carregarTester, useTester } from '~/composables/useTester'

const principais = [
  { para: '/', rotulo: _t('Início'), icone: 'inicio' },
  { para: '/instancias', rotulo: _t('Instâncias'), icone: 'instancias' },
  { para: '/modpacks', rotulo: _t('Modpacks'), icone: 'modpacks' },
  { para: '/conteudo', rotulo: _t('Mods e conteúdo'), icone: 'conteudo' },
  { para: '/mundos', rotulo: _t('Mundos'), icone: 'mundos' },
  { para: '/servidores', rotulo: _t('Servidores'), icone: 'servidores' },
  { para: '/amigos', rotulo: _t('Amigos'), icone: 'amigos' },
  { para: '/cosmeticos', rotulo: _t('Cosméticos'), icone: 'cosmeticos' },
] as const
const rodape = [
  { para: '/contas', rotulo: _t('Contas'), icone: 'contas' },
  { para: '/configuracoes', rotulo: _t('Configurações'), icone: 'configuracoes' },
] as const
const paleta = usePaleta()
const tester = useTester()
const admin = useAdmin()
onMounted(() => {
  void carregarTester().catch(() => {})
  void carregarAdmin().catch(() => {})
})
</script>

<template>
  <nav class="menu" :aria-label="t('Menu principal')">
    <NuxtLink to="/" class="marca">
      <img src="/mascote-cabeca.svg" alt="" width="36" height="41">
      <span class="titulo">LIGEIRINHO</span>
    </NuxtLink>
    <button type="button" class="buscar" :title="t('Paleta de comandos')" @click="paleta = true">
      <span>{{ t('Ir para…') }}</span><kbd>Ctrl K</kbd>
    </button>
    <NuxtLink v-for="i in principais" :key="i.para" :to="i.para" class="item" exact-active-class="ativo">
      <Icone :nome="i.icone" />{{ t(i.rotulo) }}
    </NuxtLink>
    <NuxtLink v-if="tester" to="/testes" class="item" exact-active-class="ativo">
      <Icone nome="testes" />{{ t('Testes') }}
    </NuxtLink>
    <NuxtLink v-if="admin" to="/admin" class="item" exact-active-class="ativo">
      <Icone nome="admin" />{{ t('Admin') }}
    </NuxtLink>
    <div class="espaco" />
    <button type="button" class="item discord" @click="abrirDiscord().catch(() => {})">
      <Icone nome="comunidade" />{{ t('Discord do Ligeirinho') }}
    </button>
    <NuxtLink v-for="i in rodape" :key="i.para" :to="i.para" class="item" exact-active-class="ativo">
      <Icone :nome="i.icone" />{{ t(i.rotulo) }}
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
.discord { background: none; border: 0; font: inherit; text-align: left; cursor: pointer; }
.discord:hover { color: #c9b8ff; }
.buscar { display: flex; justify-content: space-between; align-items: center; margin: 0 0 12px; padding: 8px 12px; background: var(--superficie); border: 1px solid var(--borda); color: var(--apagado); font: inherit; font-size: 14px; cursor: pointer; }
.buscar:hover { color: var(--texto); border-color: var(--borda-forte); }
.buscar kbd { font: inherit; font-size: 11px; padding: 1px 6px; border: 1px solid var(--borda-forte); }
</style>
