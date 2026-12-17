<script setup lang="ts">
// Versão mínima do launcher: quem está abaixo dela precisa atualizar para continuar.
import { chamarAdmin, useAcaoAdmin, useAdmin, useCargaAdmin } from '~/composables/useAdmin'

const MENSAGEM_MAX = 300

const admin = useAdmin()
// A API só deixa o owner salvar: para admin, fica só para leitura.
const owner = computed(() => admin.value?.nivel === 'owner')

const minima = ref('')
const mensagem = ref('')
const salvo = ref('')
const aviso = ref('')
const confirmando = ref(false)
const { ocupado, erro, agir } = useAcaoAdmin()
const montar = () => JSON.stringify([minima.value.trim(), mensagem.value.trim()])
const mudou = computed(() => montar() !== salvo.value)

const carga = useCargaAdmin(async () => {
  const atual = await chamarAdmin<{ minima: string; mensagem: string }>('admin_versao_minima')
  minima.value = atual.minima
  mensagem.value = atual.mensagem
  salvo.value = montar()
  return atual
})
onMounted(() => void carga.carregar())

function pedir() {
  aviso.value = ''
  erro.value = ''
  confirmando.value = true
}
const salvar = () => agir(async () => {
  await chamarAdmin('admin_salvar_versao_minima', { minima: minima.value, mensagem: mensagem.value })
  salvo.value = montar()
  confirmando.value = false
  aviso.value = t('Versão mínima salva.')
})
</script>

<template>
  <section class="cartao bloco">
    <div>
      <h2>{{ t('Versão mínima do launcher') }}</h2>
      <p class="apagado sub">{{ t('Quem estiver em uma versão mais antiga precisa atualizar para continuar usando o launcher.') }}</p>
      <p v-if="!owner" class="apagado sub">{{ t('Só o owner pode mudar a versão mínima.') }}</p>
    </div>
    <AdminEstado :carregando="carga.carregando.value" :erro="carga.erro.value" :tem="!!carga.dados.value" :vazio="t('Nenhuma versão mínima definida.')" @tentar="carga.carregar">
      <form class="form" @submit.prevent="pedir">
        <label class="campo-form versao"><span>{{ t('Versão mínima') }}</span><input v-model="minima" class="texto" required :readonly="!owner" maxlength="40" autocomplete="off" spellcheck="false" placeholder="1.0.3"></label>
        <label class="campo-form"><span>{{ t('Mensagem para quem precisa atualizar') }}</span><textarea v-model="mensagem" rows="3" class="texto" :readonly="!owner" :maxlength="MENSAGEM_MAX" :placeholder="t('Por que atualizar agora?')" /></label>
        <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>
        <div v-if="owner" class="topo">
          <small class="apagado">{{ mensagem.length }}/{{ MENSAGEM_MAX }}</small>
          <button type="submit" class="botao" :disabled="ocupado || !mudou || !minima.trim()">{{ t('Salvar') }}</button>
        </div>
      </form>
    </AdminEstado>
  </section>

  <Modal :aberto="confirmando" :titulo="t('Mudar a versão mínima?')" @fechar="confirmando = false">
    <div class="form">
      <p>{{ t('Todo jogador abaixo da versão {versao} só volta a usar o launcher depois de atualizar.', { versao: minima.trim() }) }}</p>
      <p class="atencao">{{ t('Confira se essa versão já foi publicada para todos.') }}</p>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    </div>
    <template #botoes>
      <button type="button" class="botao-2" @click="confirmando = false">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="ocupado" @click="salvar">{{ ocupado ? t('Salvando…') : t('Salvar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.sub { margin-top: 4px; }
.versao { max-width: 220px; }
textarea { resize: vertical; }
</style>
