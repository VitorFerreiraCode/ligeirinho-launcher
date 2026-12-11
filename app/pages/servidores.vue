<script setup lang="ts">
// Servidores com ping e jogadores online; "Entrar" abre a instância já conectando nele.
import { noTauri } from '~/composables/useNucleo'
import { abrirDiscord } from '~/composables/useDiscord'
import { carregarInstancias, haQuanto, nomeInstancia, useInstancias } from '~/composables/useInstancias'
import { jogar, useJogo } from '~/composables/useJogo'
import {
  hostDe, iconeGuardado, adicionarServidor, editarServidor, moverServidor, instanciaPara, listarServidores, nivelPing, pingServidor, removerServidor, ultimoServidor, type Medicao, type Servidor, type Ultimo,
} from '~/composables/useServidores'

const noApp = ref(false)
const lista = ref<Servidor[]>([])
const medicoes = ref<Record<string, Medicao>>({})
const instancias = useInstancias()
const jogo = useJogo()
const ocupado = computed(() => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando')
/** Instância escolhida para cada servidor (começa na sugerida). */
const escolha = ref<Record<string, string>>({})
const erro = ref('')
const aviso = ref('')
const adicionando = ref(false)
const novoNome = ref('')
const novoEndereco = ref('')
const removendo = ref<Servidor | null>(null)
const ultimo = ref<Ultimo | null>(null)
const carregando = ref(true)
const editando = ref<Servidor | null>(null)
const editNome = ref('')
const editEndereco = ref('')
const salvandoEdicao = ref(false)
const salvos = computed(() => lista.value.filter((s) => !s.destaque))
const posicao = (s: Servidor) => salvos.value.findIndex((x) => x.endereco === s.endereco)

function abrirEdicao(s: Servidor) {
  editando.value = s
  editNome.value = s.nome
  editEndereco.value = s.endereco
}

async function salvarEdicao() {
  const s = editando.value
  if (!s || salvandoEdicao.value) return
  erro.value = ''
  salvandoEdicao.value = true
  try {
    const novo = await editarServidor(s.endereco, editNome.value, editEndereco.value)
    if (novo.endereco !== s.endereco) {
      escolha.value[novo.endereco] = escolha.value[s.endereco] ?? instanciaPara(novo, instancias.value)
      delete escolha.value[s.endereco]
      delete medicoes.value[s.endereco]
    }
    editando.value = null
    aviso.value = t('{nome} atualizado.', { nome: novo.nome })
    await carregar()
  } catch (e) {
    erro.value = String(e)
  } finally {
    salvandoEdicao.value = false
  }
}

async function mover(s: Servidor, delta: number) {
  erro.value = ''
  try {
    await moverServidor(s.endereco, delta)
    lista.value = await listarServidores()
  } catch (e) {
    erro.value = String(e)
  }
}
/** O último jogado como um servidor da lista (com o nome salvo, se estiver nela). */
const ultimoNaLista = computed<Servidor | null>(() => {
  const u = ultimo.value
  if (!u) return null
  return lista.value.find((s) => s.endereco.toLowerCase() === u.endereco) ?? { nome: u.endereco, endereco: u.endereco, versao: null, destaque: false }
})
const instanciaUltimo = computed(() => instancias.value.find((i) => i.id === ultimo.value?.instancia))

async function medir(s: Servidor) {
  delete medicoes.value[s.endereco]
  try {
    medicoes.value[s.endereco] = { status: await pingServidor(s.endereco) }
  } catch (e) {
    medicoes.value[s.endereco] = { erro: String(e) }
  }
}
const medirTodos = () => Promise.all(lista.value.map(medir))

async function carregar() {
  try {
    lista.value = await listarServidores()
    ultimo.value = await ultimoServidor().catch(() => null)
    for (const s of lista.value) escolha.value[s.endereco] ??= instanciaPara(s, instancias.value)
    // O último jogado entra pela mesma instância de antes.
    if (ultimo.value && instanciaUltimo.value) escolha.value[ultimo.value.endereco] = ultimo.value.instancia
    void medirTodos()
    if (ultimoNaLista.value && !lista.value.some((s) => s.endereco === ultimoNaLista.value!.endereco)) void medir(ultimoNaLista.value)
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

onMounted(async () => {
  noApp.value = noTauri()
  if (!noApp.value) return
  await carregarInstancias()
  await carregar()
})

async function entrar(s: Servidor) {
  erro.value = ''
  const id = escolha.value[s.endereco] ?? instanciaPara(s, instancias.value)
  await jogar(id, s.endereco)
  if (jogo.value.fase !== 'falhou') await navigateTo('/')
}

async function salvar() {
  erro.value = ''
  try {
    const s = await adicionarServidor(novoNome.value, novoEndereco.value)
    adicionando.value = false
    novoNome.value = ''
    novoEndereco.value = ''
    aviso.value = t('{nome} adicionado.', { nome: s.nome })
    await carregar()
  } catch (e) {
    erro.value = String(e)
  }
}

async function remover() {
  const s = removendo.value
  removendo.value = null
  if (!s) return
  try {
    await removerServidor(s.endereco)
    await carregar()
  } catch (e) {
    erro.value = String(e)
  }
}

const medicao = (s: Servidor) => medicoes.value[s.endereco]
/** Logo do ping; sem ping (offline), a última guardada. */
const logo = (s: Servidor) => status(s)?.icone ?? iconeGuardado(s.endereco)
const status = (s: Servidor) => { const m = medicao(s); return m && 'status' in m ? m.status : null }
const falha = (s: Servidor) => { const m = medicao(s); return m && 'erro' in m ? m.erro : null }
</script>

<template>
  <Cabecalho :titulo="t('Servidores')" :sub="t('Ping e jogadores online. Entrar abre o jogo já conectando no servidor.')" />
  <p v-if="!noApp" class="cartao nota-app apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os servidores.') }}</p>
  <p v-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>

  <template v-if="noApp">
    <div class="barra">
      <button type="button" class="botao-2" @click="medirTodos">{{ t('Atualizar ping') }}</button>
      <button type="button" class="botao" @click="adicionando = true">{{ t('Adicionar servidor') }}</button>
    </div>

    <section v-if="ultimoNaLista && ultimo" class="cartao ultimo">
      <img v-if="logo(ultimoNaLista)" class="icone" :src="logo(ultimoNaLista)!" alt="" width="48" height="48">
      <div v-else class="icone vazio" aria-hidden="true"><Icone nome="servidores" /></div>
      <div class="info">
        <span class="rotulo">{{ t('Último servidor') }}</span>
        <strong>{{ hostDe(ultimoNaLista.nome) }}</strong>
        <span class="apagado pequeno">
          {{ instanciaUltimo ? nomeInstancia(instanciaUltimo) : ultimo.instancia }} · {{ haQuanto(ultimo.em) }}
          <template v-if="status(ultimoNaLista)"> · {{ t('{online} de {max} online', { online: status(ultimoNaLista)!.online.toLocaleString(localidade()), max: status(ultimoNaLista)!.max.toLocaleString(localidade()) }) }}</template>
        </span>
      </div>
      <button type="button" class="botao" :disabled="ocupado || !instanciaUltimo" @click="entrar(ultimoNaLista)">{{ t('Entrar de novo') }}</button>
    </section>

    <p v-if="carregando" class="cartao apagado nota-app" role="status">{{ t('Carregando servidores…') }}</p>
    <section v-else-if="!salvos.length" class="cartao vazio-lista">
      <Icone nome="servidores" />
      <strong>{{ t('Nenhum servidor por aqui ainda') }}</strong>
      <p class="apagado pequeno">{{ t('Adicione o primeiro servidor para ver o ping, os jogadores online e entrar com um clique.') }}</p>
      <button type="button" class="botao" @click="adicionando = true">{{ t('Adicionar o primeiro servidor') }}</button>
    </section>

    <ul class="servidores">
      <li v-for="s in lista" :key="s.endereco" class="cartao servidor">
        <img v-if="logo(s)" class="icone" :src="logo(s)!" alt="" width="64" height="64">
        <div v-else class="icone vazio" aria-hidden="true"><Icone nome="servidores" /></div>
        <div class="info">
          <div class="nome-linha">
            <strong class="nome">{{ s.nome }}</strong>
            <span v-if="s.destaque" class="chip">{{ t('Destaque') }}</span>
            <span class="apagado endereco">{{ hostDe(s.endereco) }}</span>
          </div>
          <p v-if="status(s)?.motd" class="motd">{{ status(s)!.motd }}</p>
          <p v-if="falha(s)" class="erro pequeno">{{ falha(s) }}</p>
          <p v-else-if="!medicao(s)" class="apagado pequeno">{{ t('Medindo…') }}</p>
        </div>
        <div v-if="status(s)" class="numeros">
          <span class="online">{{ t('{online} de {max} online', { online: status(s)!.online.toLocaleString(localidade()), max: status(s)!.max.toLocaleString(localidade()) }) }}</span>
          <span class="ping" :class="nivelPing(status(s)!.latenciaMs)">{{ t('{ms} ms', { ms: status(s)!.latenciaMs }) }}</span>
          <span class="apagado pequeno">{{ status(s)!.versao }}</span>
        </div>
        <div class="acoes">
          <Seletor v-model="escolha[s.endereco]!" :rotulo="t('Instância para {nome}', { nome: s.nome })" :opcoes="instancias.map((i) => ({ valor: i.id, rotulo: nomeInstancia(i), detalhe: i.versao }))" />
          <button type="button" class="botao" :disabled="ocupado" @click="entrar(s)">{{ t('Entrar') }}</button>
          <template v-if="!s.destaque">
            <button type="button" class="botao-2 mini" :disabled="posicao(s) <= 0" :aria-label="t('Subir {nome}', { nome: s.nome })" :title="t('Subir')" @click="mover(s, -1)">↑</button>
            <button type="button" class="botao-2 mini" :disabled="posicao(s) >= salvos.length - 1" :aria-label="t('Descer {nome}', { nome: s.nome })" :title="t('Descer')" @click="mover(s, 1)">↓</button>
            <button type="button" class="botao-2" :aria-label="t('Editar {nome}', { nome: s.nome })" @click="abrirEdicao(s)">{{ t('Editar') }}</button>
            <button type="button" class="botao-2" :aria-label="t('Remover {nome}', { nome: s.nome })" @click="removendo = s">{{ t('Remover') }}</button>
          </template>
        </div>
      </li>
    </ul>
    <p class="apagado pequeno">{{ t('Os destaques aceitam só conta original. Quer ver o seu servidor aqui?') }} <button type="button" class="link-discord" @click="abrirDiscord().catch(() => {})">{{ t('Fale com a gente no Discord.') }}</button></p>
  </template>

  <Modal :aberto="adicionando" :titulo="t('Adicionar servidor')" @fechar="adicionando = false">
    <form class="form" @submit.prevent="salvar">
      <label>{{ t('Nome') }}<input v-model="novoNome" maxlength="40" required></label>
      <label>{{ t('Endereço') }}<input v-model="novoEndereco" :placeholder="t('ex.: jogar.servidor.com ou 1.2.3.4:25565')" required></label>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="adicionando = false">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="!novoNome.trim() || !novoEndereco.trim()" @click="salvar">{{ t('Salvar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!editando" :titulo="t('Editar servidor')" @fechar="editando = null">
    <form class="form" @submit.prevent="salvarEdicao">
      <label>{{ t('Nome') }}<input v-model="editNome" maxlength="40" required></label>
      <label>{{ t('Endereço') }}<input v-model="editEndereco" :placeholder="t('ex.: jogar.servidor.com ou 1.2.3.4:25565')" required></label>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="editando = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="salvandoEdicao || !editNome.trim() || !editEndereco.trim()" @click="salvarEdicao">{{ t('Salvar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!removendo" :titulo="t('Remover {nome}?', { nome: removendo?.nome ?? '' })" @fechar="removendo = null">
    <p class="apagado">{{ t('Some só desta lista. A lista de servidores dentro do jogo não muda.') }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="removendo = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao perigo" @click="remover">{{ t('Remover') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.nota-app { margin: 0; padding: 20px; }
.nota { margin: 0 0 12px; }
.ok { color: var(--lilas-claro); }
.erro { color: #fca5a5; margin: 0 0 12px; }
.pequeno { font-size: 13px; margin: 0; }
.link-discord { background: none; border: 0; padding: 0; color: var(--lilas-claro); text-decoration: underline; font: inherit; cursor: pointer; }
.barra { display: flex; gap: 12px; justify-content: flex-end; margin-bottom: 16px; }
.servidores { list-style: none; margin: 0 0 16px; padding: 0; display: flex; flex-direction: column; gap: 12px; }
.servidor { display: grid; grid-template-columns: 64px 1fr auto auto; gap: 16px; align-items: center; padding: 16px; }
.icone { width: 64px; height: 64px; image-rendering: pixelated; }
.icone.vazio { display: grid; place-items: center; background: #221d2e; color: var(--apagado); }
.info { min-width: 0; }
.nome-linha { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
.nome { font-size: 17px; }
.endereco { font-size: 13px; }
.chip { font-size: 12px; padding: 2px 8px; background: #221d2e; color: var(--lilas-claro); }
.motd { margin: 4px 0 0; font-size: 13px; color: var(--apagado); white-space: pre-line; overflow: hidden; text-overflow: ellipsis; }
.numeros { display: flex; flex-direction: column; align-items: flex-end; gap: 2px; text-align: right; }
.online { font-weight: 600; }
.ping { font-size: 13px; font-weight: 600; }
.ping.bom { color: #4ade80; }
.ping.medio { color: #facc15; }
.ping.ruim { color: #f87171; }
.acoes { display: flex; gap: 8px; align-items: center; }
.acoes { flex-wrap: wrap; }
.mini { min-width: 40px; padding-inline: 0; }
.vazio-lista { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 32px 20px; text-align: center; margin-bottom: 16px; }
.vazio-lista :deep(svg) { width: 40px; height: 40px; color: var(--apagado); }
.acoes select { min-height: 40px; max-width: 200px; }
.ultimo { display: flex; align-items: center; gap: 16px; padding: 16px; margin-bottom: 16px; border-left: 3px solid var(--roxo); }
.ultimo .icone { width: 48px; height: 48px; }
.ultimo .info { display: flex; flex-direction: column; gap: 2px; flex: 1; }
.form { display: flex; flex-direction: column; gap: 12px; }
.form label { display: flex; flex-direction: column; gap: 4px; font-size: 14px; }
.form input { min-height: 40px; padding: 0 12px; }
@media (max-width: 960px) {
  .servidor { grid-template-columns: 64px 1fr; }
  .numeros { align-items: flex-start; text-align: left; }
  .acoes { grid-column: 1 / -1; }
}
</style>
