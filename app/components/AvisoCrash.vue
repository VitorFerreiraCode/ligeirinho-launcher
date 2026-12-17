<script setup lang="ts">
// O jogo fechou com erro: a causa em uma linha e o que fazer. O relatório só vai com o clique.
import { abrirPastaInstancia } from '~/composables/useInstancias'
import { enviarCrash, fecharCrash, useJogo } from '~/composables/useJogo'

const jogo = useJogo()
const aviso = computed(() => jogo.value.crash)
const envio = ref<'' | 'enviando' | 'enviado'>('')
const erro = ref('')
watch(aviso, () => {
  envio.value = ''
  erro.value = ''
})

async function enviar() {
  if (!aviso.value) return
  envio.value = 'enviando'
  erro.value = ''
  try {
    await enviarCrash(aviso.value.instancia, aviso.value.crash)
    envio.value = 'enviado'
  } catch (e) {
    envio.value = ''
    erro.value = String(e)
  }
}
const abrirPasta = () => aviso.value && abrirPastaInstancia(aviso.value.instancia).catch((e) => (erro.value = String(e)))
function verLog() {
  if (!aviso.value) return
  const { instancia, crash } = aviso.value
  fecharCrash()
  void navigateTo({ path: '/logs', query: { instancia, arquivo: crash.arquivo } })
}
</script>

<template>
  <Modal :aberto="!!aviso" :titulo="t('O jogo fechou com erro')" largo @fechar="fecharCrash()">
    <p v-if="aviso?.crash.resumo" class="causa"><code>{{ aviso.crash.resumo }}</code></p>
    <p>{{ t('Mods incompatíveis e pouca memória são as causas mais comuns.') }} <button type="button" class="link" @click="verLog">{{ t('Ver o que aconteceu') }}</button></p>
    <p class="apagado pequeno">{{ t('Ao enviar, vão o log do jogo, o relatório do crash, o seu sistema e as versões. Tokens, UUIDs, IPs e a sua pasta de usuário saem antes; o chat que estiver no log vai junto. Nada é enviado sem o seu clique.') }}</p>
    <p v-if="envio === 'enviado'" class="ok" role="status">{{ t('Enviado. Obrigado por ajudar a corrigir!') }}</p>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="fecharCrash()">{{ t('Fechar') }}</button>
      <button type="button" class="botao-2" @click="abrirPasta">{{ t('Abrir pasta') }}</button>
      <button v-if="envio !== 'enviado'" type="button" class="botao" :disabled="envio === 'enviando'" @click="enviar">{{ envio === 'enviando' ? t('Enviando…') : t('Enviar ao suporte') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
p + p { margin-top: 12px !important; }
.causa { max-height: 120px; overflow: auto; padding: 10px 12px; background: var(--fundo); border-left: 3px solid #f87171; }
.causa code { font-size: 13px; color: #fecaca; overflow-wrap: anywhere; }
.pequeno { font-size: 13px; }
.ok { color: #86efac; }
.erro { color: #fca5a5; }
.link { padding: 0; background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; }
</style>
