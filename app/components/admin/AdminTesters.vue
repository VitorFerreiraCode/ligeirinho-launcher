<script setup lang="ts">
// Topo da aba Testes: gerar key de tester para copiar e enviar key por DM a um membro do Discord.
import { chamarAdmin, useAcaoAdmin, useBuscaAdmin, type KeyNova, type MembroDiscord } from '~/composables/useAdmin'

const { ocupado, erro, agir } = useAcaoAdmin()
const dialogo = ref<'' | 'gerar' | 'dm'>('')
const aviso = ref('')
const nota = ref('')

function abrir(qual: 'gerar' | 'dm') {
  aviso.value = ''
  erro.value = ''
  nota.value = ''
  busca.value = ''
  soTesters.value = false
  convidando.value = null
  dialogo.value = qual
}

// --- Gerar para copiar --------------------------------------------------------
const keyNova = ref('')
const copiada = ref(false)
/** Ao fechar, a key gerada some da memória: só aparece uma vez. */
function fecharGerar() {
  dialogo.value = ''
  keyNova.value = ''
  copiada.value = false
}
const gerar = () => agir(async () => {
  const [nova] = await chamarAdmin<KeyNova[]>('admin_criar_keys', { pedido: { tipo: 'tester', quantidade: 1, nota: nota.value } })
  if (dialogo.value === 'gerar') keyNova.value = nova?.key ?? ''
})
const copiar = () => agir(async () => {
  await navigator.clipboard.writeText(keyNova.value)
  copiada.value = true
})

// --- Enviar por DM ------------------------------------------------------------
const busca = ref('')
const soTesters = ref(false)
const convidando = ref<MembroDiscord | null>(null)
const buscando = computed(() => !!busca.value.trim() || soTesters.value)
const membros = useBuscaAdmin([busca, soTesters], () => buscando.value, () => chamarAdmin<MembroDiscord[]>('admin_membros', { busca: busca.value, soTesters: soTesters.value }))
const nomeMembro = (m: MembroDiscord) => m.apelido || m.nome

function escolher(m: MembroDiscord | null) {
  erro.value = ''
  convidando.value = m
}
const convidar = () => agir(async () => {
  const m = convidando.value
  if (!m) return
  await chamarAdmin('admin_convidar', { discordId: m.id, nota: nota.value })
  aviso.value = t('Key criada. A DM para {nome} entrou na fila do Discord.', { nome: nomeMembro(m) })
  dialogo.value = ''
})
</script>

<template>
  <section class="cartao bloco">
    <div class="topo">
      <div class="texto-topo">
        <h2>{{ t('Chamar testers') }}</h2>
        <p class="apagado">{{ t('Quem ativa uma key de tester vê a aba Testes e recebe as versões de teste.') }}</p>
      </div>
      <div class="botoes-topo">
        <button type="button" class="botao-2" @click="abrir('dm')">{{ t('Enviar key por DM') }}</button>
        <button type="button" class="botao" @click="abrir('gerar')">{{ t('Gerar key de tester') }}</button>
      </div>
    </div>
    <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>
  </section>

  <Modal :aberto="dialogo === 'gerar'" :titulo="t('Gerar key de tester')" @fechar="fecharGerar">
    <div v-if="keyNova" class="form">
      <p>{{ t('Copie agora: ela não aparece de novo depois que você fechar.') }}</p>
      <code class="key">{{ keyNova }}</code>
    </div>
    <form v-else id="form-gerar" class="form" @submit.prevent="gerar">
      <p class="apagado">{{ t('Vale para uma pessoa. Mande a key para quem vai testar.') }}</p>
      <label class="campo-form"><span>{{ t('Nota (para quem é)') }}</span><input v-model="nota" class="texto" maxlength="200" autocomplete="off"></label>
    </form>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="fecharGerar">{{ keyNova ? t('Fechar') : t('Cancelar') }}</button>
      <button v-if="keyNova" type="button" class="botao" @click="copiar"><span aria-live="polite">{{ copiada ? t('Copiado!') : t('Copiar key') }}</span></button>
      <button v-else type="submit" form="form-gerar" class="botao" :disabled="ocupado">{{ ocupado ? t('Gerando…') : t('Gerar key') }}</button>
    </template>
  </Modal>

  <Modal :aberto="dialogo === 'dm'" :titulo="t('Enviar key por DM')" largo @fechar="dialogo = ''">
    <form v-if="convidando" id="form-convite" class="form" @submit.prevent="convidar">
      <p>{{ t('{nome} (@{usuario}) vai receber uma key de tester por mensagem no Discord.', { nome: nomeMembro(convidando), usuario: convidando.nome }) }}</p>
      <p v-if="convidando.temKeyAtiva" class="atencao">{{ t('Essa pessoa já tem uma key. Enviar cria outra.') }}</p>
      <label class="campo-form"><span>{{ t('Nota (opcional)') }}</span><input v-model="nota" class="texto" maxlength="200" autocomplete="off"></label>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    </form>
    <div v-else class="form">
      <div class="linha">
        <input v-model="busca" type="search" class="texto" maxlength="100" autocomplete="off" :aria-label="t('Buscar membro do Discord')" :placeholder="t('Nome ou apelido no Discord')">
        <label class="marcar"><input v-model="soTesters" type="checkbox"> {{ t('Só testers') }}</label>
      </div>
      <p v-if="!buscando" class="apagado">{{ t('Digite um nome para achar a pessoa no servidor.') }}</p>
      <AdminEstado
        v-else :carregando="membros.carregando.value" :erro="membros.erro.value" :tem="!!membros.dados.value?.length"
        :vazio="t('Ninguém encontrado no servidor.')" @tentar="membros.carregar"
      >
        <ul class="membros">
          <li v-for="m in membros.dados.value" :key="m.id">
            <img v-if="m.avatarUrl" :src="m.avatarUrl" alt="" width="36" height="36" loading="lazy" referrerpolicy="no-referrer">
            <span v-else class="sem-avatar" aria-hidden="true">{{ nomeMembro(m).charAt(0).toUpperCase() }}</span>
            <div class="quem">
              <strong>{{ nomeMembro(m) }}</strong>
              <small class="apagado">@{{ m.nome }}</small>
            </div>
            <span v-if="m.tester" class="etiqueta bom">{{ t('Tester') }}</span>
            <span v-if="m.temKeyAtiva" class="etiqueta espera">{{ t('Tem key') }}</span>
            <button type="button" class="botao-2" :aria-label="t('Escolher {nome}', { nome: nomeMembro(m) })" @click="escolher(m)">{{ t('Escolher') }}</button>
          </li>
        </ul>
      </AdminEstado>
    </div>
    <template #botoes>
      <button v-if="convidando" type="button" class="botao-2" @click="escolher(null)">{{ t('Voltar') }}</button>
      <button v-else type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button v-if="convidando" type="submit" form="form-convite" class="botao" :disabled="ocupado">{{ ocupado ? t('Enviando…') : t('Enviar key') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.texto-topo { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 260px; }
.botoes-topo { display: flex; gap: 12px; flex-wrap: wrap; }
.linha { display: flex; align-items: center; gap: 16px; }
.linha .texto { flex: 1; min-width: 0; }
.marcar { display: flex; align-items: center; gap: 8px; white-space: nowrap; cursor: pointer; }
.marcar input { accent-color: var(--roxo); width: 16px; height: 16px; }
.membros { list-style: none; margin: 0; padding: 0; max-height: 340px; overflow-y: auto; }
.membros li { display: flex; align-items: center; gap: 12px; padding: 10px 4px; border-top: 1px solid var(--borda); }
.membros li:first-child { border-top: 0; }
.membros img, .sem-avatar { width: 36px; height: 36px; border-radius: 50%; flex: none; object-fit: cover; }
.sem-avatar { display: grid; place-items: center; background: var(--superficie-2); color: var(--lilas-claro); font-weight: 800; }
.quem { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.quem > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
