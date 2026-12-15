<script setup lang="ts">
// Discord: mensagens pendentes e com erro, reenviar, e aviso no canal de testes.
import { chamarAdmin, quandoAdmin, useCargaAdmin, type ItemFila } from '~/composables/useAdmin'

const AVISO_MAX = 1800

// Com erro primeiro: é o que precisa de ação.
const fila = useCargaAdmin(async () => {
  const [falhou, pendente] = await Promise.all([
    chamarAdmin<ItemFila[]>('admin_fila', { status: 'falhou' }),
    chamarAdmin<ItemFila[]>('admin_fila', { status: 'pendente' }),
  ])
  return [...falhou.map((i) => ({ ...i, falhou: true })), ...pendente.map((i) => ({ ...i, falhou: false }))]
})
onMounted(() => void fila.carregar())

const reenviando = ref('')
const okFila = ref('')
const erroFila = ref('')
async function reenviar(id: string) {
  reenviando.value = id
  okFila.value = ''
  erroFila.value = ''
  try {
    await chamarAdmin('admin_reenviar', { id })
    okFila.value = t('A mensagem voltou para a fila de envio.')
    void fila.carregar()
  } catch (e) {
    erroFila.value = String(e)
  } finally {
    reenviando.value = ''
  }
}

const mensagem = ref('')
const enviando = ref(false)
const okAviso = ref('')
const erroAviso = ref('')
async function mandar() {
  enviando.value = true
  okAviso.value = ''
  erroAviso.value = ''
  try {
    await chamarAdmin('admin_aviso', { mensagem: mensagem.value })
    mensagem.value = ''
    okAviso.value = t('Aviso enviado para o canal de testes.')
    void fila.carregar()
  } catch (e) {
    erroAviso.value = String(e)
  } finally {
    enviando.value = false
  }
}
</script>

<template>
  <section class="cartao bloco">
    <form class="form" @submit.prevent="mandar">
      <h2><label for="aviso-testes">{{ t('Mandar aviso no canal de testes') }}</label></h2>
      <textarea id="aviso-testes" v-model="mensagem" rows="4" class="texto" :maxlength="AVISO_MAX" :placeholder="t('O que os testers precisam saber?')" />
      <p v-if="okAviso" class="ok" role="status">{{ okAviso }}</p>
      <p v-if="erroAviso" class="erro" role="alert">{{ erroAviso }}</p>
      <div class="topo">
        <small class="apagado">{{ mensagem.length }}/{{ AVISO_MAX }}</small>
        <button type="submit" class="botao" :disabled="enviando || !mensagem.trim()">{{ enviando ? t('Enviando…') : t('Mandar aviso') }}</button>
      </div>
    </form>
  </section>

  <section class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Fila de mensagens') }}</h2>
      <button type="button" class="botao-2" :disabled="fila.carregando.value" @click="fila.carregar">{{ fila.carregando.value ? t('Atualizando…') : t('Atualizar') }}</button>
    </header>
    <p v-if="okFila" class="ok" role="status">{{ okFila }}</p>
    <p v-if="erroFila" class="erro" role="alert">{{ erroFila }}</p>
    <AdminEstado
      :carregando="fila.carregando.value" :erro="fila.erro.value" :tem="!!fila.dados.value?.length"
      :vazio="t('Nada pendente nem com erro: tudo foi enviado.')" @tentar="fila.carregar"
    >
      <div class="rolagem">
        <table>
          <thead>
            <tr>
              <th scope="col">{{ t('Mensagem') }}</th><th scope="col">{{ t('Status') }}</th><th scope="col">{{ t('Tentativas') }}</th>
              <th scope="col">{{ t('Criada') }}</th><th scope="col"><span class="so-leitor">{{ t('Ações') }}</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="i in fila.dados.value" :key="i.id">
              <td><strong>{{ i.tipo }}</strong><small v-if="i.ultimoErro" class="motivo">{{ i.ultimoErro }}</small></td>
              <td><span class="etiqueta" :class="i.falhou ? 'ruim' : 'espera'">{{ i.falhou ? t('Com erro') : t('Pendente') }}</span></td>
              <td>{{ i.tentativas }}</td>
              <td>{{ quandoAdmin(i.criadoEm) }}</td>
              <td class="fim"><button type="button" class="botao-2" :disabled="!!reenviando" @click="reenviar(i.id)">{{ reenviando === i.id ? t('Enviando…') : t('Reenviar') }}</button></td>
            </tr>
          </tbody>
        </table>
      </div>
    </AdminEstado>
  </section>
</template>

<style scoped>
textarea { resize: vertical; }
.motivo { display: block; max-width: 420px; color: #fca5a5; overflow-wrap: anywhere; }
</style>
