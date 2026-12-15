<script setup lang="ts">
// Link do login em andamento, para quando o navegador não abre sozinho.
import { abrirLinkLogin, useLinkLogin, type OrigemLogin } from '~/composables/useLinkLogin'

const props = defineProps<{ origem: OrigemLogin }>()

const links = useLinkLogin()
const link = computed(() => links.value[props.origem])
const campo = ref<HTMLInputElement | null>(null)
const copiado = ref(false)
const erro = ref('')
watch(() => link.value?.falha, (f) => (erro.value = f ?? ''), { immediate: true })

async function abrir() {
  erro.value = ''
  try {
    await abrirLinkLogin(props.origem)
  } catch (e) {
    erro.value = String(e)
  }
}

async function copiar() {
  if (!link.value) return
  try {
    await navigator.clipboard.writeText(link.value.url)
    copiado.value = true
    setTimeout(() => (copiado.value = false), 2000)
  } catch {
    campo.value?.select() // sem acesso à área de transferência: deixa pronto para o Ctrl+C
  }
}
</script>

<template>
  <div v-if="link" class="link-login">
    <p v-if="erro" class="erro" role="alert">{{ erro }} {{ t('Copie o link e cole no seu navegador.') }}</p>
    <p v-else class="apagado">{{ t('A página não abriu? Use este link:') }}</p>
    <div class="linha">
      <input ref="campo" type="text" readonly :value="link.url" :aria-label="t('Link de autorização')" @focus="campo?.select()">
      <button type="button" class="botao-2" @click="abrir">{{ t('Abrir no navegador') }}</button>
      <button type="button" class="botao-2" aria-live="polite" @click="copiar">{{ copiado ? t('Copiado!') : t('Copiar link') }}</button>
    </div>
  </div>
</template>

<style scoped>
.link-login { display: flex; flex-direction: column; gap: 10px; width: 100%; padding: 14px 16px; background: var(--menu); border: 1px solid var(--borda); }
.link-login p { margin: 0; font-size: 13px; line-height: 1.5; }
.link-login .erro { color: #fca5a5; }
.linha { display: flex; flex-wrap: wrap; gap: 10px; }
input {
  flex: 1 1 220px; min-width: 0; padding: 9px 12px; background: var(--fundo); color: var(--texto);
  border: 1px solid var(--borda-forte); font-family: ui-monospace, monospace; font-size: 13px; text-overflow: ellipsis;
}
</style>
