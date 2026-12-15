<script setup lang="ts">
// Configurações › Administração: entra no painel com a conta Minecraft ou o vínculo do Discord; com sessão, abre ou sai.
import { carregarAdmin, entrarAdmin, NOMES_NIVEL, sairAdmin, useAdmin, useMotivoAdmin } from '~/composables/useAdmin'
import { noTauri } from '~/composables/useNucleo'

const admin = useAdmin()
const motivo = useMotivoAdmin()
const carregando = ref(true)
const ocupado = ref(false)
const erro = ref('')

onMounted(async () => {
  try {
    await carregarAdmin()
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
})

async function entrar() {
  ocupado.value = true
  erro.value = ''
  try {
    await entrarAdmin()
    await navigateTo('/admin')
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    ocupado.value = false
  }
}

async function sair() {
  ocupado.value = true
  erro.value = ''
  try {
    await sairAdmin()
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}

const problema = computed(() => erro.value || motivo.value)
</script>

<template>
  <section class="cartao secao">
    <h2 class="titulo">{{ t('Administração') }}</h2>
    <p v-if="carregando" class="apagado" role="status">{{ t('Carregando…') }}</p>

    <template v-else-if="admin">
      <div class="atual">
        <span class="selo">{{ t(NOMES_NIVEL[admin.nivel]) }}</span>
        <div class="dados">
          <strong>{{ admin.nome }}</strong>
          <span class="apagado pequeno">{{ t('O painel está em Admin, na barra lateral.') }}</span>
        </div>
      </div>
      <div class="acoes">
        <NuxtLink to="/admin" class="botao">{{ t('Abrir painel') }}</NuxtLink>
        <button type="button" class="botao-2" :disabled="ocupado" @click="sair">{{ ocupado ? t('Saindo…') : t('Sair do painel') }}</button>
      </div>
    </template>

    <template v-else>
      <p class="apagado">{{ t('Para a equipe do Ligeirinho: testes, keys, quem está online e avisos no Discord. A entrada usa a conta Minecraft logada ou, se ela não tiver acesso, o seu Discord vinculado.') }}</p>
      <button type="button" class="botao entrar" :disabled="ocupado || !noTauri()" @click="entrar">
        {{ ocupado ? t('Entrando…') : t('Entrar no painel de admin') }}
      </button>
    </template>

    <div v-if="problema" class="problema" role="alert">
      <p>{{ problema }}</p>
      <NuxtLink v-if="!admin" to="/configuracoes?secao=social">{{ t('Ver o vínculo do Discord') }}</NuxtLink>
    </div>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 22px; }
h2 { margin: 0; font-size: 20px; font-weight: 800; }
p { margin: 0; }
.atual { display: flex; align-items: center; gap: 16px; padding: 16px; background: var(--superficie-2); border-left: 3px solid var(--roxo); }
.selo { padding: 6px 12px; background: var(--roxo); color: #fff; font-weight: 800; font-style: italic; white-space: nowrap; }
.dados { display: flex; flex-direction: column; gap: 2px; }
.pequeno { font-size: 13px; }
.acoes { display: flex; gap: 12px; flex-wrap: wrap; }
.entrar { align-self: flex-start; }
.problema { display: flex; flex-direction: column; gap: 6px; color: #fca5a5; white-space: pre-line; overflow-wrap: anywhere; }
</style>
