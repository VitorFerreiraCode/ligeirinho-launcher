<script setup lang="ts">
// Testers: busca no servidor do Discord, key por DM, lista de keys, revogar e gerar key para copiar.
import { chamarAdmin, quandoAdmin, useCargaAdmin, type KeyTester, type MembroDiscord } from '~/composables/useAdmin'

// --- Membros ------------------------------------------------------------------
const busca = ref('')
const soTesters = ref(false)
const membros = useCargaAdmin(() => chamarAdmin<MembroDiscord[]>('admin_membros', { busca: busca.value, soTesters: soTesters.value }))
const buscando = computed(() => !!busca.value.trim() || soTesters.value)
const nomeMembro = (m: MembroDiscord) => m.apelido || m.nome

let espera: ReturnType<typeof setTimeout> | undefined
watch([busca, soTesters], () => {
  clearTimeout(espera)
  membros.limpar()
  if (!buscando.value) return
  membros.carregando.value = true
  espera = setTimeout(() => void membros.carregar(), 350)
})
onBeforeUnmount(() => clearTimeout(espera))

// --- Keys ---------------------------------------------------------------------
const keys = useCargaAdmin(() => chamarAdmin<KeyTester[]>('admin_keys'))
onMounted(() => void keys.carregar())

function statusKey(k: KeyTester) {
  if (k.revogada) return { classe: 'ruim', rotulo: t('Revogada') }
  if (k.resgatadaEm || k.resgatadaPor) return { classe: 'bom', rotulo: t('Ativa') }
  return k.convidado ? { classe: 'espera', rotulo: t('Enviada') } : { classe: 'espera', rotulo: t('Não usada') }
}
const donoKey = (k: KeyTester) => k.resgatadaPor?.nome || k.convidado?.nome || k.nota || t('sem nome')

// --- Diálogos -----------------------------------------------------------------
const aviso = ref('')
const ocupado = ref(false)
const erroAcao = ref('')
const convidando = ref<MembroDiscord | null>(null)
const revogando = ref<KeyTester | null>(null)
const gerando = ref(false)
const nota = ref('')
const keyNova = ref('')
const copiada = ref(false)

function preparar() {
  aviso.value = ''
  erroAcao.value = ''
  nota.value = ''
}
function abrirConvite(m: MembroDiscord) {
  preparar()
  convidando.value = m
}
function abrirRevogar(k: KeyTester) {
  preparar()
  revogando.value = k
}
function abrirGerar() {
  preparar()
  gerando.value = true
}
/** Ao fechar, a key gerada some da memória: só aparece uma vez. */
function fecharGerar() {
  gerando.value = false
  keyNova.value = ''
  copiada.value = false
}

async function agir(acao: () => Promise<void>) {
  if (ocupado.value) return
  ocupado.value = true
  erroAcao.value = ''
  try {
    await acao()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    ocupado.value = false
  }
}

const convidar = () => agir(async () => {
  const m = convidando.value
  if (!m) return
  await chamarAdmin('admin_convidar', { discordId: m.id, nota: nota.value })
  aviso.value = t('Key criada. A DM para {nome} entrou na fila do Discord.', { nome: nomeMembro(m) })
  convidando.value = null
  void keys.carregar()
  if (buscando.value) void membros.carregar()
})

const revogar = () => agir(async () => {
  const k = revogando.value
  if (!k) return
  await chamarAdmin('admin_revogar_key', { id: k.id })
  aviso.value = t('Key de {nome} revogada.', { nome: donoKey(k) })
  revogando.value = null
  void keys.carregar()
  if (buscando.value) void membros.carregar()
})

const gerar = () => agir(async () => {
  const nova = await chamarAdmin<string>('admin_gerar_key', { nota: nota.value })
  if (gerando.value) keyNova.value = nova
  void keys.carregar()
})

const copiar = () => agir(async () => {
  await navigator.clipboard.writeText(keyNova.value)
  copiada.value = true
})
</script>

<template>
  <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

  <section class="cartao bloco">
    <h2>{{ t('Convidar alguém do servidor') }}</h2>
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
          <button type="button" class="botao-2" @click="abrirConvite(m)">{{ t('Enviar key por DM') }}</button>
        </li>
      </ul>
    </AdminEstado>
  </section>

  <section class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Keys') }}</h2>
      <button type="button" class="botao-2" @click="abrirGerar">{{ t('Gerar key para copiar') }}</button>
    </header>
    <AdminEstado
      :carregando="keys.carregando.value" :erro="keys.erro.value" :tem="!!keys.dados.value?.length"
      :vazio="t('Nenhuma key ainda. Convide alguém pela busca acima.')" @tentar="keys.carregar"
    >
      <div class="rolagem">
        <table>
          <thead>
            <tr>
              <th scope="col">{{ t('Para') }}</th><th scope="col">{{ t('Status') }}</th><th scope="col">{{ t('Criada') }}</th>
              <th scope="col">{{ t('Usada por') }}</th><th scope="col">{{ t('Usada') }}</th><th scope="col">{{ t('Último acesso') }}</th>
              <th scope="col"><span class="so-leitor">{{ t('Ações') }}</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="k in keys.dados.value" :key="k.id">
              <td><strong>{{ k.convidado?.nome || '—' }}</strong><small v-if="k.nota" class="apagado nota">{{ k.nota }}</small></td>
              <td><span class="etiqueta" :class="statusKey(k).classe">{{ statusKey(k).rotulo }}</span></td>
              <td>{{ quandoAdmin(k.criadaEm) }}</td>
              <td>{{ k.resgatadaPor?.nome || '—' }}</td>
              <td>{{ quandoAdmin(k.resgatadaEm) }}</td>
              <td>{{ quandoAdmin(k.ultimoAcesso) }}</td>
              <td class="fim">
                <button v-if="!k.revogada" type="button" class="botao-2 perigo" :aria-label="t('Revogar a key de {nome}', { nome: donoKey(k) })" @click="abrirRevogar(k)">{{ t('Revogar') }}</button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </AdminEstado>
  </section>

  <Modal :aberto="!!convidando" :titulo="t('Enviar key por DM?')" @fechar="convidando = null">
    <form v-if="convidando" id="form-convite" class="form" @submit.prevent="convidar">
      <p>{{ t('{nome} (@{usuario}) vai receber uma key de tester por mensagem no Discord.', { nome: nomeMembro(convidando), usuario: convidando.nome }) }}</p>
      <p v-if="convidando.temKeyAtiva" class="atencao">{{ t('Essa pessoa já tem uma key. Enviar cria outra.') }}</p>
      <label class="campo-form"><span>{{ t('Nota (opcional)') }}</span><input v-model="nota" class="texto" maxlength="200" autocomplete="off"></label>
      <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="convidando = null">{{ t('Cancelar') }}</button>
      <button type="submit" form="form-convite" class="botao" :disabled="ocupado">{{ ocupado ? t('Enviando…') : t('Enviar key') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!revogando" :titulo="t('Revogar esta key?')" @fechar="revogando = null">
    <p v-if="revogando">{{ t('{nome} perde o acesso de tester. Não dá para desfazer; para voltar, só com uma key nova.', { nome: donoKey(revogando) }) }}</p>
    <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="revogando = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao-2 perigo" :disabled="ocupado" @click="revogar">{{ ocupado ? t('Revogando…') : t('Revogar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="gerando" :titulo="t('Gerar key para copiar')" @fechar="fecharGerar">
    <div v-if="keyNova" class="form">
      <p>{{ t('Copie agora: ela não aparece de novo depois que você fechar.') }}</p>
      <code class="key">{{ keyNova }}</code>
    </div>
    <form v-else id="form-gerar" class="form" @submit.prevent="gerar">
      <p class="apagado">{{ t('Para quem não está no servidor do Discord. Quem tiver a key entra como tester.') }}</p>
      <label class="campo-form"><span>{{ t('Nota (para quem é)') }}</span><input v-model="nota" class="texto" maxlength="200" autocomplete="off"></label>
    </form>
    <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="fecharGerar">{{ keyNova ? t('Fechar') : t('Cancelar') }}</button>
      <button v-if="keyNova" type="button" class="botao" @click="copiar"><span aria-live="polite">{{ copiada ? t('Copiado!') : t('Copiar key') }}</span></button>
      <button v-else type="submit" form="form-gerar" class="botao" :disabled="ocupado">{{ ocupado ? t('Gerando…') : t('Gerar key') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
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
.nota { display: block; }
.atencao { color: #fcd34d; }
/* O detalhe técnico do erro vem na linha de baixo. */
.erro { white-space: pre-line; overflow-wrap: anywhere; }
.key { display: block; padding: 14px; background: var(--fundo); border: 1px solid var(--borda-forte); color: var(--lilas-claro); font-size: 16px; overflow-wrap: anywhere; user-select: all; }
</style>
