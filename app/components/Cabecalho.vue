<script setup lang="ts">
import { contaAtiva, useContas } from '~/composables/useContas'
defineProps<{ titulo: string; sub?: string }>()
const contas = useContas()
const ativa = computed(() => contaAtiva(contas.value))

// Sem internet o JOGAR continua (decisão 0015): só avisa que servidores online não vão aceitar.
const online = ref(true)
const atualizar = () => { online.value = navigator.onLine }
onMounted(() => {
  atualizar()
  window.addEventListener('online', atualizar)
  window.addEventListener('offline', atualizar)
})
onBeforeUnmount(() => {
  window.removeEventListener('online', atualizar)
  window.removeEventListener('offline', atualizar)
})
</script>

<template>
  <header class="cabecalho">
    <div>
      <h1 class="titulo">{{ titulo }}</h1>
      <p v-if="sub" class="apagado">{{ sub }}</p>
    </div>
    <div class="acoes">
      <slot />
      <span v-if="!online" class="offline" :title="t('Dá para jogar nos mundos locais. Servidores online voltam com a internet.')">
        <Icone nome="semRede" :tamanho="16" />{{ t('Offline') }}
      </span>
      <NuxtLink to="/contas" class="conta">
        <CabecaSkin :skin="ativa?.skin ?? null" />{{ ativa ? ativa.nome : t('Entrar') }}<Icone nome="seta" :tamanho="16" />
      </NuxtLink>
    </div>
  </header>
</template>

<style scoped>
.cabecalho { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap; }
h1 { margin: 0; font-size: 40px; line-height: 1.05; }
p { margin: 4px 0 0; }
.acoes { display: flex; gap: 12px; align-items: center; }
.conta { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 8px 14px 8px 8px; background: var(--superficie); border: 1px solid var(--borda); color: var(--texto); text-decoration: none; }
.offline { display: flex; align-items: center; gap: 6px; min-height: 44px; padding: 8px 12px; border: 1px solid var(--borda); color: var(--apagado, var(--texto)); font-size: 14px; }
</style>
