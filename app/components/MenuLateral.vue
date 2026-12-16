<script setup lang="ts">
import { carregarAdmin, useAdmin } from '~/composables/useAdmin'
import { entrarConta, useConta } from '~/composables/useConta'
import { contaAtiva, useContas } from '~/composables/useContas'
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
const testePendente = useTestePendente()
// Teste novo aparece sem reabrir. Na própria tela Testes a lista não troca no meio do preenchimento.
const rota = useRoute()
const buscarTestes = setInterval(() => { if (rota.path !== '/testes') void atualizarTestes() }, 10 * 60_000)
onBeforeUnmount(() => clearInterval(buscarTestes))
const admin = useAdmin()
const contas = useContas()
const conta = useConta()
const ativa = computed(() => contaAtiva(contas.value))
onMounted(() => {
  void carregarAdmin().catch(() => {})
})
// A lista chega de novo ao abrir, entrar e trocar de conta: entra na API com a conta ativa e só
// então confere o modo tester, que depende do cargo dela.
watch(
  () => contas.value.lista,
  async () => {
    if (!contas.value.carregada) return
    await entrarConta()
    await carregarTester().catch(() => {})
  },
  { immediate: true },
)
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
    <NuxtLink v-if="tester && testePendente" to="/testes" class="item" exact-active-class="ativo">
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
    <NuxtLink v-if="ativa" to="/configuracoes?secao=key" class="perfil">
      <CabecaSkin :skin="ativa.skin" :tamanho="32" />
      <span class="dados">
        <strong>{{ ativa.nome }}</strong>
        <SelosConta v-if="conta" :selos="conta.selos" />
      </span>
    </NuxtLink>
  </nav>
</template>

<style scoped>
.menu { width: 240px; flex: none; overflow-y: auto; background: var(--menu); border-right: 1px solid #221d2e; padding: 24px 16px; display: flex; flex-direction: column; gap: 4px; }
.marca { display: flex; align-items: center; gap: 12px; padding: 0 8px 24px; color: var(--texto); text-decoration: none; }
.marca .titulo { font-size: 22px; }
.item { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 12px 12px 12px 15px; color: var(--apagado); text-decoration: none; }
.item:hover { color: var(--texto); background: #17131f; }
.item.ativo { color: var(--texto); background: var(--superficie-2); border-left: 3px solid var(--roxo); padding-left: 12px; font-weight: 600; }
.espaco { flex: 1; }
.discord { background: none; border: 0; font: inherit; text-align: left; cursor: pointer; }
.discord:hover { color: #c9b8ff; }
.perfil { flex: none; display: flex; align-items: center; gap: 12px; margin-top: 8px; padding: 10px 12px; background: var(--superficie); border: 1px solid var(--borda); color: var(--texto); text-decoration: none; }
.perfil:hover { border-color: var(--borda-forte); }
.perfil .dados { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.perfil strong { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.buscar { display: flex; justify-content: space-between; align-items: center; margin: 0 0 12px; padding: 8px 12px; background: var(--superficie); border: 1px solid var(--borda); color: var(--apagado); font: inherit; font-size: 14px; cursor: pointer; }
.buscar:hover { color: var(--texto); border-color: var(--borda-forte); }
.buscar kbd { font: inherit; font-size: 11px; padding: 1px 6px; border: 1px solid var(--borda-forte); }
</style>
