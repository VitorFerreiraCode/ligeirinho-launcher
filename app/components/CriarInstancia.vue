<script setup lang="ts">
// Modal de criar instância (nome, ícone, loader e versão). Usado em Instâncias e em Mods e conteúdo.
import { LOADERS, criarInstancia, definirIcone, versoes, type Instancia, type Loader } from '~/composables/useInstancias'
import { blocos } from '~/lib/blocos'

const props = defineProps<{ aberto: boolean }>()
const emit = defineEmits<{ fechar: []; criada: [Instancia] }>()

const nome = ref('')
const loader = ref<Loader>('fabric')
const versao = ref('')
const lista = ref<string[]>([])
const carregando = ref(false)
const erro = ref('')
const salvando = ref(false)
const icone = ref('bloco:grama')
const iconeDados = ref<string | null>(null)

async function carregarVersoes() {
  carregando.value = true
  erro.value = ''
  try {
    lista.value = await versoes(loader.value)
    versao.value = lista.value[0] ?? ''
  } catch (e) {
    erro.value = t('Não deu para buscar as versões: {erro}', { erro: String(e) })
    lista.value = []
  } finally {
    carregando.value = false
  }
}
watch(loader, () => void carregarVersoes())

watch(
  () => props.aberto,
  (a) => {
    if (!a) return
    nome.value = ''
    loader.value = 'fabric'
    erro.value = ''
    const b = blocos()
    icone.value = `bloco:${b[Math.floor(Math.random() * b.length)]!.id}`
    iconeDados.value = null
    void carregarVersoes()
  },
  { immediate: true },
)

async function confirmar() {
  salvando.value = true
  erro.value = ''
  try {
    const i = await criarInstancia(nome.value, versao.value, loader.value)
    // O ícone é um passo à parte no núcleo; se falhar, a instância já existe e só fica com o padrão.
    try {
      await definirIcone(i.id, icone.value, iconeDados.value ?? undefined)
    } catch { /* mantém o ícone padrão */ }
    emit('criada', i)
  } catch (e) {
    erro.value = String(e)
  } finally {
    salvando.value = false
  }
}
</script>

<template>
  <Modal :aberto="aberto" :titulo="t('Criar instância')" largo @fechar="emit('fechar')">
    <form class="form" @submit.prevent="confirmar()">
      <label class="campo">{{ t('Nome') }}
        <input v-model="nome" type="text" maxlength="40" required :placeholder="t('Ex.: Survival da galera')" autofocus>
      </label>
      <fieldset class="campo">
        <legend>Loader</legend>
        <div class="loaders">
          <label v-for="l in LOADERS" :key="l.id" class="loader" :class="{ ativo: loader === l.id }">
            <input v-model="loader" type="radio" name="loader" :value="l.id">
            <span class="forte">{{ l.rotulo }}</span>
          </label>
        </div>
        <span class="apagado dica">{{ t(LOADERS.find((l) => l.id === loader)?.dica ?? '') }}</span>
      </fieldset>
      <label class="campo">{{ t('Versão do jogo') }}
        <select v-model="versao" :disabled="carregando || !lista.length">
          <option v-if="carregando" value="">{{ t('Carregando…') }}</option>
          <option v-for="v in lista" :key="v" :value="v">{{ v }}</option>
        </select>
      </label>
      <fieldset class="campo">
        <legend>{{ t('Ícone') }}</legend>
        <SeletorIcone v-model:icone="icone" v-model:dados="iconeDados" />
      </fieldset>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
      <button type="submit" hidden />
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="emit('fechar')">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="salvando || !nome.trim() || !versao" @click="confirmar()">{{ salvando ? t('Criando…') : t('Criar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.form { display: flex; flex-direction: column; gap: 16px; }
.campo { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--apagado); border: 0; padding: 0; margin: 0; }
.campo legend { padding: 0; margin-bottom: 6px; }
.campo input[type='text'], .campo select { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 15px; }
.campo input[type='text']:focus, .campo select:focus { border-color: var(--lilas); outline: none; }
.loaders { display: flex; gap: 8px; }
.loader { flex: 1; display: flex; align-items: center; justify-content: center; min-height: 44px; border: 1px solid var(--borda); background: var(--fundo); color: var(--texto); cursor: pointer; position: relative; }
.loader input { position: absolute; opacity: 0; pointer-events: none; }
.loader.ativo { border-color: var(--roxo); background: var(--superficie-2); }
.loader:focus-within { outline: 2px solid var(--lilas); outline-offset: 2px; }
.forte { font-weight: 600; font-size: 14px; }
.dica { font-size: 13px; margin-top: 6px; }
.erro { margin: 0; color: #fca5a5; font-size: 14px; }
</style>
