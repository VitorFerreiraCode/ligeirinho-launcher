<script setup lang="ts">
// "Relatar um bug": título, descrição, print e log opcionais. Vai para a API do Ligeirinho.
import { noTauri } from '~/composables/useNucleo'
import { lerPrint, PRINT_TIPOS, relatarBug, useRelatarBug, type Bug } from '~/composables/useSuporte'

const aberto = useRelatarBug()
const id = useId()
const bug = reactive<Bug>({ titulo: '', descricao: '', onde: 'launcher', print: null, enviarLog: true })
const nomePrint = ref('')
const arquivo = ref<HTMLInputElement | null>(null)
const enviando = ref(false)
const enviado = ref(false)
const erro = ref('')

async function escolherPrint(e: Event) {
  const campo = e.target as HTMLInputElement
  const f = campo.files?.[0]
  campo.value = '' // escolher o mesmo arquivo de novo também conta
  if (!f) return
  erro.value = ''
  try {
    bug.print = await lerPrint(f)
    nomePrint.value = f.name
  } catch (falha) {
    erro.value = String(falha)
  }
}
function removerPrint() {
  bug.print = null
  void nextTick(() => document.getElementById(`${id}-anexar`)?.focus())
}

async function enviar() {
  if (enviando.value) return
  erro.value = ''
  if (!noTauri()) {
    erro.value = t('Abra pelo app para enviar.')
    return
  }
  enviando.value = true
  try {
    await relatarBug({ ...bug })
    enviado.value = true
  } catch (e) {
    erro.value = String(e)
  } finally {
    enviando.value = false
  }
}
</script>

<template>
  <Modal :aberto="aberto" :titulo="t('Relatar um bug')" largo @fechar="aberto = false">
    <p v-if="enviado" class="ok" role="status">{{ t('Relato enviado. Obrigado por ajudar a corrigir!') }}</p>
    <form v-else :id="id" class="form" @submit.prevent="enviar">
      <fieldset class="onde">
        <legend>{{ t('Onde acontece?') }}</legend>
        <label><input v-model="bug.onde" type="radio" :name="`${id}-onde`" value="launcher"> {{ t('No launcher') }}</label>
        <label><input v-model="bug.onde" type="radio" :name="`${id}-onde`" value="jogo"> {{ t('No jogo') }}</label>
      </fieldset>
      <label class="campo-form">
        <span>{{ t('Título do bug') }}</span>
        <input v-model="bug.titulo" class="texto" type="text" maxlength="120" required :placeholder="t('Ex.: o botão Jogar não responde')">
      </label>
      <label class="campo-form">
        <span>{{ t('O que aconteceu?') }}</span>
        <textarea v-model="bug.descricao" class="texto" rows="5" maxlength="4000" required :placeholder="t('O que você fez, o que esperava e o que aconteceu.')" />
      </label>
      <div v-if="bug.print" class="print">
        <img :src="bug.print" :alt="t('Prévia do print')">
        <span class="apagado nome">{{ nomePrint }}</span>
        <button type="button" class="botao-2" @click="removerPrint">{{ t('Remover') }}</button>
      </div>
      <button v-else :id="`${id}-anexar`" type="button" class="botao-2 auto" @click="arquivo?.click()">{{ t('Anexar print') }}</button>
      <input ref="arquivo" type="file" :accept="PRINT_TIPOS.join(',')" hidden @change="escolherPrint">
      <label class="marcar">
        <input v-model="bug.enviarLog" type="checkbox">
        <span>{{ bug.onde === 'jogo' ? t('Enviar também o log da última partida') : t('Enviar também o log do launcher') }}
          <small class="apagado">{{ t('Tokens, UUIDs, IPs e a sua pasta de usuário saem antes. O chat que estiver no log vai junto.') }}</small></span>
      </label>
      <p class="apagado pequeno">{{ t('Vão junto a versão do launcher, o seu sistema e, se você entrou, a sua conta. No jogo, também a versão e o loader da última instância jogada.') }}</p>
    </form>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="aberto = false">{{ enviado ? t('Fechar') : t('Cancelar') }}</button>
      <button v-if="!enviado" type="submit" class="botao" :form="id" :disabled="enviando">{{ enviando ? t('Enviando…') : t('Enviar relato') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.form { display: flex; flex-direction: column; gap: 14px; }
.onde { display: flex; flex-wrap: wrap; gap: 8px 20px; margin: 0; padding: 0; border: 0; }
.onde legend { padding: 0; margin-bottom: 6px; }
.onde label { display: flex; align-items: center; gap: 8px; cursor: pointer; }
.onde input, .marcar input { margin: 0; accent-color: var(--roxo); }
.campo-form { display: flex; flex-direction: column; gap: 6px; }
.texto { width: 100%; padding: 10px 12px; background: var(--fundo); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; resize: vertical; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.print { display: flex; align-items: center; gap: 12px; }
.print img { width: 128px; height: 72px; object-fit: cover; border: 1px solid var(--borda-forte); }
.nome { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
.auto { align-self: flex-start; }
.marcar { display: flex; align-items: flex-start; gap: 10px; cursor: pointer; }
.marcar input { margin-top: 4px; }
.marcar small { display: block; font-size: 13px; }
.pequeno { font-size: 13px; }
.ok { color: #86efac; }
.erro { margin-top: 12px !important; color: #fca5a5; }
</style>
