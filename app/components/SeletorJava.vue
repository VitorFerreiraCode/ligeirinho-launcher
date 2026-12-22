<script setup lang="ts">
// Escolha do Java: o automático, os achados no computador que servem (pela faixa) ou um caminho
// digitado, que o núcleo confere antes de aceitar.
import { inspecionarJava, textoFaixa, textoOrigem, type JavaEncontrado } from '~/composables/useJava'
import { aceita, caminhoCurto, type Faixa } from '~/lib/java'

const props = defineProps<{ javas: JavaEncontrado[]; faixa: Faixa; rotulo: string; automatico: string }>()
const modelo = defineModel<string | null>({ required: true })

const OUTRO = '__outro'
const digitando = ref(false)
const digitado = ref('')
const erro = ref('')
const conferindo = ref(false)

const servem = computed(() => props.javas.filter((j) => aceita(props.faixa, j.maior)))
const opcoes = computed(() => {
  const l = [{ valor: '', rotulo: props.automatico, detalhe: t('o Ligeirinho baixa e atualiza') }]
  for (const j of servem.value) l.push({ valor: j.caminho, rotulo: `Java ${j.versao}${j.fornecedor ? ` · ${j.fornecedor}` : ''}`, detalhe: `${caminhoCurto(j.caminho)} · ${textoOrigem(j.origem)}` })
  if (modelo.value && !servem.value.some((j) => j.caminho === modelo.value)) l.push({ valor: modelo.value, rotulo: caminhoCurto(modelo.value), detalhe: t('escolhido por você') })
  l.push({ valor: OUTRO, rotulo: t('Outro Java…'), detalhe: t('digite o caminho do executável ou da pasta') })
  return l
})
const valor = computed({
  get: () => (digitando.value ? OUTRO : (modelo.value ?? '')),
  set: (v: string | undefined) => {
    erro.value = ''
    if (v === OUTRO) {
      digitando.value = true
      digitado.value = modelo.value ?? ''
      return
    }
    digitando.value = false
    modelo.value = v || null
  },
})

async function conferir() {
  erro.value = ''
  conferindo.value = true
  try {
    const j = await inspecionarJava(digitado.value)
    if (!aceita(props.faixa, j.maior)) {
      erro.value = t('Esse é o Java {n}. Aqui precisa de {faixa}.', { n: j.maior, faixa: textoFaixa(props.faixa) })
      return
    }
    modelo.value = j.caminho
    digitando.value = false
  } catch (e) {
    erro.value = String(e)
  } finally {
    conferindo.value = false
  }
}
</script>

<template>
  <div class="seletor-java">
    <Seletor v-model="valor" :rotulo="rotulo" :opcoes="opcoes" />
    <form v-if="digitando" class="outro" @submit.prevent="conferir">
      <input v-model="digitado" type="text" class="texto" spellcheck="false" :aria-label="t('Caminho do Java')" placeholder="/usr/lib/jvm/java-21-openjdk/bin/java">
      <button type="submit" class="botao-2" :disabled="!digitado.trim() || conferindo">{{ conferindo ? t('Conferindo…') : t('Usar') }}</button>
    </form>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  </div>
</template>

<style scoped>
.seletor-java { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
.outro { display: flex; gap: 8px; }
.outro input { flex: 1; min-width: 0; background: var(--fundo); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 14px; }
.outro input:focus { border-color: var(--lilas); outline: none; }
.erro { margin: 0; color: #fca5a5; font-size: 13px; }
</style>
