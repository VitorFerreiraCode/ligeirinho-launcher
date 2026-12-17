<script setup lang="ts">
// Um item do checklist de teste: três opções, o relato com print se não estiver funcionando e a
// explicação de "Não entendi".
import { _t } from '~/composables/useIdioma'
import { lerPrint, PRINT_TIPOS } from '~/composables/useSuporte'
import { enviarDuvida, OPCOES_RELATO, type ItemDoTeste, type RascunhoItem, type StatusRelato } from '~/composables/useTester'

const props = defineProps<{ teste: string; item: ItemDoTeste; desativado?: boolean; erro?: string; salvo?: boolean }>()
const rascunho = defineModel<RascunhoItem>({ required: true })

const id = useId()
const arquivo = ref<HTMLInputElement | null>(null)
const erroPrint = ref('')
const pergunta = computed(() => OPCOES_RELATO.find((o) => o.id === rascunho.value.status)?.pergunta)

// --- Não entendi ------------------------------------------------------------
const explicando = ref(false)
const explicacao = computed(() => {
  const d = props.item.detalhes
  const partes = [
    { titulo: _t('O que foi feito'), texto: d?.feito },
    { titulo: _t('Para que serve'), texto: d?.objetivo },
    { titulo: _t('O que testar'), texto: d?.oQueTestar },
  ].filter((p) => p.texto)
  if (partes.length || d?.passos.length) return partes
  return [{ titulo: _t('O que conferir'), texto: props.item.descricao || t('Confira se funciona como o título descreve.') }]
})
const duvida = ref('')
const pedindo = ref(false)
const pedido = ref(false)
const erroDuvida = ref('')

async function pedirAjuda() {
  erroDuvida.value = ''
  pedindo.value = true
  try {
    await enviarDuvida(props.teste, props.item.id, duvida.value.trim())
    pedido.value = true
  } catch (e) {
    erroDuvida.value = String(e)
  } finally {
    pedindo.value = false
  }
}

const mudar = (m: Partial<RascunhoItem>) => (rascunho.value = { ...rascunho.value, ...m })

async function escolherPrint(e: Event) {
  const campo = e.target as HTMLInputElement
  const f = campo.files?.[0]
  campo.value = '' // escolher o mesmo arquivo de novo também conta
  if (!f) return
  erroPrint.value = ''
  try {
    mudar({ print: await lerPrint(f), nomePrint: f.name })
  } catch (erro) {
    erroPrint.value = String(erro)
  }
}

function removerPrint() {
  mudar({ print: null, nomePrint: '' })
  void nextTick(() => document.getElementById(`${id}-anexar`)?.focus())
}
</script>

<template>
  <fieldset class="item" :class="rascunho.status" :disabled="desativado" :aria-labelledby="`${id}-titulo`">
    <div class="cabeca">
      <h4 :id="`${id}-titulo`">{{ item.titulo }}</h4>
      <p v-if="item.descricao" class="apagado descricao">{{ item.descricao }}</p>
      <button type="button" class="botao-2 auto" :aria-expanded="explicando" :aria-controls="`${id}-explicacao`" @click="explicando = !explicando">
        {{ explicando ? t('Fechar explicação') : t('Não entendi') }}
      </button>
    </div>

    <div v-show="explicando" :id="`${id}-explicacao`" class="explicacao">
      <section v-for="p in explicacao" :key="p.titulo">
        <h5>{{ t(p.titulo) }}</h5>
        <p class="descricao">{{ p.texto }}</p>
      </section>
      <section v-if="item.detalhes?.passos.length">
        <h5>{{ t('Como testar') }}</h5>
        <ol class="passos">
          <li v-for="(passo, i) in item.detalhes.passos" :key="i">{{ passo }}</li>
        </ol>
      </section>
      <div class="duvida">
        <p v-if="pedido" class="ok" role="status">{{ t('Enviado, a equipe vai te explicar no canal.') }}</p>
        <template v-else>
          <label class="campo-form">
            <span>{{ t('O que ficou confuso? (opcional)') }}</span>
            <textarea v-model="duvida" class="texto" rows="2" maxlength="1000" :disabled="pedindo" />
          </label>
          <button type="button" class="botao-2 auto" :disabled="pedindo" @click="pedirAjuda">{{ pedindo ? t('Enviando…') : t('Ainda não entendi') }}</button>
          <small class="apagado">{{ t('A equipe recebe o seu pedido no canal de testes do Discord.') }}</small>
          <p v-if="erroDuvida" class="erro" role="alert">{{ erroDuvida }}</p>
        </template>
      </div>
    </div>

    <div class="opcoes">
      <label v-for="o in OPCOES_RELATO" :key="o.id" class="opcao" :class="[o.id, { marcada: rascunho.status === o.id }]">
        <input type="radio" :name="`${id}-status`" :value="o.id" :checked="rascunho.status === o.id" @change="mudar({ status: o.id as StatusRelato })">
        {{ t(o.rotulo) }}
      </label>
    </div>

    <template v-if="pergunta">
      <label class="campo-form">
        <span>{{ t(pergunta) }}</span>
        <textarea
          class="texto" rows="3" maxlength="2000" required :value="rascunho.mensagem" :data-invalido="erro ? '' : undefined" :aria-invalid="!!erro"
          :aria-describedby="erro ? `${id}-erro` : undefined" :placeholder="t('O que você fez, o que esperava e o que aconteceu.')"
          @input="mudar({ mensagem: ($event.target as HTMLTextAreaElement).value })"
        />
      </label>
      <p v-if="erro" :id="`${id}-erro`" class="erro" role="alert">{{ erro }}</p>

      <div v-if="rascunho.print" class="print">
        <img :src="rascunho.print" :alt="t('Prévia do print')">
        <span class="apagado pequeno nome">{{ rascunho.nomePrint }}</span>
        <button type="button" class="botao-2" @click="removerPrint">{{ t('Remover') }}</button>
      </div>
      <button v-else :id="`${id}-anexar`" type="button" class="botao-2 auto" @click="arquivo?.click()">{{ t('Anexar print') }}</button>
      <input ref="arquivo" type="file" :accept="PRINT_TIPOS.join(',')" hidden @change="escolherPrint">
      <p v-if="erroPrint" class="erro" role="alert">{{ erroPrint }}</p>
    </template>

    <p v-if="salvo" class="rascunho pequeno">{{ t('Rascunho salvo, ainda não enviado') }}</p>
  </fieldset>
</template>

<style scoped>
p { margin: 0; }
.item { min-width: 0; margin: 0; padding: 20px; display: flex; flex-direction: column; gap: 16px; background: var(--superficie-2); border: 0; border-left: 3px solid var(--borda-forte); }
.item.funcionando { border-left-color: #4ade80; }
.item.com_bug { border-left-color: #fbbf24; }
.item.nao_funciona { border-left-color: #f87171; }
.cabeca { display: flex; flex-direction: column; gap: 8px; }
h4 { margin: 0; font-size: 18px; line-height: 1.35; font-weight: 700; overflow-wrap: anywhere; }
.descricao { white-space: pre-line; overflow-wrap: anywhere; font-size: 14px; line-height: 1.55; }
.explicacao { display: flex; flex-direction: column; gap: 16px; padding: 16px; background: var(--fundo); }
h5 { margin: 0 0 4px; font-size: 14px; font-weight: 700; color: var(--lilas-claro); }
.passos { margin: 0; padding-left: 22px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.55; overflow-wrap: anywhere; }
.duvida { display: flex; flex-direction: column; gap: 8px; padding-top: 16px; border-top: 1px solid var(--borda); }
.duvida .texto { background: var(--superficie-2); }
.duvida small { font-size: 13px; }
.rascunho { color: #fcd34d; }
.ok { color: #4ade80; }
.pequeno { font-size: 13px; }
.opcoes { display: flex; flex-wrap: wrap; gap: 8px; }
.opcao { display: flex; align-items: center; gap: 8px; min-height: 40px; padding: 0 14px; border: 1px solid var(--borda-forte); font-size: 14px; cursor: pointer; }
.opcao:hover { border-color: var(--lilas); }
.opcao:focus-within { outline: 2px solid var(--roxo); outline-offset: 2px; }
.opcao input { margin: 0; accent-color: currentColor; }
.opcao.marcada { font-weight: 600; border-color: currentColor; }
.opcao.marcada.funcionando { color: #86efac; }
.opcao.marcada.com_bug { color: #fcd34d; }
.opcao.marcada.nao_funciona { color: #fca5a5; }
.item:disabled .opcao { opacity: 0.6; cursor: default; }
.campo-form { display: flex; flex-direction: column; gap: 6px; }
.texto { width: 100%; padding: 10px 12px; background: var(--fundo); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; resize: vertical; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.texto[aria-invalid='true'] { border-color: #f87171; }
.print { display: flex; align-items: center; gap: 12px; }
.print img { width: 128px; height: 72px; object-fit: cover; border: 1px solid var(--borda-forte); }
.nome { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.auto { align-self: flex-start; }
.erro { color: #fca5a5; }
</style>
