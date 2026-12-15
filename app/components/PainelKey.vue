<script setup lang="ts">
// Configurações › Ativar key: um campo para qualquer key, com os selos e o premium da conta.
import { ativarKey, textoPremium, useConta } from '~/composables/useConta'
import { contaAtiva, useContas } from '~/composables/useContas'
import { noTauri } from '~/composables/useNucleo'
import { carregarTester, sairTester, useTester } from '~/composables/useTester'

const conta = useConta()
const contas = useContas()
const tester = useTester()
const ativa = computed(() => contaAtiva(contas.value))
/** Acesso de antes das contas: só ele dá para desligar daqui (o cargo é da conta). */
const testerAntigo = computed(() => !!tester.value && !conta.value?.cargos.includes('tester'))

const key = ref('')
const enviando = ref(false)
const erro = ref('')
const liberado = ref('')

async function ativar() {
  enviando.value = true
  erro.value = ''
  liberado.value = ''
  try {
    liberado.value = await ativarKey(key.value)
    key.value = ''
    await carregarTester().catch(() => {})
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    enviando.value = false
  }
}

async function sair() {
  erro.value = ''
  liberado.value = ''
  try {
    await sairTester()
  } catch (e) {
    erro.value = String(e)
  }
}
</script>

<template>
  <section class="cartao secao">
    <h2 class="titulo">{{ t('Ativar key') }}</h2>

    <div v-if="ativa" class="atual">
      <CabecaSkin :skin="ativa.skin" :tamanho="40" />
      <div class="dados">
        <strong>{{ ativa.nome }}</strong>
        <span class="apagado pequeno">{{ conta ? textoPremium(conta.premium) : t('Sem conexão com a sua conta do Ligeirinho agora.') }}</span>
        <SelosConta v-if="conta" :selos="conta.selos" />
      </div>
    </div>

    <form v-if="ativa" class="form" @submit.prevent="ativar">
      <label class="campo-form">
        <span>{{ t('Key') }}</span>
        <input
          v-model.trim="key" class="texto mono" autocomplete="off" spellcheck="false" maxlength="128" aria-describedby="ajuda-key"
          :aria-invalid="!!erro"
        >
        <small id="ajuda-key" class="apagado">{{ t('Serve para qualquer key da equipe: tester, Premium ou cargo. Ela fica presa à conta acima.') }}</small>
      </label>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
      <p v-if="liberado" class="ok" role="status">{{ liberado }}</p>
      <button type="submit" class="botao" :disabled="enviando || !key">{{ enviando ? t('Ativando…') : t('Ativar key') }}</button>
    </form>
    <template v-else-if="noTauri()">
      <p class="apagado">{{ t('Entre com a sua conta do Minecraft para ativar uma key.') }}</p>
      <NuxtLink to="/contas" class="botao auto">{{ t('Entrar') }}</NuxtLink>
    </template>

    <div v-if="tester" class="tester">
      <p class="apagado pequeno">{{ t('Você vê os testes abertos em Testes, na barra lateral, e o launcher recebe as versões de teste.') }}</p>
      <div class="acoes">
        <NuxtLink to="/testes" class="botao-2">{{ t('Ver testes') }}</NuxtLink>
        <button v-if="testerAntigo" type="button" class="botao-2" @click="sair">{{ t('Sair do modo tester') }}</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 22px; }
p { margin: 0; }
.atual { display: flex; align-items: center; gap: 16px; padding: 16px; background: var(--superficie-2); border-left: 3px solid var(--roxo); }
.dados { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.pequeno { font-size: 13px; }
.form { display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
.campo-form { display: flex; flex-direction: column; gap: 6px; width: 100%; max-width: 420px; }
.texto { width: 100%; padding: 10px 12px; background: var(--superficie-2); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.mono { font-family: ui-monospace, monospace; letter-spacing: 1px; }
.auto { align-self: flex-start; }
.tester { display: flex; flex-direction: column; gap: 12px; padding-top: 22px; border-top: 1px solid var(--borda); }
.acoes { display: flex; gap: 12px; flex-wrap: wrap; }
.erro { color: #fca5a5; }
.ok { color: #4ade80; }
</style>
