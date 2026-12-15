<script setup lang="ts">
import { ativarConta, cancelarLogin, carregarContas, entrar, removerConta, useContas } from '~/composables/useContas'
import { noTauri } from '~/composables/useNucleo'

const contas = useContas()
const noApp = ref(false)
const confirmando = ref<string | null>(null)
const copiado = ref(false)
const erroAcao = ref('')

onMounted(() => {
  noApp.value = noTauri()
  if (noApp.value && !contas.value.carregada) void carregarContas()
})

const ocupado = computed(() => contas.value.login !== 'parado')

async function acao(f: () => Promise<unknown>) {
  erroAcao.value = ''
  try { await f() } catch (e) { erroAcao.value = String(e) }
}

async function remover(id: string) {
  if (confirmando.value !== id) {
    confirmando.value = id
    return
  }
  confirmando.value = null
  await acao(() => removerConta(id))
}

async function copiarCodigo() {
  if (!contas.value.codigo) return
  await navigator.clipboard.writeText(contas.value.codigo.userCode)
  copiado.value = true
  setTimeout(() => (copiado.value = false), 2000)
}
</script>

<template>
  <Cabecalho :titulo="t('Contas')" :sub="t('Entre com a conta Microsoft que tem o Minecraft: Java Edition.')" />

  <section class="cartao entrar">
    <div v-if="contas.login === 'parado'" class="linha">
      <div>
        <h2 class="titulo">{{ contas.lista.length ? t('Adicionar outra conta') : t('Entrar com a Microsoft') }}</h2>
        <p class="apagado">{{ t('O login abre no seu navegador. A senha fica com a Microsoft; o Ligeirinho guarda só os tokens, cifrados.') }}</p>
      </div>
      <div class="botoes">
        <button type="button" class="botao" :disabled="!noApp" @click="entrar('navegador')">{{ t('Entrar com a Microsoft') }}</button>
        <button type="button" class="botao-2" :disabled="!noApp" @click="entrar('codigo')">{{ t('Entrar com código') }}</button>
      </div>
    </div>

    <div v-else-if="contas.login === 'navegador'" class="linha" aria-live="polite">
      <div>
        <h2 class="titulo">{{ t('Termine o login no navegador') }}</h2>
        <p class="apagado">{{ t('Abrimos a página da Microsoft. Quando terminar, volte aqui. Se a página não abriu, cancele e use "Entrar com código".') }}</p>
      </div>
      <button type="button" class="botao-2" @click="cancelarLogin()">{{ t('Cancelar') }}</button>
    </div>

    <div v-else class="linha" aria-live="polite">
      <div v-if="contas.codigo">
        <h2 class="titulo">{{ t('Digite este código na página da Microsoft') }}</h2>
        <p class="codigo titulo">{{ contas.codigo.userCode }}</p>
        <p class="apagado">{{ t('A página {url} abriu no navegador. Ela também funciona no celular.', { url: contas.codigo.verificationUri }) }}</p>
      </div>
      <div v-else>
        <h2 class="titulo">{{ t('Pedindo um código à Microsoft…') }}</h2>
      </div>
      <div class="botoes">
        <button v-if="contas.codigo" type="button" class="botao" @click="copiarCodigo()">{{ copiado ? t('Copiado!') : t('Copiar código') }}</button>
        <button type="button" class="botao-2" @click="cancelarLogin()">{{ t('Cancelar') }}</button>
      </div>
    </div>

    <LinkLogin v-if="ocupado" origem="microsoft" />
    <p v-if="contas.erro || erroAcao" class="erro" role="alert">{{ contas.erro || erroAcao }}</p>
    <p v-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para entrar.') }}</p>
  </section>

  <section v-if="contas.lista.length" class="cartao lista">
    <h2 class="titulo">{{ t('Suas contas') }}</h2>
    <ul>
      <li v-for="c in contas.lista" :key="c.id" :class="{ ativa: c.ativa }">
        <CabecaSkin :skin="c.skin" :tamanho="44" />
        <div class="nome">
          <strong>{{ c.nome }}</strong>
          <span v-if="c.ativa" class="rotulo">{{ t('Em uso') }}</span>
        </div>
        <div class="botoes">
          <button v-if="!c.ativa" type="button" class="botao-2" :disabled="ocupado" @click="acao(() => ativarConta(c.id))">{{ t('Usar esta') }}</button>
          <button type="button" class="botao-2 perigo" :disabled="ocupado" @click="remover(c.id)" @blur="confirmando = null">
            {{ confirmando === c.id ? t('Confirmar remoção') : t('Remover') }}
          </button>
        </div>
      </li>
    </ul>
  </section>

  <PainelSkin v-if="noApp" />
</template>

<style scoped>
.entrar { padding: 28px; display: flex; flex-direction: column; gap: 16px; }
.linha { display: flex; justify-content: space-between; align-items: center; gap: 24px; flex-wrap: wrap; }
h2 { margin: 0; font-size: 22px; font-weight: 800; }
.linha p { margin: 6px 0 0; max-width: 620px; line-height: 1.5; }
.botoes { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
.codigo { margin: 12px 0 4px !important; font-size: 44px; letter-spacing: 6px; color: var(--claro); user-select: all; }
.erro { margin: 0; color: #fca5a5; }
.lista { padding: 28px; }
.lista ul { list-style: none; margin: 16px 0 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
.lista li { display: flex; align-items: center; gap: 16px; padding: 12px 16px; background: var(--menu); border: 1px solid var(--borda); }
.lista li.ativa { border-color: var(--roxo); }
.nome { flex: 1; display: flex; align-items: center; gap: 14px; }
.nome strong { font-size: 16px; }
.perigo:hover { border-color: #f87171; color: #fca5a5; }
</style>
