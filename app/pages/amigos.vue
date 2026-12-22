<script setup lang="ts">
// Amigos: quem usa o Ligeirinho, online ou não, e o que está jogando.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { carregarAmigos, entrarNaSessao, jogandoDe, procurarSessao, skinDe, soHost, textoAmigo, useAmigos, useErroAmigos, type Amigo, type EntrarSessao, type Presenca } from '~/composables/useAmigos'
import { carregarConvites, convidar, responderConvite, tempoRestante, textoServidorConvite, useConvites, useServidorAtual, type Convite } from '~/composables/useConvites'

const convites = useConvites()
const servidorAtual = useServidorAtual()
const agora = ref(Date.now())
const pendentes = computed(() => (convites.value?.recebidos ?? []).filter((c) => c.estado === 'pendente' && new Date(c.expiraEm).getTime() > agora.value))
const entrando = ref('')

async function convidarAmigo(a: Amigo) {
  aviso.value = ''
  try {
    await convidar(a.uuid)
    aviso.value = t('Convite enviado para {nome}.', { nome: a.nome })
  } catch (e) {
    erro.value = String(e)
  }
}

async function responderAoConvite(c: Convite, aceitar: boolean) {
  aviso.value = ''
  entrando.value = c.id
  try {
    await responderConvite(c, aceitar)
  } catch (e) {
    erro.value = String(e)
  } finally {
    entrando.value = ''
  }
}

const lista = useAmigos()
const erro = useErroAmigos()
const nick = ref('')
const enviando = ref(false)
const aviso = ref('')
const remover = ref<Amigo | null>(null)
const noApp = ref(false)
let timer: ReturnType<typeof setInterval> | undefined
let relogio: ReturnType<typeof setInterval> | undefined

const online = computed(() => lista.value?.amigos.filter((a) => a.online).length ?? 0)

async function pedir() {
  enviando.value = true
  aviso.value = ''
  try {
    await invoke('amigos_pedir', { nome: nick.value })
    aviso.value = t('Pedido enviado para {nick}.', { nick: nick.value.trim() })
    nick.value = ''
    await carregarAmigos()
  } catch (e) {
    erro.value = String(e)
  } finally {
    enviando.value = false
  }
}

async function acao(f: () => Promise<unknown>) {
  try {
    await f()
    await carregarAmigos()
  } catch (e) {
    erro.value = String(e)
  }
}

const responder = (uuid: string, aceitar: boolean) => acao(() => invoke('amigos_responder', { uuid, aceitar }))
const cancelar = (uuid: string) => acao(() => invoke('amigos_remover', { uuid }))
function confirmarRemocao() {
  const a = remover.value
  remover.value = null
  if (a) void cancelar(a.uuid)
}

// Presença: o que cada amigo joga e o "Entrar na sessão".
const sessoes = reactive<Record<string, EntrarSessao | undefined>>({})
const escolher = ref<Amigo | null>(null)
const instalando = ref('')
const entrandoAmigo = ref('')
const iconesQuebrados = reactive(new Set<string>())

const servidorDe = (a: Amigo) => {
  const m = jogandoDe(a)?.mundo
  return m?.tipo === 'servidor' && m.endereco ? m.endereco : null
}
const modpackNome = (p: Presenca) => p.instancia?.modpack?.nome ?? p.instancia?.nome ?? ''
const mundoNome = (p: Presenca) => (p.mundo?.nome || (p.mundo?.endereco ? soHost(p.mundo.endereco) : '')) || t('Servidor')

async function buscarSessoes() {
  for (const a of lista.value?.amigos ?? []) {
    const p = jogandoDe(a)
    if (!p?.instancia || !servidorDe(a)) {
      delete sessoes[a.uuid]
      continue
    }
    try {
      sessoes[a.uuid] = await procurarSessao(p.instancia)
    } catch {
      sessoes[a.uuid] = undefined
    }
  }
}
watch(lista, () => void buscarSessoes(), { immediate: true })

/** Motivo de o botão estar desabilitado; vazio quando dá para entrar. */
function motivoSessao(a: Amigo): string {
  const p = jogandoDe(a)
  if (!p?.instancia) return ''
  if (p.mundo?.tipo === 'singleplayer') return t('Seu amigo está num mundo local')
  if (!servidorDe(a)) return t('Seu amigo ainda não abriu um mundo')
  const s = sessoes[a.uuid]
  if (!s) return t('Procurando uma instância sua compatível…')
  if (s.instancias.length) return ''
  const m = p.instancia.modpack
  return m ? t('Você não tem o modpack {nome}.', { nome: m.nome }) : t('Você não tem uma instância do Minecraft {versao} com {loader}.', { versao: p.instancia.minecraft, loader: p.instancia.loader ?? 'Vanilla' })
}

async function conectar(a: Amigo, instanciaId: string) {
  const endereco = servidorDe(a)
  if (!endereco) return
  escolher.value = null
  entrandoAmigo.value = a.uuid
  try {
    await entrarNaSessao(instanciaId, endereco)
  } catch (e) {
    erro.value = String(e)
  } finally {
    entrandoAmigo.value = ''
  }
}

function entrarNaSessaoDe(a: Amigo) {
  const s = sessoes[a.uuid]
  if (!s?.instancias.length) return
  if (s.instancias.length === 1) void conectar(a, s.instancias[0]!.id)
  else escolher.value = a
}

async function instalarModpack(a: Amigo) {
  const projeto = sessoes[a.uuid]?.instalar
  if (!projeto) return
  instalando.value = a.uuid
  try {
    await invoke('modpack_instalar', { projeto })
    await buscarSessoes()
  } catch (e) {
    erro.value = String(e)
  } finally {
    instalando.value = ''
  }
}

onMounted(() => {
  noApp.value = noTauri()
  void carregarAmigos()
  void carregarConvites()
  timer = setInterval(() => {
    void carregarAmigos()
    void carregarConvites()
  }, 30_000)
  relogio = setInterval(() => (agora.value = Date.now()), 1000)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  clearInterval(relogio)
})
</script>

<template>
  <Cabecalho :titulo="t('Amigos')" :sub="lista ? t('{online} online de {total}', { online, total: lista.amigos.length }) : t('Adicione quem também joga com o Ligeirinho.')" />

  <p v-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os amigos.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('Adicionar amigo') }}</h2>
    <form class="adicionar" @submit.prevent="pedir()">
      <input v-model="nick" type="text" :placeholder="t('Nick do Minecraft')" maxlength="16" :aria-label="t('Nick do Minecraft do amigo')" autocomplete="off" spellcheck="false">
      <button type="submit" class="botao" :disabled="!noApp || enviando || nick.trim().length < 3">{{ enviando ? t('Enviando…') : t('Mandar pedido') }}</button>
    </form>
    <small class="apagado">{{ t('Seu amigo precisa ter entrado no Ligeirinho ao menos uma vez.') }}</small>
  </section>

  <section v-if="lista?.recebidos.length" class="cartao secao">
    <h2 class="titulo">{{ t('Pedidos recebidos') }}</h2>
    <ul class="pessoas">
      <li v-for="p in lista.recebidos" :key="p.uuid">
        <span class="inicial" aria-hidden="true"><CabecaSkin :skin="skinDe(p.uuid)" :tamanho="34" /></span>
        <span class="nome">{{ p.nome }}</span>
        <span class="espaco" />
        <button type="button" class="botao" @click="responder(p.uuid, true)">{{ t('Aceitar') }}</button>
        <button type="button" class="botao-2" @click="responder(p.uuid, false)">{{ t('Recusar') }}</button>
      </li>
    </ul>
  </section>

  <section v-if="pendentes.length" class="cartao secao">
    <h2 class="titulo">{{ t('Convites para jogar') }}</h2>
    <ul class="pessoas">
      <li v-for="c in pendentes" :key="c.id">
        <span class="inicial" aria-hidden="true"><CabecaSkin :skin="skinDe(c.uuid)" :tamanho="34" /></span>
        <span class="dados">
          <span class="nome">{{ c.nome }}</span>
          <span class="apagado">{{ textoServidorConvite(c.servidor) }} · {{ t('Expira em {tempo}', { tempo: tempoRestante(c, agora) }) }}</span>
        </span>
        <span class="espaco" />
        <span v-if="entrando === c.id" class="apagado" role="status">{{ t('Entrando no servidor…') }}</span>
        <button type="button" class="botao" :disabled="!!entrando" @click="responderAoConvite(c, true)">{{ t('Aceitar') }}</button>
        <button type="button" class="botao-2" :disabled="!!entrando" @click="responderAoConvite(c, false)">{{ t('Recusar') }}</button>
      </li>
    </ul>
    <small class="apagado">{{ t('O jogo aberto vai entrar no servidor.') }}</small>
  </section>

  <AmigosJogarJunto />

  <section class="cartao secao">
    <div class="topo-secao">
      <h2 class="titulo">{{ t('Seus amigos') }}</h2>
      <NuxtLink to="/servidores" class="botao-2 pequeno"><AmigosIconeLucide nome="server" />{{ t('Ver servidores') }}</NuxtLink>
    </div>
    <p v-if="!lista && !erro && noApp" class="apagado" role="status">{{ t('Carregando amigos…') }}</p>
    <p v-if="lista && !lista.amigos.length" class="apagado">{{ t('Ainda nenhum. Mande um pedido pelo nick acima.') }}</p>
    <ul class="pessoas">
      <li v-for="a in lista?.amigos ?? []" :key="a.uuid" :class="{ off: !a.online }">
        <span class="inicial" aria-hidden="true"><CabecaSkin :skin="skinDe(a.uuid)" :tamanho="34" /><i class="bolinha" :class="a.online ? (a.status === 'jogando' ? 'jogando' : 'on') : ''" /></span>
        <span class="dados">
          <span class="nome">{{ a.nome }}</span>
          <template v-if="jogandoDe(a)">
            <span class="jogando-em">
              <img v-if="jogandoDe(a)!.instancia!.icone && !iconesQuebrados.has(a.uuid + 'i')" :src="jogandoDe(a)!.instancia!.icone!" class="mini" alt="" @error="iconesQuebrados.add(a.uuid + 'i')">
              <AmigosIconeLucide v-else nome="pacote" :tamanho="18" class="mini vazio" />
              <span>{{ modpackNome(jogandoDe(a)!) }}</span>
            </span>
            <span v-if="jogandoDe(a)!.mundo" class="jogando-em apagado">
              <template v-if="jogandoDe(a)!.mundo!.tipo === 'servidor'">
                <img v-if="jogandoDe(a)!.mundo!.icone && !iconesQuebrados.has(a.uuid + 's')" :src="jogandoDe(a)!.mundo!.icone!" class="mini" alt="" @error="iconesQuebrados.add(a.uuid + 's')">
                <AmigosIconeLucide v-else nome="server" :tamanho="18" class="mini vazio" />
                <span>{{ mundoNome(jogandoDe(a)!) }}</span>
              </template>
              <template v-else>
                <AmigosIconeLucide nome="usuario" :tamanho="18" class="mini vazio" />
                <span>{{ t('Singleplayer') }}</span>
              </template>
            </span>
          </template>
          <span v-else class="apagado">{{ textoAmigo(a) }}</span>
          <span v-if="jogandoDe(a) && motivoSessao(a)" class="motivo apagado">{{ motivoSessao(a) }}</span>
        </span>
        <span class="espaco" />
        <span class="acoes">
          <button v-if="jogandoDe(a) && sessoes[a.uuid]?.instalar && !sessoes[a.uuid]?.instancias.length" type="button" class="botao-2 pequeno" :disabled="instalando === a.uuid" @click="instalarModpack(a)">
            <AmigosIconeLucide nome="baixar" />{{ instalando === a.uuid ? t('Instalando…') : t('Instalar modpack') }}
          </button>
          <button v-if="jogandoDe(a)" type="button" class="botao pequeno" :disabled="!!motivoSessao(a) || !!entrandoAmigo" :title="motivoSessao(a) || undefined" @click="entrarNaSessaoDe(a)">
            <AmigosIconeLucide nome="entrar" />{{ entrandoAmigo === a.uuid ? t('Entrando…') : t('Entrar na sessão') }}
          </button>
          <button v-if="a.online" type="button" class="botao-2 pequeno" :disabled="!servidorAtual" :title="servidorAtual ? undefined : t('Entre em um servidor para convidar')" @click="convidarAmigo(a)"><AmigosIconeLucide nome="convidar" />{{ t('Convidar') }}</button>
          <button type="button" class="botao-2 pequeno destrutivo" :aria-label="t('Remover {nome}', { nome: a.nome })" @click="remover = a"><AmigosIconeLucide nome="trash" />{{ t('Remover') }}</button>
        </span>
      </li>
    </ul>
  </section>

  <section v-if="lista?.enviados.length" class="cartao secao">
    <h2 class="titulo">{{ t('Pedidos enviados') }}</h2>
    <ul class="pessoas">
      <li v-for="p in lista.enviados" :key="p.uuid">
        <span class="inicial" aria-hidden="true"><CabecaSkin :skin="skinDe(p.uuid)" :tamanho="34" /></span>
        <span class="nome">{{ p.nome }}</span>
        <span class="espaco" />
        <button type="button" class="botao-2 pequeno" @click="cancelar(p.uuid)"><AmigosIconeLucide nome="x" />{{ t('Cancelar') }}</button>
      </li>
    </ul>
  </section>

  <Modal :aberto="!!remover" :titulo="t('Remover amigo?')" @fechar="remover = null">
    <p v-if="remover">{{ t('{nome} sai da sua lista e você some da lista dele.', { nome: remover.nome }) }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="remover = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao-2 destrutivo" @click="confirmarRemocao()"><AmigosIconeLucide nome="trash" />{{ t('Remover') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!escolher" :titulo="t('Escolha a instância')" @fechar="escolher = null">
    <p v-if="escolher">{{ t('Qual instância abrir para entrar com {nome}?', { nome: escolher.nome }) }}</p>
    <ul v-if="escolher" class="opcoes">
      <li v-for="i in sessoes[escolher.uuid]?.instancias ?? []" :key="i.id">
        <button type="button" class="opcao" @click="conectar(escolher!, i.id)">
          <strong>{{ i.nome }}</strong>
          <span class="apagado">{{ i.versao }} · {{ i.loader }}<template v-if="i.mesmaVersao"> · {{ t('mesma versão') }}</template></span>
        </button>
      </li>
    </ul>
    <template #botoes>
      <button type="button" class="botao-2" @click="escolher = null">{{ t('Cancelar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.secao { padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; }
.secao h2 { margin: 0; font-size: 20px; }
.adicionar { display: flex; gap: 10px; flex-wrap: wrap; }
.adicionar input { flex: 1; min-width: 200px; background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 10px 12px; font: inherit; font-size: 14px; }
.pessoas { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
.pessoas li { display: flex; align-items: center; gap: 12px; }
.pessoas li.off { opacity: 0.6; }
.inicial { position: relative; width: 34px; height: 34px; flex: none; display: grid; place-items: center; }
.bolinha { position: absolute; right: -4px; bottom: -4px; width: 11px; height: 11px; border-radius: 50%; background: #5b5670; border: 2px solid var(--superficie); }
.bolinha.on { background: #4ade80; }
.bolinha.jogando { background: var(--roxo, #7c3aed); }
.dados { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.dados .apagado { font-size: 13px; word-break: break-word; }
.nome { font-weight: 600; }
.espaco { flex: 1; }
.topo-secao { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.pessoas li { flex-wrap: wrap; }
.acoes { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; justify-content: flex-end; }
.pequeno { min-height: 34px; padding: 0 12px; font-size: 13px; }
.botao.pequeno { padding: 0 16px; font-size: 14px; }
.destrutivo { color: #fca5a5; border-color: #7f1d1d; }
.botao-2.destrutivo:hover { color: #fecaca; border-color: #f87171; background: rgba(248, 113, 113, 0.1); }
.jogando-em { display: flex; align-items: center; gap: 8px; font-size: 13px; min-width: 0; }
.mini { width: 18px; height: 18px; flex: none; object-fit: cover; image-rendering: pixelated; }
.mini.vazio { color: var(--lilas); }
.motivo { font-size: 12px; }
.opcoes { list-style: none; margin: 12px 0 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
.opcao { width: 100%; display: flex; flex-direction: column; gap: 2px; align-items: flex-start; text-align: left; padding: 10px 12px; background: var(--superficie-2); color: var(--texto); border: 1px solid var(--borda-forte); }
.opcao:hover { border-color: var(--lilas); }
.erro { color: #fca5a5; margin: 0; }
.ok { color: #86efac; margin: 0; }
</style>
