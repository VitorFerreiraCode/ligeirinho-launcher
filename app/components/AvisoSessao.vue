<script setup lang="ts">
// Aviso quando a conta do Ligeirinho entrou em outro computador, já está em 2 computadores ou
// quando este computador saiu da lista da conta.
import { entrarDeNovo, useConta } from '~/composables/useConta'
import { haQuanto } from '~/composables/useInstancias'
import { lerBloqueio, useBloqueioSessao, usarAqui } from '~/composables/useSessaoApi'

const bloqueio = useBloqueioSessao()
const conta = useConta()
const saiuDaLista = computed(() => conta.value?.dispositivo?.ativo === false)
const erroEntrar = ref('')
const escolhendo = ref(false)
const escolhido = ref('')
const ocupado = ref(false)
const erro = ref('')

let relogio: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  void lerBloqueio()
  relogio = setInterval(() => void lerBloqueio(), 5000)
})
onBeforeUnmount(() => clearInterval(relogio))

const lista = computed(() => (bloqueio.value?.tipo === 'limite' ? bloqueio.value.dispositivos : []))

async function usar(substituir?: string) {
  ocupado.value = true
  erro.value = ''
  try {
    await usarAqui(substituir)
    escolhendo.value = false
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}

async function voltarParaLista() {
  ocupado.value = true
  erroEntrar.value = ''
  try {
    await entrarDeNovo()
  } catch (e) {
    erroEntrar.value = String(e)
  } finally {
    ocupado.value = false
  }
}

function abrirEscolha() {
  escolhido.value = lista.value[lista.value.length - 1]?.id ?? ''
  escolhendo.value = true
}
</script>

<template>
  <div v-if="saiuDaLista" class="aviso-sessao" role="status">
    <span>{{ t('Este computador saiu da sua lista porque você entrou em um sexto. Entre de novo para usar os benefícios aqui.') }}</span>
    <span class="acoes">
      <button type="button" class="botao-2 pequeno" :disabled="ocupado" @click="voltarParaLista()">{{ t('Entrar neste computador') }}</button>
    </span>
    <p v-if="erroEntrar" class="erro" role="alert">{{ erroEntrar }}</p>
  </div>

  <div v-if="bloqueio" class="aviso-sessao" role="status">
    <span v-if="bloqueio.tipo === 'outroComputador'">
      {{ t('Sua conta entrou em outro computador. Amigos, cosméticos e Premium ficaram desligados aqui.') }}
    </span>
    <span v-else>{{ t('Sua conta já está em 2 computadores. Desconecte um para usar este.') }}</span>
    <span class="acoes">
      <button v-if="bloqueio.tipo === 'outroComputador'" type="button" class="botao-2 pequeno" :disabled="ocupado" @click="usar()">
        {{ t('Usar neste computador') }}
      </button>
      <button v-else type="button" class="botao-2 pequeno" @click="abrirEscolha()">{{ t('Escolher qual desconectar') }}</button>
    </span>
    <p v-if="erro && !escolhendo" class="erro">{{ erro }}</p>
  </div>

  <Modal :aberto="escolhendo" :titulo="t('Desconectar um computador')" @fechar="escolhendo = false">
    <p class="apagado">{{ t('A conta fica em até 2 computadores e só um usa por vez. O que você desconectar precisa entrar de novo para voltar, e aí ocupa a vaga de outro.') }}</p>
    <div class="opcoes" role="radiogroup">
      <label v-for="d in lista" :key="d.id" class="opcao">
        <input v-model="escolhido" type="radio" name="computador" :value="d.id">
        <span><strong>{{ d.nome }}</strong><small v-if="d.vistoEm" class="apagado"> · {{ t('usado {quando}', { quando: haQuanto(d.vistoEm) }) }}</small></span>
      </label>
    </div>
    <p v-if="erro" class="erro">{{ erro }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="escolhendo = false">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="!escolhido || ocupado" @click="usar(escolhido)">{{ t('Desconectar e usar aqui') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.aviso-sessao { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; padding: 12px 16px; margin-bottom: 16px; background: #2a1414; border: 1px solid #7f1d1d; font-size: 14px; }
.acoes { margin-left: auto; display: flex; gap: 8px; }
.erro { width: 100%; margin: 0; color: #fca5a5; font-size: 13px; }
.opcoes { display: flex; flex-direction: column; gap: 6px; margin: 16px 0; }
.opcao { display: flex; align-items: center; gap: 10px; padding: 10px 12px; background: var(--superficie-2); cursor: pointer; }
.opcao input { accent-color: var(--roxo); }
</style>
