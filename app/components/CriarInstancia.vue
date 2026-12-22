<script setup lang="ts">
// Modal de criar instância (nome, ícone, loader e versão). Usado em Instâncias e em Mods e conteúdo.
import { LOADERS, criarInstancia, definirIcone, instalarLigeirinho, varianteLigeirinho, versoes, type Instancia, type Loader } from '~/composables/useInstancias'
import { blocos } from '~/lib/blocos'

const props = defineProps<{ aberto: boolean }>()
const emit = defineEmits<{ fechar: []; criada: [Instancia] }>()

// --- Ligeirinho na instância --------------------------------------------------------------
// verificando → disponivel (com o loader final) | indisponivel | falhou (sem manifesto).
type EstadoLigeirinho = { fase: 'verificando' } | { fase: 'disponivel'; loader: Loader } | { fase: 'indisponivel' } | { fase: 'falhou'; mensagem: string }
const ligeirinho = ref<EstadoLigeirinho>({ fase: 'verificando' })
const comLigeirinho = ref(true)
const instalando = ref(false)
const erroLigeirinho = ref('')
/** Instância já criada cujo Ligeirinho falhou: o botão principal passa a tentar só a instalação. */
const criadaSemMod = ref<Instancia | null>(null)
let consulta = 0

async function verificarLigeirinho() {
  const n = ++consulta
  if (!versao.value) return
  ligeirinho.value = { fase: 'verificando' }
  try {
    const alvo = await varianteLigeirinho(versao.value, loader.value)
    if (n !== consulta) return
    ligeirinho.value = alvo ? { fase: 'disponivel', loader: alvo } : { fase: 'indisponivel' }
    comLigeirinho.value = !!alvo
  } catch (e) {
    if (n !== consulta) return
    ligeirinho.value = { fase: 'falhou', mensagem: String(e) }
    comLigeirinho.value = false
  }
}
const textoLigeirinho = computed(() => {
  const l = ligeirinho.value
  switch (l.fase) {
    case 'verificando': return t('Procurando a versão do Ligeirinho…')
    case 'indisponivel': return t('O Ligeirinho ainda não tem versão para o Minecraft {v}', { v: versao.value })
    case 'falhou': return t('Não deu para ver se há Ligeirinho para esta versão: {erro}', { erro: l.mensagem })
    case 'disponivel':
      return l.loader !== loader.value
        ? t('A instância passa a usar o Fabric para rodar o Ligeirinho. Dependências (como a Fabric API) entram junto.')
        : t('O jar é conferido antes de entrar. Dependências (como a Fabric API) entram junto.')
  }
  return ''
})

async function instalarNa(i: Instancia) {
  instalando.value = true
  erroLigeirinho.value = ''
  try {
    emit('criada', await instalarLigeirinho(i.id))
    criadaSemMod.value = null
  } catch (e) {
    criadaSemMod.value = i
    erroLigeirinho.value = t('A instância foi criada, mas o Ligeirinho não entrou: {erro}', { erro: String(e) })
  } finally {
    instalando.value = false
  }
}

function fechar() {
  if (criadaSemMod.value) emit('criada', criadaSemMod.value)
  else emit('fechar')
}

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
watch([versao, loader], () => void verificarLigeirinho())

watch(
  () => props.aberto,
  (a) => {
    if (!a) return
    nome.value = ''
    loader.value = 'fabric'
    erro.value = ''
    erroLigeirinho.value = ''
    criadaSemMod.value = null
    comLigeirinho.value = true
    const b = blocos()
    icone.value = `bloco:${b[Math.floor(Math.random() * b.length)]!.id}`
    iconeDados.value = null
    void carregarVersoes()
  },
  { immediate: true },
)

async function confirmar() {
  if (criadaSemMod.value) return instalarNa(criadaSemMod.value)
  salvando.value = true
  erro.value = ''
  try {
    const i = await criarInstancia(nome.value, versao.value, loader.value)
    // O ícone é um passo à parte no núcleo; se falhar, a instância já existe e só fica com o padrão.
    try {
      await definirIcone(i.id, icone.value, iconeDados.value ?? undefined)
    } catch { /* mantém o ícone padrão */ }
    if (comLigeirinho.value && ligeirinho.value.fase === 'disponivel') await instalarNa(i)
    else emit('criada', i)
  } catch (e) {
    erro.value = String(e)
  } finally {
    salvando.value = false
  }
}
</script>

<template>
  <Modal :aberto="aberto" :titulo="t('Criar instância')" largo @fechar="fechar()">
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
        <Seletor v-model="versao" :desativado="carregando || !lista.length" :vazio="carregando ? t('Carregando…') : ''" :opcoes="lista.map((v) => ({ valor: v, rotulo: v }))" />
      </label>
      <fieldset class="campo">
        <legend>{{ t('Ícone') }}</legend>
        <SeletorIcone v-model:icone="icone" v-model:dados="iconeDados" />
      </fieldset>
      <label class="opcao-mod" :class="{ desativada: ligeirinho.fase !== 'disponivel' }">
        <input v-model="comLigeirinho" type="checkbox" :disabled="ligeirinho.fase !== 'disponivel' || salvando || instalando || !!criadaSemMod" aria-describedby="dica-ligeirinho">
        <span class="texto-mod">
          <span class="forte">{{ t('Instalar o Ligeirinho') }}</span>
          <span id="dica-ligeirinho" class="apagado dica-mod" aria-live="polite">{{ textoLigeirinho }}</span>
        </span>
      </label>
      <p v-if="instalando" class="apagado status-mod" role="status">{{ t('Instalando o Ligeirinho…') }}</p>
      <p v-if="erroLigeirinho" class="erro" role="alert">{{ erroLigeirinho }}</p>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
      <button type="submit" hidden />
    </form>
    <template #botoes>
      <button type="button" class="botao-2" :disabled="instalando" @click="fechar()">{{ criadaSemMod ? t('Fechar') : t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="salvando || instalando || !nome.trim() || !versao" @click="confirmar()">
        {{ instalando ? t('Instalando…') : salvando ? t('Criando…') : criadaSemMod ? t('Tentar de novo') : t('Criar') }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.form { display: flex; flex-direction: column; gap: 16px; }
.campo { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--apagado); border: 0; padding: 0; margin: 0; }
.campo legend { padding: 0; margin-bottom: 6px; }
.campo input[type='text'], .campo select { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 15px; }
.campo input[type='text']:focus, .campo select:focus { border-color: var(--lilas); outline: none; }
.loaders { display: flex; flex-wrap: wrap; gap: 8px; }
.loader { flex: 1 1 90px; display: flex; align-items: center; justify-content: center; min-height: 44px; border: 1px solid var(--borda); background: var(--fundo); color: var(--texto); cursor: pointer; position: relative; }
.loader input { position: absolute; opacity: 0; pointer-events: none; }
.loader.ativo { border-color: var(--roxo); background: var(--superficie-2); }
.loader:focus-within { outline: 2px solid var(--lilas); outline-offset: 2px; }
.forte { font-weight: 600; font-size: 14px; }
.dica { font-size: 13px; margin-top: 6px; }
.erro { margin: 0; color: #fca5a5; font-size: 14px; }
.opcao-mod { display: flex; align-items: flex-start; gap: 12px; padding: 12px; border: 1px solid var(--borda); background: var(--fundo); color: var(--texto); cursor: pointer; }
.opcao-mod:focus-within { outline: 2px solid var(--lilas); outline-offset: 2px; }
.opcao-mod input { width: 18px; height: 18px; margin: 2px 0 0; accent-color: var(--roxo); flex: none; }
.opcao-mod.desativada { cursor: default; }
.opcao-mod.desativada .forte { color: var(--apagado); }
.texto-mod { display: flex; flex-direction: column; gap: 4px; }
.dica-mod { font-size: 13px; }
.status-mod { margin: 0; font-size: 14px; }
</style>
