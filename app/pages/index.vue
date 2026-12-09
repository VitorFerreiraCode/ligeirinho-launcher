<script setup lang="ts">
import { carregarAmigos, textoAmigo, useAmigos } from '~/composables/useAmigos'
import { fecharJogo, jogar, porcentagem, textoEtapa, useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias, rotuloLoader, useInstancias } from '~/composables/useInstancias'
import { textoClient, useClient, verificarClient } from '~/composables/useClient'

const client = useClient()
const ehPvp = computed(() => escolhida.value === 'pvp-classico')

const lista = useInstancias()
const instancias = computed(() => lista.value.map((i) => ({ id: i.id, versao: i.versao, loader: rotuloLoader(i.loader), desc: i.nome, icone: i.icone, dados: i.iconeDados })))
const jogo = useJogo()
const escolhida = ref(jogo.value.instancia ?? 'pvp-classico')
const atual = computed(() => instancias.value.find((i) => i.id === escolhida.value) ?? instancias.value[0]!)
const ocupado = computed(() => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando')
const pct = computed(() => porcentagem(jogo.value))
const noApp = ref(false)
onMounted(() => {
  noApp.value = noTauri()
  void carregarInstancias().catch(() => {})
})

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
</script>

<template>
  <Cabecalho titulo="Início" />
  <section class="cartao destaque">
    <img class="gato" src="/mascote.svg" alt="" width="260" height="280">
    <div class="topo">
      <h2 class="titulo">{{ jogo.fase === 'rodando' ? 'Bom jogo!' : 'Pronto para jogar' }}</h2>
      <p class="apagado">Escolha a instância. O Ligeirinho instala o jogo, o loader e o Java sozinho.</p>
    </div>
    <div class="versoes" role="radiogroup" aria-label="Versão do jogo">
      <button
        v-for="i in instancias" :key="i.id" type="button" role="radio" :aria-checked="escolhida === i.id"
        class="versao" :class="{ ativa: escolhida === i.id }" :disabled="ocupado" @click="escolhida = i.id"
      >
        <IconeInstancia :icone="i.icone" :dados="i.dados" :tamanho="44" />
        <span class="textos">
          <span class="titulo numero">{{ i.versao }}</span>
          <span class="loader">{{ i.loader }}</span>
          <span class="apagado desc">{{ i.desc }}</span>
        </span>
      </button>
    </div>
    <div class="jogar">
      <button v-if="jogo.fase !== 'rodando'" type="button" class="botao grande" :disabled="ocupado || !noApp" @click="jogar(escolhida)">
        {{ jogo.fase === 'preparando' ? `${pct}%` : 'JOGAR »' }}
      </button>
      <button v-else type="button" class="botao-2" @click="fecharJogo()">Fechar o jogo</button>
      <span v-if="jogo.fase === 'preparando'" class="apagado" aria-live="polite">{{ textoEtapa(jogo) }}</span>
      <span v-else-if="jogo.fase === 'rodando'" class="apagado">{{ atual.versao }} {{ atual.loader }} aberto. O log está logo abaixo.</span>
      <span v-else-if="!noApp" class="apagado">Abra pelo app (pnpm app:dev) para jogar.</span>
      <span v-else class="apagado">{{ atual.versao }} {{ atual.loader }} · {{ atual.desc }}</span>
    </div>
    <div v-if="jogo.fase === 'preparando'" class="barra" role="progressbar" :aria-valuenow="pct" aria-valuemin="0" aria-valuemax="100" aria-label="Progresso do download">
      <div :style="{ width: pct + '%' }" />
    </div>
    <p v-if="noApp && ehPvp && jogo.fase !== 'rodando'" class="estado-client" :class="client?.fase" aria-live="polite">
      <span class="ponto" aria-hidden="true" />
      {{ textoClient(client) }}
      <button v-if="client?.fase === 'erro'" type="button" class="link" @click="verificarClient()">Tentar de novo</button>
    </p>
    <p v-if="jogo.fase === 'falhou' || jogo.mensagem" class="erro" role="alert">{{ jogo.fase === 'falhou' ? 'Não deu para abrir o jogo: ' : '' }}{{ jogo.mensagem }}</p>
  </section>

  <details v-if="jogo.log.length" class="cartao log" :open="logAberto" @toggle="logAberto = ($event.target as HTMLDetailsElement).open">
    <summary>Log do jogo <span class="apagado">({{ jogo.log.length }} linhas)</span></summary>
    <pre ref="caixaLog">{{ jogo.log.join('\n') }}</pre>
  </details>

  <div class="paineis">
    <section class="cartao painel">
      <h2 class="titulo">Amigos online</h2>
      <p v-if="!amigosOnline.length" class="apagado">{{ amigos ? 'Nenhum amigo online agora.' : 'Adicione amigos e veja aqui quem está jogando.' }}</p>
      <ul v-else class="amigos-on">
        <li v-for="a in amigosOnline" :key="a.uuid"><strong>{{ a.nome }}</strong> <span class="apagado">{{ textoAmigo(a) }}</span></li>
      </ul>
      <NuxtLink to="/amigos" class="ver-amigos">Ver amigos</NuxtLink>
    </section>
    <section class="cartao painel">
      <h2 class="titulo">Servidores da galera</h2>
      <p class="apagado">Ping e jogadores online, entrar com um clique.</p>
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
@media (max-width: 1100px) { .gato { opacity: 0.25; } }
.amigos-on { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
.ver-amigos { color: var(--lilas-claro); font-size: 14px; }
</style>
