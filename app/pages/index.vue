<script setup lang="ts">
import { iconeGuardado, listarServidores, pingServidor, type Servidor, type Status } from '~/composables/useServidores'
import { carregarAmigos, skinDe, textoAmigo, useAmigos } from '~/composables/useAmigos'
import { enviarCrash, fecharJogo, jogar, porcentagem, textoEtapa, useJogo } from '~/composables/useJogo'
import { lerConfig } from '~/composables/useConfig'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias, haQuanto, porUltimoJogo, rotuloLoader, tempoJogado, useInstancias } from '~/composables/useInstancias'
import { textoClient, useClient, verificarClient } from '~/composables/useClient'
import { contaAtiva, useContas } from '~/composables/useContas'
import { carregarCosmeticos, equipadosDe, useCosmeticos, type ItemCatalogo } from '~/composables/useCosmeticos'

// Seu personagem no destaque: a skin da conta com os cosméticos equipados (sem conta, o gato).
const contas = useContas()
const conta = computed(() => contaAtiva(contas.value))
const cosmeticos = useCosmeticos()
const vestidos = computed<ItemCatalogo[]>(() => {
  const eq = equipadosDe(cosmeticos.value)
  return cosmeticos.value.itens.filter((i) => eq[i.tipo] === i.id)
})
watch(() => conta.value?.id, (id) => { if (id && noTauri()) void carregarCosmeticos() }, { immediate: true })

const client = useClient()
const ehPvp = computed(() => escolhida.value === 'pvp-classico')

const lista = useInstancias()
/** Cartões no Início: as jogadas por último primeiro ("continuar jogando"); o resto fica em Instâncias. */
const MAX_CARTOES = 4
const ordenadas = computed(() => porUltimoJogo(lista.value))
const instancias = computed(() =>
  ordenadas.value.slice(0, MAX_CARTOES).map((i) => ({
    id: i.id,
    versao: i.versao,
    loader: rotuloLoader(i.loader),
    desc: nomeInstancia(i),
    icone: i.icone,
    dados: i.iconeDados,
    quando: i.ultimoJogo ? [haQuanto(i.ultimoJogo), tempoJogado(i.tempoJogadoS)].filter(Boolean).join(' · ') : '',
  })),
)
const escondidas = computed(() => Math.max(0, lista.value.length - MAX_CARTOES))
const jogo = useJogo()
const escolhida = ref(jogo.value.instancia ?? ordenadas.value[0]?.id ?? 'pvp-classico')
// Ao carregar a lista, cai na última jogada (se ninguém escolheu nada nem o jogo está aberto).
let tocou = false
watch(ordenadas, (o) => {
  if (!tocou && !jogo.value.instancia && o[0]) escolhida.value = o[0].id
})
// Jogo aberto pela bandeja, por atalho ou pelo Ctrl+K: o cartão acompanha.
watch(() => jogo.value.instancia, (i) => { if (i) escolhida.value = i })
function escolher(id: string) {
  tocou = true
  escolhida.value = id
}
const atual = computed(() => instancias.value.find((i) => i.id === escolhida.value) ?? instancias.value[0]!)
const tituloDestaque = computed(() => {
  if (jogo.value.fase === 'rodando') return t('Bom jogo!')
  return lista.value.some((i) => i.ultimoJogo) ? t('Continuar jogando') : t('Pronto para jogar')
})
const ocupado = computed(() => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando')
const pct = computed(() => porcentagem(jogo.value))
const noApp = ref(false)
onMounted(() => {
  noApp.value = noTauri()
  void carregarInstancias().catch(() => {})
})

// Crash: causa em uma linha, abrir o arquivo e mandar o relatório (se o envio automático estiver desligado).
const envioAutomatico = ref(false)
const enviandoCrash = ref<'' | 'enviando' | 'enviado' | 'erro'>('')
watch(() => jogo.value.crash, async (c) => {
  enviandoCrash.value = ''
  if (c && noTauri()) envioAutomatico.value = (await lerConfig().catch(() => null))?.config.relatorioCrash ?? false
})
async function mandarCrash() {
  const c = jogo.value.crash
  if (!c) return
  enviandoCrash.value = 'enviando'
  try {
    await enviarCrash(c.instancia, c.crash)
    enviandoCrash.value = 'enviado'
  } catch {
    enviandoCrash.value = 'erro'
  }
}

const caixaLog = ref<HTMLElement | null>(null)
const logAberto = ref(false)
watch(
  () => jogo.value.log.length,
  async () => {
    await nextTick()
    if (caixaLog.value) caixaLog.value.scrollTop = caixaLog.value.scrollHeight
  },
)
watch(() => jogo.value.fase, (f) => { if (f === 'falhou') logAberto.value = true })
const amigos = useAmigos()
const amigosOnline = computed(() => (amigos.value?.amigos ?? []).filter((a) => a.online).slice(0, 6))
onMounted(() => void carregarAmigos())

// Servidores no cartão do Início (os 3 primeiros, com ping).
const servidores = ref<Servidor[]>([])
const pings = ref<Record<string, Status | null>>({})
function textoPing(endereco: string) {
  const p = pings.value[endereco]
  if (p === undefined) return t('Medindo…')
  if (p === null) return t('Fora do ar')
  return t('{online} online · {ms} ms', { online: p.online.toLocaleString(localidade()), ms: p.latenciaMs })
}
onMounted(async () => {
  if (!noTauri()) return
  try {
    servidores.value = (await listarServidores()).slice(0, 3)
    for (const s of servidores.value) pingServidor(s.endereco).then((st) => { pings.value[s.endereco] = st }).catch(() => { pings.value[s.endereco] = null })
  } catch { /* sem núcleo: fica o texto de sempre */ }
})
</script>

<template>
  <Cabecalho :titulo="t('Início')" />
  <section class="cartao destaque">
    <div v-if="conta" class="personagem"><PreviewJogador :skin="conta.skin" :itens="vestidos" :rotulo="conta.nome" /></div>
    <img v-else class="gato" src="/mascote.svg" alt="" width="260" height="280">
    <div class="topo">
      <h2 class="titulo">{{ tituloDestaque }}</h2>
      <p class="apagado">{{ t('Escolha a instância. O Ligeirinho instala o jogo, o loader e o Java sozinho.') }}</p>
    </div>
    <div class="versoes" role="radiogroup" :aria-label="t('Versão do jogo')">
      <button
        v-for="i in instancias" :key="i.id" type="button" role="radio" :aria-checked="escolhida === i.id"
        class="versao" :class="{ ativa: escolhida === i.id }" :disabled="ocupado" @click="escolher(i.id)"
      >
        <IconeInstancia :icone="i.icone" :dados="i.dados" :tamanho="44" />
        <span class="textos">
          <span class="titulo numero">{{ i.versao }}</span>
          <span class="loader">{{ i.loader }}</span>
          <span class="apagado desc">{{ i.desc }}</span>
          <span v-if="i.quando" class="apagado quando">{{ i.quando }}</span>
        </span>
      </button>
      <NuxtLink v-if="escondidas" to="/instancias" class="mais">{{ escondidas === 1 ? t('+1 instância') : t('+{n} instâncias', { n: escondidas }) }}</NuxtLink>
    </div>
    <div class="jogar">
      <button v-if="jogo.fase !== 'rodando'" type="button" class="botao grande" :disabled="ocupado || !noApp" @click="jogar(escolhida)">
        {{ jogo.fase === 'preparando' ? `${pct}%` : t('JOGAR »') }}
      </button>
      <button v-else type="button" class="botao-2" @click="fecharJogo()">{{ t('Fechar o jogo') }}</button>
      <span v-if="jogo.fase === 'preparando'" class="apagado" aria-live="polite">{{ textoEtapa(jogo) }}</span>
      <span v-else-if="jogo.fase === 'rodando'" class="apagado">{{ t('{versao} {loader} aberto. O log está logo abaixo.', { versao: atual.versao, loader: atual.loader }) }}</span>
      <span v-else-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para jogar.') }}</span>
      <span v-else class="apagado">{{ atual.versao }} {{ atual.loader }} · {{ atual.desc }}</span>
    </div>
    <div v-if="jogo.fase === 'preparando'" class="barra" role="progressbar" :aria-valuenow="pct" aria-valuemin="0" aria-valuemax="100" :aria-label="t('Progresso do download')">
      <div :style="{ width: pct + '%' }" />
    </div>
    <p v-if="noApp && ehPvp && jogo.fase !== 'rodando'" class="estado-client" :class="client?.fase" aria-live="polite">
      <span class="ponto" aria-hidden="true" />
      {{ textoClient(client) }}
      <button v-if="client?.fase === 'erro'" type="button" class="link" @click="verificarClient()">{{ t('Tentar de novo') }}</button>
    </p>
    <p v-if="jogo.fase === 'falhou' || jogo.mensagem" class="erro" role="alert">{{ jogo.fase === 'falhou' ? t('Não deu para abrir o jogo: {erro}', { erro: jogo.mensagem }) : jogo.mensagem }}</p>
  </section>

  <section v-if="jogo.crash && jogo.fase !== 'rodando' && jogo.fase !== 'preparando'" class="cartao crash" role="alert">
    <h2 class="titulo">{{ t('O jogo fechou com erro') }}</h2>
    <p v-if="jogo.crash.crash.resumo" class="causa"><code>{{ jogo.crash.crash.resumo }}</code></p>
    <p class="apagado">{{ t('Mods incompatíveis e pouca memória são as causas mais comuns. O arquivo abaixo mostra o que aconteceu.') }}</p>
    <div class="acoes-crash">
      <NuxtLink class="botao-2" :to="{ path: '/logs', query: { instancia: jogo.crash.instancia, arquivo: jogo.crash.crash.arquivo } }">{{ t('Ver o que aconteceu') }}</NuxtLink>
      <span v-if="envioAutomatico" class="apagado">{{ t('Relatório enviado automaticamente.') }}</span>
      <template v-else>
        <button type="button" class="botao-2" :disabled="enviandoCrash === 'enviando' || enviandoCrash === 'enviado'" @click="mandarCrash">
          {{ enviandoCrash === 'enviado' ? t('Relatório enviado') : enviandoCrash === 'enviando' ? t('Enviando…') : t('Enviar relatório anônimo') }}
        </button>
        <span v-if="enviandoCrash === 'erro'" class="erro">{{ t('Não deu para enviar agora.') }}</span>
      </template>
      <button type="button" class="link-fechar" @click="jogo.crash = null">{{ t('Dispensar') }}</button>
    </div>
  </section>

  <details v-if="jogo.log.length" class="cartao log" :open="logAberto" @toggle="logAberto = ($event.target as HTMLDetailsElement).open">
    <summary>{{ t('Log do jogo') }} <span class="apagado">{{ jogo.log.length === 1 ? t('(1 linha)') : t('({n} linhas)', { n: jogo.log.length }) }}</span></summary>
    <pre ref="caixaLog">{{ jogo.log.join('\n') }}</pre>
    <NuxtLink :to="{ path: '/logs', query: { instancia: jogo.instancia ?? undefined } }" class="todos-logs">{{ t('Abrir no visualizador de logs') }}</NuxtLink>
  </details>

  <div class="paineis">
    <section class="cartao painel">
      <h2 class="titulo">{{ t('Amigos online') }}</h2>
      <p v-if="!amigosOnline.length" class="apagado">{{ amigos ? t('Nenhum amigo online agora.') : t('Adicione amigos e veja aqui quem está jogando.') }}</p>
      <ul v-else class="amigos-on">
        <li v-for="a in amigosOnline" :key="a.uuid" class="com-icone"><CabecaSkin :skin="skinDe(a.uuid)" :tamanho="24" /><strong>{{ a.nome }}</strong> <span class="apagado">{{ textoAmigo(a) }}</span></li>
      </ul>
      <NuxtLink to="/amigos" class="botao-2 ver-mais"><Icone nome="amigos" :tamanho="16" />{{ t('Ver amigos') }}</NuxtLink>
    </section>
    <section class="cartao painel">
      <h2 class="titulo">{{ t('Servidores da galera') }}</h2>
      <p v-if="!servidores.length" class="apagado">{{ t('Ping e jogadores online, entrar com um clique.') }}</p>
      <ul v-else class="amigos-on">
        <li v-for="s in servidores" :key="s.endereco" class="com-icone">
          <img v-if="pings[s.endereco]?.icone ?? iconeGuardado(s.endereco)" :src="(pings[s.endereco]?.icone ?? iconeGuardado(s.endereco))!" alt="" width="24" height="24" class="icone-servidor">
          <span v-else class="icone-servidor vazio" aria-hidden="true"><Icone nome="servidores" :tamanho="14" /></span>
          <strong>{{ s.nome }}</strong> <span class="apagado">{{ textoPing(s.endereco) }}</span>
        </li>
      </ul>
      <NuxtLink to="/servidores" class="botao-2 ver-mais"><Icone nome="servidores" :tamanho="16" />{{ t('Ver servidores') }}</NuxtLink>
    </section>
  </div>
</template>

<style scoped>
.estado-client { display: flex; align-items: center; gap: 8px; margin: 0; font-size: 13px; color: var(--apagado); position: relative; }
.estado-client .ponto { width: 7px; height: 7px; border-radius: 50%; background: var(--lilas); }
.estado-client.pronto .ponto { background: #4ade80; }
.estado-client.erro { color: #fca5a5; }
.estado-client.erro .ponto { background: #f87171; }
.estado-client .link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 13px; }
.destaque { position: relative; overflow: hidden; padding: 40px; display: flex; flex-direction: column; gap: 28px; }
.gato { position: absolute; right: 40px; top: 16px; pointer-events: none; }
.personagem { position: absolute; right: 24px; top: 0; bottom: 0; width: 280px; }
.topo, .versoes, .jogar, .barra, .erro { position: relative; }
.topo h2 { margin: 0; font-size: 56px; line-height: 1; }
.topo p { margin: 6px 0 0; font-size: 16px; }
.versoes { display: flex; gap: 16px; flex-wrap: wrap; }
.versao { display: flex; align-items: center; gap: 14px; min-width: 200px; padding: 18px 22px; text-align: left; color: var(--texto); background: var(--menu); border: 2px solid var(--borda); }
.versao.ativa { background: var(--superficie-2); border-color: var(--roxo); }
.versao:disabled { cursor: default; opacity: 0.7; }
.textos { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; }
.numero { font-size: 30px; line-height: 1; }
.loader { font-weight: 600; font-size: 14px; }
.desc { font-size: 13px; }
.quando { font-size: 12px; }
.mais { align-self: center; color: var(--lilas-claro); font-size: 14px; }
.jogar { display: flex; align-items: center; gap: 24px; flex-wrap: wrap; }
.grande { min-height: 64px; min-width: 240px; padding: 0 56px; font-size: 30px; font-weight: 900; letter-spacing: 1px; transform: skewX(-14deg); }
.barra { height: 6px; background: #221d2e; margin-top: -12px; }
.barra div { height: 100%; background: var(--roxo); transition: width 0.2s; }
.erro { margin: 0; color: #fca5a5; }
.log { padding: 0; }
.log summary { padding: 16px 20px; cursor: pointer; font-weight: 600; }
.log pre { margin: 0; max-height: 320px; overflow: auto; padding: 0 20px 16px; font-size: 12px; line-height: 1.5; color: var(--texto-2); white-space: pre-wrap; word-break: break-word; }
.paineis { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px; }
.painel { padding: 24px; }
.painel h2 { margin: 0 0 12px; font-size: 20px; font-weight: 800; }
.painel p { margin: 0; line-height: 1.5; font-size: 14px; }
@media (max-width: 1100px) { .gato, .personagem { opacity: 0.25; pointer-events: none; } }
.amigos-on { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
.com-icone { display: flex; align-items: center; gap: 8px; }
.icone-servidor { width: 24px; height: 24px; flex: none; image-rendering: pixelated; }
.icone-servidor.vazio { display: grid; place-items: center; background: var(--superficie-2); color: var(--apagado); }
.crash { padding: 24px; border-color: #7f1d1d; display: flex; flex-direction: column; gap: 10px; }
.crash h2 { margin: 0; font-size: 22px; color: #fca5a5; }
.crash p { margin: 0; }
.causa code { font-size: 13px; color: #fecaca; word-break: break-word; }
.acoes-crash { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
.acoes-crash .botao-2 { text-decoration: none; }
.link-fechar { margin-left: auto; background: none; border: 0; color: var(--apagado); text-decoration: underline; font: inherit; font-size: 14px; cursor: pointer; }
.todos-logs { display: inline-block; margin: 0 20px 16px; font-size: 14px; }
.ver-mais { display: inline-flex; align-items: center; gap: 8px; min-height: 36px; margin-top: 12px; padding: 0 14px; font-size: 14px; text-decoration: none; }
</style>
