<script setup lang="ts">
// Configurações › Acesso de tester: resgata a key uma vez; com acesso, mostra o nome e permite sair.
import { haQuanto } from '~/composables/useInstancias'
import { ativarTester, carregarTester, sairTester, useTester } from '~/composables/useTester'

const tester = useTester()
const carregando = ref(true)
const key = ref('')
const enviando = ref(false)
const erro = ref('')
const ativado = ref(false)

onMounted(async () => {
  try {
    await carregarTester()
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
})

async function ativar() {
  enviando.value = true
  erro.value = ''
  ativado.value = false
  try {
    await ativarTester(key.value)
    key.value = ''
    ativado.value = true
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    enviando.value = false
  }
}

async function sair() {
  erro.value = ''
  ativado.value = false
  try {
    await sairTester()
  } catch (e) {
    erro.value = String(e)
  }
}
</script>

<template>
  <section class="cartao secao">
    <h2 class="titulo">{{ t('Acesso de tester') }}</h2>
    <p v-if="carregando" class="apagado">{{ t('Carregando…') }}</p>

    <template v-else-if="tester">
      <div class="atual">
        <span class="selo">{{ t('Tester') }}</span>
        <div class="dados">
          <strong>{{ tester.nome }}</strong>
          <span class="apagado pequeno">
            {{ t('Você vê os testes abertos em Testes, na barra lateral, e o launcher recebe as versões de teste.') }}
            <template v-if="tester.desde"> · {{ t('ativado {quando}', { quando: haQuanto(tester.desde) }) }}</template>
          </span>
        </div>
      </div>
      <p v-if="ativado" class="ok" role="status">{{ t('Acesso de tester ativado. Bem-vindo!') }}</p>
      <div class="acoes">
        <NuxtLink to="/testes" class="botao">{{ t('Ver testes') }}</NuxtLink>
        <button type="button" class="botao-2" @click="sair">{{ t('Sair do modo tester') }}</button>
      </div>
    </template>

    <form v-else class="form" @submit.prevent="ativar">
      <p class="apagado">{{ t('Recebeu uma key de tester da equipe? Cole aqui para testar versões novas antes de todo mundo.') }}</p>
      <label class="campo-form">
        <span>{{ t('Key de tester') }}</span>
        <input v-model.trim="key" class="texto mono" autocomplete="off" spellcheck="false" maxlength="128" :aria-invalid="!!erro">
      </label>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
      <button type="submit" class="botao" :disabled="enviando || !key">
        {{ enviando ? t('Ativando…') : t('Ativar acesso de tester') }}
      </button>
    </form>
    <p v-if="tester && erro" class="erro" role="alert">{{ erro }}</p>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 22px; }
p { margin: 0; }
.atual { display: flex; align-items: center; gap: 16px; padding: 16px; background: var(--superficie-2); border-left: 3px solid var(--roxo); }
.selo { padding: 6px 12px; background: var(--roxo); color: #fff; font-weight: 800; font-style: italic; white-space: nowrap; }
.dados { display: flex; flex-direction: column; gap: 2px; }
.pequeno { font-size: 13px; }
.acoes { display: flex; gap: 12px; flex-wrap: wrap; }
.form { display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
.campo-form { display: flex; flex-direction: column; gap: 6px; width: 100%; max-width: 420px; }
.texto { width: 100%; padding: 10px 12px; background: var(--superficie-2); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.mono { font-family: ui-monospace, monospace; letter-spacing: 1px; }
.erro { color: #fca5a5; }
.ok { color: #4ade80; }
</style>
