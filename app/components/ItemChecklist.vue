<script setup lang="ts">
// Um item do checklist de teste: três opções e, se não estiver funcionando, o relato com print.
import { haQuanto } from '~/composables/useInstancias'
import { OPCOES_RELATO, type ItemDoTeste, type RascunhoItem, type StatusRelato } from '~/composables/useTester'

const props = defineProps<{ item: ItemDoTeste; desativado?: boolean; erro?: string }>()
const rascunho = defineModel<RascunhoItem>({ required: true })

const PRINT_MAX = 8 * 1024 * 1024
const TIPOS = ['image/png', 'image/jpeg', 'image/webp']

const id = useId()
const arquivo = ref<HTMLInputElement | null>(null)
const erroPrint = ref('')
const pergunta = computed(() => OPCOES_RELATO.find((o) => o.id === rascunho.value.status)?.pergunta)
const enviado = computed(() => OPCOES_RELATO.find((o) => o.id === props.item.meuRelato?.status))

const mudar = (m: Partial<RascunhoItem>) => (rascunho.value = { ...rascunho.value, ...m })

function escolherPrint(e: Event) {
  const campo = e.target as HTMLInputElement
  const f = campo.files?.[0]
  campo.value = '' // escolher o mesmo arquivo de novo também conta
  if (!f) return
  erroPrint.value = ''
  if (!TIPOS.includes(f.type)) {
    erroPrint.value = t('O print precisa ser uma imagem PNG, JPG ou WebP.')
    return
  }
  if (f.size > PRINT_MAX) {
    erroPrint.value = t('O print passou de 8 MB.')
    return
  }
  const leitor = new FileReader()
  leitor.onload = () => mudar({ print: String(leitor.result), nomePrint: f.name })
  leitor.onerror = () => (erroPrint.value = t('Não deu para ler a imagem.'))
  leitor.readAsDataURL(f)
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
      <input ref="arquivo" type="file" :accept="TIPOS.join(',')" hidden @change="escolherPrint">
      <p v-if="erroPrint" class="erro" role="alert">{{ erroPrint }}</p>
    </template>

    <div v-if="enviado" class="enviado">
      <p class="apagado pequeno">
        {{ t('Você enviou: {resposta}', { resposta: t(enviado.rotulo) }) }}<template v-if="item.meuRelato?.em"> · {{ haQuanto(item.meuRelato.em) }}</template>
      </p>
      <p v-if="item.meuRelato?.mensagem" class="texto-enviado">{{ item.meuRelato.mensagem }}</p>
    </div>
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
.enviado { display: flex; flex-direction: column; gap: 6px; }
.texto-enviado { padding: 10px 12px; background: var(--fundo); font-size: 14px; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; }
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
