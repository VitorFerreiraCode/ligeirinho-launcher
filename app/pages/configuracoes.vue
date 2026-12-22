<script setup lang="ts">
// Configurações por categoria: submenu à esquerda, uma categoria por vez (?secao= na URL).
import { invoke } from '@tauri-apps/api/core'
import { infoApp, noTauri, type InfoApp } from '~/composables/useNucleo'
import { textoClient, useClient, verificarClient } from '~/composables/useClient'
import { useAdmin } from '~/composables/useAdmin'
import { abrirDiscord, cancelarVinculoDiscord, desvincularDiscord, textoVinculo, vincularDiscord } from '~/composables/useDiscord'
import { PERFIS, type Config, type ConfigTela } from '~/composables/useConfig'
import type { Idioma } from '~/composables/useIdioma'
import { detectarJavas, type JavaEncontrado } from '~/composables/useJava'
import { comValorAtual, opcoesMinima } from '~/lib/java'

const CATEGORIAS = [
  { id: 'geral', rotulo: _t('Geral'), icone: 'configuracoes' },
  { id: 'jogo', rotulo: _t('Jogo'), icone: 'inicio' },
  { id: 'java', rotulo: _t('Java e memória'), icone: 'instancias' },
  { id: 'premium', rotulo: _t('Premium'), icone: 'cosmeticos' },
  { id: 'key', rotulo: _t('Ativar key'), icone: 'testes' },
  { id: 'social', rotulo: _t('Discord e amigos'), icone: 'amigos' },
  { id: 'downloads', rotulo: _t('Downloads e client'), icone: 'conteudo' },
  { id: 'privacidade', rotulo: _t('Privacidade'), icone: 'contas' },
  { id: 'admin', rotulo: _t('Administração'), icone: 'admin' },
  { id: 'avancado', rotulo: _t('Avançado'), icone: 'testes' },
  { id: 'ajuda', rotulo: _t('Ajuda'), icone: 'ajuda' },
  { id: 'sobre', rotulo: _t('Sobre'), icone: 'mundos' },
] as const
type Categoria = (typeof CATEGORIAS)[number]['id']

const rota = useRoute()
// Avançado só tem o servidor de teste: aparece só para admin ou owner (o núcleo confere de novo ao gravar).
const servidorTeste = ref<{ permitido: boolean; emUso: string | null } | null>(null)
const categorias = computed(() => CATEGORIAS.filter((c) => c.id !== 'avancado' || servidorTeste.value?.permitido))
const urlTeste = ref('')
const trocando = ref(false)
const erroTeste = ref('')

async function trocarServidor(url: string) {
  trocando.value = true
  erroTeste.value = ''
  try {
    await invoke('servidor_teste_gravar', { url }) // dá certo = o launcher reabre
  } catch (e) {
    erroTeste.value = String(e)
    trocando.value = false
  }
}

const secao = computed<Categoria>(() => (categorias.value.some((c) => c.id === rota.query.secao) ? (rota.query.secao as Categoria) : 'geral'))
const irPara = (id: Categoria) => navigateTo({ query: { ...rota.query, secao: id } }, { replace: true })

const idioma = useIdioma()
const enfeites = useEnfeitesLigados()
const epocaNatal = useEpocaNatal()
const relatando = useRelatarBug()
const info = ref<InfoApp | null>(null)
const tela = ref<ConfigTela | null>(null)
const cfg = ref<Config | null>(null)
const erro = ref('')
const salvo = ref(false)
const limpando = ref(false)
const limpeza = ref('')
const client = useClient()
interface Gpus { hibrida: boolean; nvidia: boolean; amd: boolean; intel: boolean }
const gpus = ref<Gpus | null>(null)
const textoGpu = computed(() => {
  const g = gpus.value
  if (!g) return t('Detectada ao jogar')
  const nomes = [g.nvidia && 'NVIDIA', g.amd && 'AMD', g.intel && 'Intel'].filter(Boolean).join(' + ')
  if (g.hibrida) return t('{placas}: abre na dedicada', { placas: nomes })
  return nomes || t('Detectada ao jogar')
})

async function limparCache() {
  limpando.value = true
  try {
    const b = await invoke<number>('cache_limpar')
    limpeza.value = b ? t('{mb} MB liberados.', { mb: (b / 1024 / 1024).toFixed(1) }) : t('Nada para limpar: tudo no cache ainda é usado por alguma instância.')
  } catch (e) {
    limpeza.value = String(e)
  } finally {
    limpando.value = false
  }
}

/** Estágio pela versão (decisão 0007 do client): 0.0.N pré-alpha, -alpha.N, -beta.N, -rc.N, sem sufixo estável. */
function estagio(v: string): string {
  if (v.startsWith('0.0.')) return t('pré-alpha')
  if (v.includes('-alpha')) return 'alpha'
  if (v.includes('-beta')) return 'beta'
  if (v.includes('-rc')) return 'release candidate'
  return t('estável')
}

const RESOLUCOES: [number, number][] = [[854, 480], [1280, 720], [1600, 900], [1920, 1080], [2560, 1440]]
const opcoesResolucao = computed(() => {
  const l = RESOLUCOES.map(([w, h]) => ({ valor: `${w}x${h}`, rotulo: `${w} × ${h}` }))
  const c = cfg.value
  if (c && !RESOLUCOES.some(([w, h]) => w === c.largura && h === c.altura)) l.push({ valor: `${c.largura}x${c.altura}`, rotulo: `${c.largura} × ${c.altura}` })
  return l
})
const resolucao = computed({
  get: () => (cfg.value ? `${cfg.value.largura}x${cfg.value.altura}` : ''),
  set: (v: string) => {
    if (!cfg.value) return
    const [l, a] = v.split('x').map(Number)
    cfg.value.largura = l!
    cfg.value.altura = a!
  },
})

// Argumentos do Java: automáticos (pelo perfil) ou do jogador. O texto só aparece no personalizado.
const personalizado = ref(false)
const argumentosJava = computed({
  get: () => (personalizado.value || cfg.value?.jvmExtra.trim() ? 'personalizado' : 'automatico'),
  set: (v: string) => {
    if (!cfg.value) return
    personalizado.value = v === 'personalizado'
    if (v === 'automatico') cfg.value.jvmExtra = ''
  },
})

// Java por versão: o automático ou um Java do computador. A lista é procurada só ao abrir a seção.
const VERSOES_JAVA = [
  { n: 8, uso: _t('Minecraft 1.16.5 e anteriores') },
  { n: 17, uso: _t('Minecraft 1.17 a 1.20.4') },
  { n: 21, uso: _t('Minecraft 1.20.5 a 1.21') },
  { n: 25, uso: _t('Minecraft 26.1 e mais novos') },
]
const javas = ref<JavaEncontrado[]>([])
const procurandoJavas = ref(false)
async function procurarJavas(forcar = false) {
  procurandoJavas.value = true
  try {
    javas.value = await detectarJavas(forcar)
  } catch (e) {
    erro.value = String(e)
  } finally {
    procurandoJavas.value = false
  }
}
watch(() => secao.value === 'java' && !!cfg.value, (abriu) => {
  if (abriu && noTauri() && !javas.value.length && !procurandoJavas.value) void procurarJavas()
}, { immediate: true })
function definirJavaGlobal(n: number, caminho: string | null | undefined) {
  if (!cfg.value) return
  const l = { ...cfg.value.javas }
  if (caminho) l[n] = caminho
  else delete l[n]
  cfg.value.javas = l
}

// Memória inicial (-Xms): automática ou um valor fixo, nunca acima da máxima.
const opcoesMemoriaMin = computed(() => {
  if (!cfg.value || !tela.value) return []
  const teto = cfg.value.memoriaMb ?? Math.max(1024, tela.value.memoriaTotalMb - 2048)
  const gb = (mb: number) => (mb < 1024 ? `${mb} MB` : `${(mb / 1024).toLocaleString(localidade(), { maximumFractionDigits: 1 })} GB`)
  return [
    { valor: '', rotulo: t('Automática'), detalhe: t('512 MB, ou toda a máxima no perfil Máximo com RAM sobrando') },
    ...comValorAtual(opcoesMinima(teto), cfg.value.memoriaMinMb).map((mb) => ({ valor: String(mb), rotulo: gb(mb) })),
  ]
})
const memoriaMin = computed({
  get: () => (cfg.value?.memoriaMinMb == null ? '' : String(cfg.value.memoriaMinMb)),
  set: (v: string | undefined) => {
    if (cfg.value) cfg.value.memoriaMinMb = v ? Number(v) : null
  },
})
// Baixar a máxima abaixo da mínima puxa a mínima junto (o núcleo faz o mesmo ao gravar).
watch(() => cfg.value?.memoriaMb, (max) => {
  const c = cfg.value
  if (c && max != null && c.memoriaMinMb != null && c.memoriaMinMb > max) c.memoriaMinMb = max
})

onMounted(async () => {
  if (noTauri()) void invoke<Gpus>('gpu_detectada').then((g) => (gpus.value = g)).catch(() => {})
  if (!noTauri()) return
  void invoke<{ permitido: boolean; emUso: string | null }>('servidor_teste_ler').then((s) => {
    servidorTeste.value = s
    urlTeste.value = s.emUso ?? ''
  }).catch(() => {})
  try {
    info.value = await infoApp()
    tela.value = await invoke<ConfigTela>('config_ler')
    cfg.value = { ...tela.value.config }
    // "Vincular agora" do convite único chega aqui já pedindo o vínculo.
    if (rota.query.vincular === '1' && !cfg.value.discordVinculo) {
      await navigateTo({ query: { ...rota.query, vincular: undefined } }, { replace: true })
      void vincular()
    }
  } catch (e) {
    erro.value = String(e)
  }
})

const vinculando = ref(false)
const vinculoOk = ref('')
const vinculoErro = ref('')

async function vincular() {
  vinculando.value = true
  vinculoOk.value = ''
  vinculoErro.value = ''
  try {
    const r = await vincularDiscord()
    if (cfg.value) {
      cfg.value.discordVinculo = r.vinculo
      cfg.value.discordPerguntado = true
    }
    vinculoOk.value = textoVinculo(r)
  } catch (e) {
    // Cancelar também rejeita: só mostra o que não foi cancelamento.
    if (vinculando.value) vinculoErro.value = String(e)
  } finally {
    vinculando.value = false
  }
}

async function cancelarVinculo() {
  vinculando.value = false
  await cancelarVinculoDiscord().catch(() => {})
}

// Sair da tela encerra a espera: senão o próximo "Vincular" diria que já existe um em andamento.
onBeforeUnmount(() => {
  if (vinculando.value) void cancelarVinculo()
})

async function desvincular() {
  vinculoOk.value = ''
  vinculoErro.value = ''
  try {
    await desvincularDiscord()
    useAdmin().value = null // o núcleo encerra a sessão de admin junto com o vínculo
    if (cfg.value) cfg.value.discordVinculo = null
  } catch (e) {
    vinculoErro.value = String(e)
  }
}

/** Mostra o guia de novo: desmarca e recarrega o app no Início. */
async function reverGuia() {
  if (!cfg.value) return
  cfg.value.guiaConcluido = false
  await invoke('config_gravar', { config: cfg.value }).catch(() => {})
  reloadNuxtApp({ path: '/' })
}

let temporizador: ReturnType<typeof setTimeout> | undefined
watch(
  cfg,
  (c, antes) => {
    if (!c || !antes) return
    clearTimeout(temporizador)
    temporizador = setTimeout(async () => {
      try {
        await invoke('config_gravar', { config: c })
        salvo.value = true
        setTimeout(() => (salvo.value = false), 1500)
      } catch (e) {
        erro.value = String(e)
      }
    }, 400)
  },
  { deep: true },
)
</script>

<template>
  <Cabecalho :titulo="t('Configurações')" :sub="t('Valem para todas as instâncias. Salvas na hora.')" />
  <p v-if="!noTauri()" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para mudar as configurações.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>

  <div class="layout">
    <nav class="submenu" :aria-label="t('Categorias')">
      <button
        v-for="c in categorias" :key="c.id" type="button" class="item" :class="{ ativo: secao === c.id }"
        :aria-current="secao === c.id ? 'page' : undefined" @click="irPara(c.id)"
      >
        <Icone :nome="c.icone" />{{ t(c.rotulo) }}
      </button>
      <span v-if="salvo" class="salvo" aria-live="polite">{{ t('Salvo') }}</span>
    </nav>

    <div class="painel-config">
      <!-- Geral: o idioma funciona mesmo sem o núcleo (no navegador). -->
      <section v-if="secao === 'geral'" class="cartao secao">
        <h2 class="titulo">{{ t('Geral') }}</h2>
        <div class="campo">
          <div class="rotulo-campo">
            <span>Idioma · Language</span>
            <small class="apagado">{{ t('O launcher inteiro muda na hora. O jogo segue o idioma escolhido dentro dele.') }}</small>
          </div>
          <Seletor :model-value="idioma" rotulo="Idioma · Language" :opcoes="[{ valor: 'pt', rotulo: 'Português (Brasil)' }, { valor: 'en', rotulo: 'English' }]" @update:model-value="trocarIdioma($event as Idioma)" />
        </div>
        <div v-if="epocaNatal" class="campo">
          <div class="rotulo-campo">
            <span>{{ t('Enfeites de Natal') }}</span>
            <small class="apagado">{{ t('Neve, luzinhas e o gorro do gato no launcher. Somem sozinhos depois de 6 de janeiro.') }}</small>
          </div>
          <label class="marcar"><input :checked="enfeites" type="checkbox" @change="definirEnfeites(($event.target as HTMLInputElement).checked)"> {{ t('Ligado') }}</label>
        </div>
        <template v-if="cfg">
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Quando o jogo abrir') }}</span>
              <small class="apagado">{{ t('O launcher volta sozinho quando o jogo fechar.') }}</small>
            </div>
            <Seletor v-model="cfg.aoJogar" :opcoes="[{ valor: 'manter', rotulo: t('Deixar o launcher aberto') }, { valor: 'minimizar', rotulo: t('Minimizar o launcher') }, { valor: 'esconder', rotulo: t('Esconder o launcher'), detalhe: t('mais leve: libera memória para o jogo') }]" />
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Fechar para a bandeja') }}</span>
              <small class="apagado">{{ t('Fechar a janela deixa o Ligeirinho perto do relógio, com Jogar e Sair no menu. Desligado, fechar a janela fecha o launcher.') }}</small>
            </div>
            <label class="marcar"><input v-model="cfg.bandeja" type="checkbox"> {{ t('Ligado') }}</label>
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Primeiros passos') }}</span>
              <small class="apagado">{{ t('O guia da primeira vez: conta, preferências e onde começar.') }}</small>
            </div>
            <button type="button" class="botao-2" @click="reverGuia">{{ t('Rever') }}</button>
          </div>
        </template>
      </section>

      <template v-if="cfg && tela">
        <section v-if="secao === 'jogo'" class="cartao secao">
          <h2 class="titulo">{{ t('Jogo') }}</h2>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Resolução da janela') }}</span>
              <small class="apagado">{{ t('Tamanho da janela quando o jogo abre.') }}</small>
            </div>
            <Seletor v-model="resolucao" :desativado="cfg.telaCheia" :opcoes="opcoesResolucao" />
          </div>
          <div class="campo">
            <div class="rotulo-campo"><span>{{ t('Tela cheia') }}</span><small class="apagado">{{ t('Abre o jogo em tela cheia.') }}</small></div>
            <label class="marcar"><input v-model="cfg.telaCheia" type="checkbox"> {{ t('Ligada') }}</label>
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Placa de vídeo') }}</span>
              <small class="apagado">{{ t('Automático: em notebooks com duas placas, o jogo abre sempre na mais forte.') }}</small>
            </div>
            <span class="apagado gpu">{{ textoGpu }}</span>
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Backup automático dos mundos') }}</span>
              <small class="apagado">{{ t('Antes de abrir o jogo, guarda os mundos que mudaram (um por dia, ficam os 10 últimos). Veja em Mundos.') }}</small>
            </div>
            <label class="marcar"><input v-model="cfg.backupAutomatico" type="checkbox"> {{ t('Ligado') }}</label>
          </div>
        </section>

        <section v-if="secao === 'java'" class="cartao secao">
          <h2 class="titulo">{{ t('Java e memória') }}</h2>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Perfil de desempenho') }}</span>
              <small class="apagado">{{ t('O Ligeirinho escolhe a memória e o Java pelo seu PC, pela versão do jogo e pelos mods.') }} {{ t('Dá para escolher outro só para uma instância, no menu dela em Instâncias.') }}</small>
            </div>
            <Seletor v-model="cfg.perfil" :rotulo="t('Perfil de desempenho')" :opcoes="PERFIS.map((p) => ({ valor: p.id, rotulo: t(p.rotulo) }))" />
          </div>
          <p class="apagado">{{ t(PERFIS.find((p) => p.id === cfg!.perfil)?.detalhe ?? '') }}</p>
          <div class="rotulo-campo">
            <span>{{ t('Memória do jogo') }}</span>
            <small class="apagado">{{ t('Arraste para escolher. O PC tem {total}; a linha verde é o recomendado para os seus mods.', { total: `${(tela.memoriaTotalMb / 1024).toLocaleString(localidade(), { maximumFractionDigits: 1 })} GB` }) }}</small>
          </div>
          <BarraMemoria v-model="cfg.memoriaMb" :total-mb="tela.memoriaTotalMb" :recomendado-mb="tela.memoriaPorPerfil[cfg.perfil]" />
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Memória mínima') }}</span>
              <small class="apagado">{{ t('Quanto o jogo já pega ao abrir (-Xms). Nunca passa da máxima. Cada instância pode ter a sua.') }}</small>
            </div>
            <Seletor v-model="memoriaMin" :rotulo="t('Memória mínima')" :opcoes="opcoesMemoriaMin" />
          </div>

          <div class="rotulo-campo">
            <span>{{ t('Java de cada versão') }}</span>
            <small class="apagado">{{ t('O Ligeirinho baixa sozinho o Java certo para cada versão do jogo (do 8 ao 25). Se preferir um Java seu, escolha aqui: antes de jogar, ele confere se serve para a instância e, se não servir, avisa e usa o automático.') }}</small>
          </div>
          <div v-for="v in VERSOES_JAVA" :key="v.n" class="campo java">
            <div class="rotulo-campo">
              <span>Java {{ v.n }}</span>
              <small class="apagado">{{ t(v.uso) }}</small>
            </div>
            <SeletorJava
              :model-value="cfg.javas[v.n] ?? null" :javas="javas" :faixa="{ minimo: v.n, maximo: v.n }" :rotulo="`Java ${v.n}`"
              :automatico="t('Automático')" @update:model-value="definirJavaGlobal(v.n, $event)"
            />
          </div>
          <p class="apagado procurar-javas">
            {{ procurandoJavas ? t('Procurando Javas no computador…') : (javas.length === 1 ? t('1 Java encontrado no computador.') : t('{n} Javas encontrados no computador.', { n: javas.length })) }}
            <button type="button" class="link" :disabled="procurandoJavas" @click="procurarJavas(true)">{{ t('Procurar de novo') }}</button>
          </p>

          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Argumentos do Java') }}</span>
              <small class="apagado">{{ t('Escolhidos pelo perfil acima. Mude só se souber o que está fazendo.') }}</small>
            </div>
            <Seletor v-model="argumentosJava" :rotulo="t('Argumentos do Java')" :opcoes="[{ valor: 'automatico', rotulo: t('Automáticos') }, { valor: 'personalizado', rotulo: t('Personalizado') }]" />
          </div>
          <div v-if="argumentosJava === 'personalizado'" class="rotulo-campo">
            <label for="jvm">{{ t('Argumentos do Java') }}</label>
            <small class="apagado">{{ t('Separados por espaço, por exemplo') }} <code>-XX:+UseG1GC</code>. {{ t('Memória (-Xmx/-Xms), classpath e agentes são ignorados.') }}</small>
            <input id="jvm" v-model="cfg.jvmExtra" type="text" class="texto" spellcheck="false" placeholder="-XX:+UseG1GC">
          </div>
        </section>

        <section v-if="secao === 'social'" class="cartao secao">
          <h2 class="titulo">{{ t('Discord e amigos') }}</h2>
          <div class="campo">
            <div class="vinculo">
              <img v-if="cfg.discordVinculo?.avatarUrl" :src="cfg.discordVinculo.avatarUrl" alt="" width="40" height="40" class="avatar" referrerpolicy="no-referrer">
              <div class="rotulo-campo">
                <span>{{ cfg.discordVinculo ? cfg.discordVinculo.nomeExibicao : t('Conta do Discord') }}</span>
                <small class="apagado">
                  <template v-if="vinculando">{{ t('Aguardando a autorização no navegador…') }}</template>
                  <template v-else-if="cfg.discordVinculo">@{{ cfg.discordVinculo.usuario }}</template>
                  <template v-else>{{ t('Vincule para entrar no servidor do Ligeirinho com um clique.') }}</template>
                </small>
              </div>
            </div>
            <button v-if="vinculando" type="button" class="botao-2" @click="cancelarVinculo">{{ t('Cancelar') }}</button>
            <button v-else-if="cfg.discordVinculo" type="button" class="botao-2" @click="desvincular">{{ t('Desvincular') }}</button>
            <button v-else type="button" class="botao" @click="vincular">{{ t('Vincular Discord') }}</button>
          </div>
          <LinkLogin v-if="vinculando" origem="discord" />
          <p v-if="vinculoOk" class="ok" role="status">{{ vinculoOk }}</p>
          <p v-if="vinculoErro" class="erro" role="alert">{{ vinculoErro }}</p>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Servidor do Ligeirinho') }}</span>
              <small class="apagado">{{ t('Novidades, atualizações, suporte e gente para jogar.') }} <code>discord.gg/S6rpXw4njK</code></small>
            </div>
            <button type="button" class="botao-2" @click="abrirDiscord().catch((e) => (vinculoErro = String(e)))">{{ t('Entrar no servidor') }}</button>
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Mostrar no Discord') }}</span>
              <small class="apagado">{{ t('O seu perfil no Discord mostra que você está no Ligeirinho, a instância e há quanto tempo. Só funciona com o Discord aberto.') }}</small>
            </div>
            <label class="marcar"><input v-model="cfg.discord" type="checkbox"> {{ t('Ligado') }}</label>
          </div>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Mostrar o servidor') }}</span>
              <small class="apagado">{{ t('Mostra o endereço do servidor em que você está no Discord e para os seus amigos. Desligado, aparece só "Jogando".') }}</small>
            </div>
            <label class="marcar"><input v-model="cfg.mostrarServidor" type="checkbox"> {{ t('Ligado') }}</label>
          </div>
        </section>

        <section v-if="secao === 'downloads'" class="cartao secao">
          <h2 class="titulo">{{ t('Downloads e client') }}</h2>
          <div class="campo">
            <div class="rotulo-campo">
              <span>{{ t('Cache compartilhado') }}</span>
              <small class="apagado">{{ t('Um mod baixado para uma instância é reaproveitado pelas outras, sem baixar de novo nem ocupar espaço. Downloads que caem continuam de onde pararam.') }}</small>
            </div>
            <button type="button" class="botao-2" :disabled="limpando" @click="limparCache">{{ limpando ? t('Limpando…') : t('Limpar o que não é usado') }}</button>
          </div>
          <p v-if="limpeza" class="apagado" role="status">{{ limpeza }}</p>
          <div class="campo">
            <div class="rotulo-campo">
              <span>Ligeirinho Client</span>
              <small class="apagado">{{ t('O client da instância PvP clássico é baixado e atualizado sozinho, e é obrigatório nela. Os arquivos são conferidos antes de entrar.') }}</small>
              <small>{{ textoClient(client) }}</small>
            </div>
            <button type="button" class="botao-2" :disabled="client?.fase === 'baixando' || client?.fase === 'verificando'" @click="verificarClient()">{{ t('Procurar atualização') }}</button>
          </div>
        </section>

        <section v-if="secao === 'privacidade'" class="cartao secao">
          <h2 class="titulo">{{ t('Privacidade') }}</h2>
          <p class="apagado">{{ t('O que sai do seu PC, relatórios de crash, amigos online e os seus dados na nuvem (LGPD).') }}</p>
          <NuxtLink to="/privacidade" class="botao-2 auto">{{ t('Abrir Privacidade') }}</NuxtLink>
        </section>
      </template>

      <PainelPremium v-if="secao === 'premium'" />
      <PainelKey v-if="secao === 'key'" />
      <PainelAdmin v-if="secao === 'admin'" />
      <section v-if="secao === 'ajuda'" class="cartao secao">
        <h2 class="titulo">{{ t('Ajuda') }}</h2>
        <p class="apagado">{{ t('Algo não funcionou? Conte o que aconteceu. Dá para mandar um print e o log junto.') }}</p>
        <button type="button" class="botao-2 auto" @click="relatando = true">{{ t('Relatar um bug') }}</button>
        <p class="apagado">{{ t('Quer entender um erro do jogo? Os logs mostram o que aconteceu em cada partida.') }}</p>
        <NuxtLink to="/logs" class="botao-2 auto">{{ t('Logs do jogo') }}</NuxtLink>
      </section>
      <section v-if="secao === 'avancado'" class="cartao secao">
        <h2 class="titulo">{{ t('Avançado') }}</h2>
        <form class="rotulo-campo" @submit.prevent="trocarServidor(urlTeste)">
          <label for="servidor-teste">{{ t('Servidor de teste') }}</label>
          <small id="dica-servidor-teste" class="apagado">{{ t('Endereço da API do PR que você vai testar. O launcher reabre e confirma a sua conta do Minecraft nesse servidor. Amigos, keys e cosméticos de lá são separados dos seus.') }}</small>
          <small v-if="servidorTeste?.emUso" role="status">{{ t('Em uso agora: {url}', { url: servidorTeste.emUso }) }}</small>
          <input id="servidor-teste" v-model="urlTeste" type="url" required class="texto" spellcheck="false" aria-describedby="dica-servidor-teste" placeholder="https://ligeirinho-api-teste-pr-12.onrender.com">
          <div class="acoes-teste">
            <button type="submit" class="botao" :disabled="trocando">{{ t('Usar e reabrir') }}</button>
            <button v-if="servidorTeste?.emUso" type="button" class="botao-2" :disabled="trocando" @click="trocarServidor('')">{{ t('Voltar ao servidor normal') }}</button>
          </div>
        </form>
        <p v-if="erroTeste" class="erro" role="alert">{{ erroTeste }}</p>
      </section>
      <section v-if="secao === 'sobre'" class="cartao secao">
        <h2 class="titulo">{{ t('Sobre') }}</h2>
        <dl v-if="info">
          <dt>{{ t('Versão') }}</dt><dd>{{ info.versao }} ({{ estagio(info.versao) }})</dd>
          <dt>{{ t('Sistema') }}</dt><dd>{{ info.sistema }}</dd>
          <dt>{{ t('Memória do PC') }}</dt><dd>{{ (info.memoriaTotalMb / 1024).toFixed(1) }} GB</dd>
          <dt>{{ t('Pasta de dados') }}</dt><dd><code>{{ info.pastaDados }}</code></dd>
        </dl>
        <p class="apagado">{{ t('Atualizações automáticas: o launcher procura versão nova ao abrir e a cada 4 horas, baixa do GitHub, confere a assinatura e reabre sozinho. Com o jogo aberto, espera ele fechar.') }}</p>
        <p>{{ t('Software livre sob a licença GPL-3.0') }} · <a href="https://github.com/VitorFerreiraCode/ligeirinho-launcher" target="_blank" rel="noopener">{{ t('código-fonte no GitHub') }}</a></p>
        <p class="apagado aviso">{{ t('NÃO É UM PRODUTO OFICIAL DO MINECRAFT. NÃO É APROVADO PELA MOJANG OU PELA MICROSOFT NEM ASSOCIADO A ELAS.') }}</p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.layout { display: grid; grid-template-columns: 220px minmax(0, 760px); gap: 24px; align-items: start; }
.submenu { position: sticky; top: 16px; display: flex; flex-direction: column; gap: 2px; }
.submenu .item {
  display: flex; align-items: center; gap: 10px; min-height: 42px; padding: 0 12px; text-align: left;
  background: none; border: 0; border-left: 3px solid transparent; color: var(--apagado); font-size: 14px;
}
.submenu .item:hover { color: var(--texto); background: var(--superficie); }
.submenu .item.ativo { color: var(--texto); background: var(--superficie-2); border-left-color: var(--roxo); font-weight: 600; }
.salvo { font-size: 13px; color: #4ade80; padding: 8px 12px; }
.painel-config { min-width: 0; }
.secao { padding: 28px; display: flex; flex-direction: column; gap: 22px; }
h2 { margin: 0; font-size: 20px; font-weight: 800; }
.campo { display: flex; align-items: center; justify-content: space-between; gap: 24px; }
.rotulo-campo { display: flex; flex-direction: column; gap: 2px; }
.rotulo-campo small { font-size: 13px; }
.campo.java .seletor-java { width: min(360px, 55%); }
.procurar-javas { margin: 0; font-size: 13px; }
.procurar-javas .link { background: none; border: 0; padding: 0 0 0 6px; color: var(--lilas-claro); text-decoration: underline; font-size: 13px; }
.marcar { display: flex; align-items: center; gap: 8px; white-space: nowrap; cursor: pointer; }
.marcar input { accent-color: var(--roxo); width: 16px; height: 16px; }
.texto {
  width: 100%; margin-top: 8px; background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte);
  padding: 9px 12px; font-family: ui-monospace, monospace; font-size: 14px;
}
.acoes-teste { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 12px; }
.auto { align-self: flex-start; }
.vinculo { display: flex; align-items: center; gap: 12px; min-width: 0; }
.avatar { border-radius: 50%; object-fit: cover; flex: none; }
.ok { color: #86efac; margin: 0; }
.erro { color: #fca5a5; margin: 0 0 12px; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 8px 24px; margin: 0; }
dt { color: var(--apagado); }
dd { margin: 0; }
code { font-size: 13px; color: var(--lilas-claro); }
p { margin: 0; }
.aviso { font-size: 12px; letter-spacing: 0.5px; }
.gpu { white-space: nowrap; }
@media (max-width: 900px) {
  .layout { grid-template-columns: 1fr; }
  .submenu { position: static; flex-direction: row; flex-wrap: wrap; }
}
</style>
