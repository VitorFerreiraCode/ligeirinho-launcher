<script setup lang="ts">
import {
  ABAS, MODS_BOOST, QUANTIDADES, type Quantidade, abrirPasta, adicionar, alternar, boost, buscar, categoria, categoriaPrincipal, downloads, estadoBoost, instalar, listar, remover,
  type EstadoBoost, type Instalado, type Ordem, type ResultadoBusca, type TipoConteudo,
  atualizacoes, atualizarTodos, verificarMods, type AtualizacaoMod, type Verificacao,
  abrirLink, projetoCompleto, type ProjetoCompleto,
} from '~/composables/useConteudo'
import { markdownSeguro } from '~/composables/useMarkdown'
import { useJogo } from '~/composables/useJogo'
import { buscarModpacks, carregarInstancias, instalarModpack, loadersDeMod, nomeInstancia, rotuloInstancia, rotuloLoader, useInstancias, type Instancia } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'

const jogo = useJogo()
const noApp = ref(false)

const rota = useRoute()
const lista = useInstancias()
const aba = ref<TipoConteudo | 'modpack'>(ABAS.some((a) => a.tipo === rota.query.aba) ? (rota.query.aba as TipoConteudo | 'modpack') : 'mod')
// Primeiro passo: escolher a instância (cada uma tem a sua versão e o seu loader). Sem ela, só
// a aba Modpacks funciona, porque modpack cria uma instância nova.
const escolhida = ref<string | null>(typeof rota.query.instancia === 'string' ? rota.query.instancia : null)
const instancia = computed(() => escolhida.value ?? '')
const escolhendo = computed(() => !escolhida.value && aba.value !== 'modpack')
const modo = ref<'explorar' | 'instalados'>('explorar')
// A paleta (Ctrl+K) chega aqui com ?busca=<termo>.
const termo = ref(typeof rota.query.busca === 'string' ? rota.query.busca : '')
watch(() => rota.query.busca, (b) => { if (typeof b === 'string') termo.value = b })
const ordem = ref<Ordem>('relevance')
/** Quantos mods por página: 25, 50, 100 ou 200 (lembrado entre as visitas). */
const quantidade = ref<string>((() => {
  const q = Number(globalThis.localStorage?.getItem('ligeirinho.quantidade'))
  return String((QUANTIDADES as readonly number[]).includes(q) ? q : 25)
})())

const atual = computed(() => {
  const i = lista.value.find((x) => x.id === instancia.value) ?? lista.value[0]!
  return { ...i, loaderRotulo: rotuloLoader(i.loader) }
})

function escolher(i: Instancia) {
  escolhida.value = i.id
  if (aba.value === 'modpack') aba.value = 'mod'
  aviso.value = ''
  erroAcao.value = ''
}
function trocarInstancia() {
  escolhida.value = null
  if (aba.value === 'modpack') aba.value = 'mod'
}
const criando = ref(false)
function criada(i: Instancia) {
  criando.value = false
  escolher(i)
  avisar(t('{nome} criada ({versao} {loader}). Agora escolha os mods.', { nome: i.nome, versao: i.versao, loader: rotuloLoader(i.loader) }))
}
const tipo = computed<TipoConteudo | null>(() => (aba.value === 'modpack' ? null : aba.value))
/** Combinações que não dão: vanilla com mods/shaders e shaders na Forge antiga. */
const bloqueio = computed(() => {
  if (atual.value.loader === 'vanilla' && (aba.value === 'mod' || aba.value === 'shader'))
    return { titulo: t('Instâncias vanilla não aceitam mods'), texto: t('O jogo puro não carrega mods nem shaders. Resource packs funcionam. Para mods, crie uma instância com Fabric em Instâncias.') }
  if (aba.value === 'shader' && atual.value.loader === 'forge')
    return { titulo: t('Shaders no Forge precisam do OptiFine ou do Oculus'), texto: t('O Ligeirinho não instala o OptiFine nem o Oculus. Em instâncias Fabric, Quilt ou NeoForge os shaders funcionam com o Iris, que entra sozinho.') }
  return null
})
const semShaders = computed(() => !!bloqueio.value)
const jogoAberto = computed(() => jogo.value.fase === 'rodando' && jogo.value.instancia === instancia.value)

// --- Instalados -----------------------------------------------------------
const instalados = ref<Instalado[]>([])
const erroLista = ref('')

async function carregarInstalados() {
  if (!noApp.value || !escolhida.value) return
  void carregarBoost()
  if (!tipo.value) return
  erroLista.value = ''
  try {
    instalados.value = await listar(instancia.value, tipo.value)
  } catch (e) {
    erroLista.value = String(e)
  }
  void procurarAtualizacoes()
}

// --- Atualizações em lote e checagem de malware -----------------------------
const novas = ref<AtualizacaoMod[]>([])
const novaDe = computed(() => new Map(novas.value.map((a) => [a.arquivo, a])))
const atualizando = ref(false)
const verificacao = ref<Verificacao | null>(null)
const verificando = ref(false)
const checagemDe = computed(() => new Map((verificacao.value?.mods ?? []).map((c) => [c.arquivo, c])))
const perigosos = computed(() => (verificacao.value?.mods ?? []).filter((c) => c.estado === 'perigoso'))
const naoConferidos = computed(() => (verificacao.value?.mods ?? []).filter((c) => c.estado === 'naoConferido').length)

/** Sem internet só não mostra nada: a lista continua funcionando. */
async function procurarAtualizacoes() {
  const [i, tp] = [instancia.value, tipo.value]
  if (!tp) return
  try {
    const r = await atualizacoes(i, tp)
    if (i === instancia.value && tp === tipo.value) novas.value = r
  } catch {
    novas.value = []
  }
}

async function atualizarTudo() {
  if (!tipo.value) return
  atualizando.value = true
  erroAcao.value = ''
  try {
    const r = await atualizarTodos(instancia.value, tipo.value)
    avisar(r.feitos.length === 1 ? t('1 item atualizado.') : t('{n} itens atualizados.', { n: r.feitos.length }))
    if (r.falhas.length) erroAcao.value = r.falhas.map((f) => t('{titulo}: {erro}', f)).join(' · ')
    await carregarInstalados()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    atualizando.value = false
  }
}

async function verificar() {
  verificando.value = true
  erroAcao.value = ''
  try {
    verificacao.value = await verificarMods(instancia.value)
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    verificando.value = false
  }
}

const projetosInstalados = computed(() => new Set(instalados.value.map((i) => i.origem?.projeto).filter(Boolean)))
const estado = ref<EstadoBoost | null>(null)
const boostLigado = computed(() => !!estado.value?.ativo)
async function carregarBoost() {
  const id = instancia.value
  try {
    const e = await estadoBoost(id)
    if (id === instancia.value) estado.value = e
  } catch {
    estado.value = null
  }
}

// --- Explorar (Modrinth) -----------------------------------------------------
const resultados = ref<ResultadoBusca[]>([])
const total = ref(0)
const buscando = ref(false)
const erroBusca = ref('')
let pedido = 0

async function pesquisar(mais = false) {
  if (!noApp.value || semShaders.value || (tipo.value && !escolhida.value)) return
  const meu = ++pedido
  buscando.value = true
  erroBusca.value = ''
  try {
    // Sem termo, mostra os mais baixados.
    const o: Ordem = termo.value.trim() || ordem.value !== 'relevance' ? ordem.value : 'downloads'
    const offset = mais ? resultados.value.length : 0
    const q = Number(quantidade.value) as Quantidade
    const p = tipo.value ? await buscar(instancia.value, tipo.value, termo.value, o, offset, q) : await buscarModpacks(termo.value, o, offset, q)
    if (meu !== pedido) return
    resultados.value = mais ? [...resultados.value, ...p.itens] : p.itens
    total.value = p.total
  } catch (e) {
    if (meu === pedido) erroBusca.value = String(e)
  } finally {
    if (meu === pedido) buscando.value = false
  }
}

let espera: ReturnType<typeof setTimeout> | undefined
watch(termo, () => {
  clearTimeout(espera)
  espera = setTimeout(() => {
    if (modo.value !== 'explorar') modo.value = 'explorar'
    void pesquisar()
  }, 350)
})
watch([aba, instancia], () => {
  novas.value = []
  verificacao.value = null
  resultados.value = []
  instalados.value = []
  estado.value = null
  total.value = 0
  void carregarInstalados()
  void pesquisar()
})
watch(ordem, () => void pesquisar())
watch(quantidade, (q) => {
  globalThis.localStorage?.setItem('ligeirinho.quantidade', q)
  void pesquisar()
})

onMounted(async () => {
  noApp.value = noTauri()
  await carregarInstancias().catch(() => {})
  if (escolhida.value && !lista.value.some((i) => i.id === escolhida.value)) escolhida.value = null
  await carregarInstalados()
  await pesquisar()
  await ouvirArrastar()
})

// --- Ações --------------------------------------------------------------
const instalando = ref(new Set<string>())
const aviso = ref('')
const erroAcao = ref('')

function avisar(texto: string) {
  aviso.value = texto
  erroAcao.value = ''
}

async function instalarItem(r: ResultadoBusca) {
  instalando.value = new Set([...instalando.value, r.projeto])
  erroAcao.value = ''
  try {
    if (!tipo.value) {
      progressoPack.value = null
      const nova = await instalarModpack(r.projeto)
      avisar(t('{nome} instalado como instância nova ({versao} {loader}). Jogue pela tela Instâncias.', { nome: nova.nome, versao: nova.versao, loader: rotuloLoader(nova.loader) }))
      return
    }
    const feitos = await instalar(instancia.value, tipo.value, r.projeto)
    const extras = feitos.filter((x) => x !== r.titulo)
    avisar(extras.length
      ? t('{titulo} instalado, com {extras}.', { titulo: r.titulo, extras: extras.join(', ') })
      : t('{titulo} instalado.', { titulo: r.titulo }))
    await carregarInstalados()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    const s = new Set(instalando.value)
    s.delete(r.projeto)
    instalando.value = s
    progressoPack.value = null
  }
}
const progressoPack = ref<{ feitos: number; total: number } | null>(null)

async function alternarItem(i: Instalado) {
  if (!tipo.value) return
  erroAcao.value = ''
  try {
    await alternar(instancia.value, tipo.value, i.arquivo, !i.ativo)
    await carregarInstalados()
  } catch (e) {
    erroAcao.value = String(e)
  }
}

const boostOcupado = ref(false)
const detalhesBoost = ref(false)
async function alternarBoost() {
  boostOcupado.value = true
  erroAcao.value = ''
  const ligar = !boostLigado.value
  try {
    const faltaram = await boost(instancia.value, ligar)
    const nomes = faltaram.map((s) => MODS_BOOST[s]?.nome ?? s)
    avisar(
      !ligar ? t('Boost desligado. Os mods ficam guardados para religar sem baixar de novo.')
        : nomes.length > 1 ? t('Boost ligado. {nomes} ainda não têm versão para a {versao}; o resto já vale na próxima vez que o jogo abrir.', { nomes: nomes.join(', '), versao: atual.value.versao })
          : nomes.length ? t('Boost ligado. {nome} ainda não tem versão para a {versao}; o resto já vale na próxima vez que o jogo abrir.', { nome: nomes[0]!, versao: atual.value.versao })
            : t('Boost ligado. Vale a partir da próxima vez que o jogo abrir.'),
    )
    await carregarInstalados()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    boostOcupado.value = false
  }
}

// Remover pede confirmação num modal próprio (nunca o confirm do navegador).
const confirmar = ref<Instalado | null>(null)
const modal = ref<HTMLDialogElement | null>(null)
watch(confirmar, async (c) => {
  await nextTick()
  if (c) modal.value?.showModal()
  else modal.value?.close()
})

async function removerConfirmado() {
  const i = confirmar.value
  confirmar.value = null
  if (!i || !tipo.value) return
  try {
    await remover(instancia.value, tipo.value, i.arquivo)
    avisar(t('{nome} removido.', { nome: i.nome }))
    await carregarInstalados()
  } catch (e) {
    erroAcao.value = String(e)
  }
}

// --- Arrastar arquivos do PC --------------------------------------------------
const arrastando = ref(false)
let pararDeOuvir: (() => void) | undefined

let pararProgresso: (() => void) | undefined
async function ouvirArrastar() {
  if (!noApp.value) return
  const { getCurrentWebview } = await import('@tauri-apps/api/webview')
  const { listen } = await import('@tauri-apps/api/event')
  pararProgresso = await listen<{ feitos: number; total: number }>('modpack-progresso', ({ payload }) => (progressoPack.value = payload))
  pararDeOuvir = await getCurrentWebview().onDragDropEvent(async (ev) => {
    const p = ev.payload
    if (p.type === 'enter' || p.type === 'over') arrastando.value = !!tipo.value && !semShaders.value
    else if (p.type === 'leave') arrastando.value = false
    else if (p.type === 'drop') {
      arrastando.value = false
      if (!tipo.value || semShaders.value) return
      try {
        const copiados = await adicionar(instancia.value, tipo.value, p.paths)
        avisar(copiados.length === 1 ? t('{nome} adicionado.', { nome: copiados[0]! }) : t('{n} arquivos adicionados.', { n: copiados.length }))
        modo.value = 'instalados'
        await carregarInstalados()
      } catch (e) {
        erroAcao.value = String(e)
      }
    }
  })
}
onBeforeUnmount(() => {
  pararDeOuvir?.()
  pararProgresso?.()
})

const extensao = computed(() => (aba.value === 'mod' ? '.jar' : '.zip'))
const inicial = (t: string) => t.trim().charAt(0).toUpperCase() || '?'

// --- Detalhes do item (duplo clique) -------------------------------------------
// A lista fica montada (v-show), então busca, filtros, páginas carregadas e o que estava na tela
// voltam como estavam; só o scrollTop do <main> precisa ser salvo e restaurado.
interface Detalhe {
  titulo: string
  icone: string | null
  descricao: string
  autor: string | null
  downloads: number | null
  categorias: string[]
  versao: string | null
  arquivo: string | null
  tamanho: number | null
  ativo: boolean | null
  slug: string | null
  resultado: ResultadoBusca | null
  instalado: Instalado | null
}
const detalhe = ref<Detalhe | null>(null)
const voltarRef = ref<HTMLButtonElement | null>(null)
let rolagem = 0
let origemFoco: HTMLElement | null = null
const painelRolavel = () => document.querySelector<HTMLElement>('main.conteudo')

function abrirDetalhe(d: Detalhe, ev?: Event) {
  const alvo = ev?.target as HTMLElement | undefined
  if (alvo?.closest('button, a, input, label, select')) return
  rolagem = painelRolavel()?.scrollTop ?? 0
  origemFoco = (ev?.currentTarget as HTMLElement | null) ?? null
  detalhe.value = d
  void carregarCompleto(d)
  void nextTick(() => {
    const p = painelRolavel()
    if (p) p.scrollTop = 0
    voltarRef.value?.focus()
  })
}

// Dados completos do Modrinth: descrição longa, galeria, versões e links.
const completo = ref<ProjetoCompleto | null>(null)
const carregandoCompleto = ref(false)
const erroCompleto = ref('')
const imagemAberta = ref<{ url: string; titulo: string | null } | null>(null)
let pedidoCompleto = 0
async function carregarCompleto(d: Detalhe) {
  const meu = ++pedidoCompleto
  completo.value = null
  erroCompleto.value = ''
  const id = d.resultado?.projeto ?? d.slug
  if (!id || !noApp.value) return
  carregandoCompleto.value = true
  try {
    const p = await projetoCompleto(id)
    if (meu === pedidoCompleto) completo.value = p
  } catch (e) {
    if (meu === pedidoCompleto) erroCompleto.value = String(e)
  } finally {
    if (meu === pedidoCompleto) carregandoCompleto.value = false
  }
}
const corpoHtml = computed(() => (completo.value ? markdownSeguro(completo.value.corpo) : ''))
const compativel = (v: ProjetoCompleto['versoes'][number]) => {
  if (aba.value === 'modpack' || !escolhida.value) return false
  const loader = atual.value.loader
  const loaderOk = aba.value === 'mod' ? loadersDeMod(loader, atual.value.versao).some((l) => v.loaders.includes(l)) : true
  return v.jogo.includes(atual.value.versao) && loaderOk
}
const versoesOrdenadas = computed(() => {
  const vs = completo.value?.versoes ?? []
  return [...vs.filter(compativel), ...vs.filter((v) => !compativel(v))]
})
const versoesVisiveis = ref(20)
watch(detalhe, () => { versoesVisiveis.value = 20; imagemAberta.value = null })
const dataCurta = (iso: string) => {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString(localidade())
}
const tipoVersao = (t0: string) => (t0 === 'release' ? t('Estável') : t0 === 'beta' ? 'Beta' : 'Alpha')
const linksProjeto = computed(() => {
  const l = completo.value?.links
  if (!l) return []
  return [
    { rotulo: t('Página no Modrinth'), url: l.site },
    { rotulo: t('Código-fonte'), url: l.codigo },
    { rotulo: t('Problemas (issues)'), url: l.issues },
    { rotulo: t('Wiki'), url: l.wiki },
    { rotulo: 'Discord', url: l.discord },
  ].filter((x): x is { rotulo: string; url: string } => !!x.url)
})
async function abrirExterno(url: string) {
  try {
    await abrirLink(url)
  } catch (e) {
    erroAcao.value = String(e)
  }
}
/** Links do markdown (data-externo) abrem no navegador do sistema, nunca dentro do app. */
function cliqueNoCorpo(ev: MouseEvent) {
  const a = (ev.target as HTMLElement).closest<HTMLAnchorElement>('a')
  if (!a) return
  ev.preventDefault()
  const href = a.getAttribute('href')
  if (href && a.dataset.externo) void abrirExterno(href)
}
function detalheDeResultado(r: ResultadoBusca): Detalhe {
  const inst = instalados.value.find((i) => i.origem?.projeto === r.projeto) ?? null
  return {
    titulo: r.titulo, icone: r.icone, descricao: r.descricao, autor: r.autor, downloads: r.downloads, categorias: r.categorias,
    versao: inst?.versao ?? null, arquivo: inst?.arquivo ?? null, tamanho: inst?.tamanho ?? null, ativo: inst?.ativo ?? null, slug: r.slug, resultado: r, instalado: inst,
  }
}
function detalheDeInstalado(i: Instalado): Detalhe {
  const r = resultados.value.find((x) => x.projeto === i.origem?.projeto) ?? null
  return {
    titulo: i.origem?.titulo ?? i.nome, icone: i.origem?.icone ?? null, descricao: r?.descricao ?? '', autor: r?.autor ?? null, downloads: r?.downloads ?? null,
    categorias: r?.categorias ?? [], versao: i.versao ?? i.origem?.versao ?? null, arquivo: i.arquivo, tamanho: i.tamanho, ativo: i.ativo, slug: i.origem?.slug ?? null, resultado: r, instalado: i,
  }
}
function fecharDetalhe() {
  if (!detalhe.value) return
  detalhe.value = null
  void nextTick(() => {
    const p = painelRolavel()
    if (p) p.scrollTop = rolagem
    origemFoco?.focus({ preventScroll: true })
    origemFoco = null
  })
}
function teclaDetalhe(e: KeyboardEvent) {
  if (e.key === 'Escape' && detalhe.value && !confirmar.value) {
    e.preventDefault()
    if (imagemAberta.value) imagemAberta.value = null
    else fecharDetalhe()
  }
}
onMounted(() => window.addEventListener('keydown', teclaDetalhe))
onBeforeUnmount(() => window.removeEventListener('keydown', teclaDetalhe))
const tamanhoLegivel = (b: number) => (b >= 1048576 ? `${(b / 1048576).toLocaleString(localidade(), { maximumFractionDigits: 1 })} MB` : `${Math.max(1, Math.round(b / 1024)).toLocaleString(localidade())} KB`)
</script>

<template>
  <section v-if="detalhe" class="detalhe" aria-labelledby="titulo-detalhe">
    <button ref="voltarRef" type="button" class="botao-2 voltar" @click="fecharDetalhe()">
      <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 12H5m0 0l6-6m-6 6l6 6" /></svg>
      {{ t('Voltar') }} <span class="apagado">Esc</span>
    </button>
    <div class="cartao det-topo">
      <img v-if="detalhe.icone" class="det-icone" :src="detalhe.icone" alt="" width="96" height="96">
      <div v-else class="det-icone letra" aria-hidden="true">{{ inicial(detalhe.titulo) }}</div>
      <div class="info">
        <h2 id="titulo-detalhe" class="titulo det-titulo">{{ detalhe.titulo }}</h2>
        <span v-if="detalhe.autor" class="apagado">{{ t('por {autor}', { autor: detalhe.autor }) }}</span>
        <div class="nome-linha">
          <span v-for="c in detalhe.categorias.filter((x) => categoriaPrincipal([x]))" :key="c" class="chip">{{ categoria(c) }}</span>
          <span v-if="detalhe.versao" class="chip">{{ detalhe.versao }}</span>
        </div>
      </div>
      <span v-if="detalhe.instalado || (tipo && detalhe.resultado && projetosInstalados.has(detalhe.resultado.projeto))" class="instalado">
        <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10" /></svg>{{ t('Instalado') }}
      </span>
      <button v-else-if="detalhe.resultado" type="button" class="instalar" :disabled="instalando.has(detalhe.resultado.projeto)" @click="instalarItem(detalhe.resultado)">
        <svg v-if="!instalando.has(detalhe.resultado.projeto)" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11m0 0l-4-4m4 4l4-4M5 20h14" /></svg>
        <span v-else class="girando" aria-hidden="true" />
        {{ instalando.has(detalhe.resultado.projeto) ? t('Instalando') : aba === 'modpack' ? t('Criar instância') : t('Instalar') }}
      </button>
    </div>
    <p v-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
    <p v-if="erroAcao" class="nota erro" role="alert">{{ erroAcao }}</p>
    <div class="cartao det-corpo">
      <h3 class="det-sub">{{ t('Sobre') }}</h3>
      <p class="det-texto">{{ detalhe.descricao || t('Este item não tem descrição disponível.') }}</p>
      <dl class="det-dados">
        <div v-if="detalhe.downloads !== null"><dt>{{ t('Downloads') }}</dt><dd>{{ detalhe.downloads.toLocaleString(localidade()) }}</dd></div>
        <div v-if="detalhe.autor"><dt>{{ t('Autor') }}</dt><dd>{{ detalhe.autor }}</dd></div>
        <div v-if="detalhe.versao"><dt>{{ t('Versão instalada') }}</dt><dd>{{ detalhe.versao }}</dd></div>
        <div v-if="detalhe.arquivo"><dt>{{ t('Arquivo') }}</dt><dd>{{ detalhe.arquivo }}</dd></div>
        <div v-if="detalhe.tamanho !== null"><dt>{{ t('Tamanho') }}</dt><dd>{{ tamanhoLegivel(detalhe.tamanho) }}</dd></div>
        <div v-if="detalhe.ativo !== null"><dt>{{ t('Estado') }}</dt><dd>{{ detalhe.ativo ? t('Ligado') : t('Desligado') }}</dd></div>
        <div v-if="detalhe.slug"><dt>Modrinth</dt><dd>modrinth.com/{{ aba === 'modpack' ? 'modpack' : aba === 'resourcepack' ? 'resourcepack' : aba === 'shader' ? 'shader' : 'mod' }}/{{ detalhe.slug }}</dd></div>
      </dl>
    </div>

    <p v-if="carregandoCompleto" class="cartao det-corpo apagado" role="status" aria-busy="true"><span class="girando" aria-hidden="true" /> {{ t('Carregando os detalhes do Modrinth…') }}</p>
    <div v-else-if="erroCompleto" class="cartao det-corpo" role="alert">
      <p class="erro det-texto">{{ t('Não deu para carregar os detalhes completos: {erro}', { erro: erroCompleto }) }}</p>
      <button type="button" class="botao-2 det-tentar" @click="carregarCompleto(detalhe)">{{ t('Tentar de novo') }}</button>
    </div>
    <template v-else-if="completo">
      <div v-if="linksProjeto.length || completo.licenca" class="cartao det-corpo">
        <h3 class="det-sub">{{ t('Links') }}</h3>
        <div class="det-links">
          <button v-for="l in linksProjeto" :key="l.url" type="button" class="botao-2" @click="abrirExterno(l.url)">{{ l.rotulo }}</button>
        </div>
        <dl class="det-dados">
          <div v-if="completo.licenca"><dt>{{ t('Licença') }}</dt><dd>{{ completo.licenca }}</dd></div>
          <div><dt>{{ t('Seguidores') }}</dt><dd>{{ completo.seguidores.toLocaleString(localidade()) }}</dd></div>
          <div v-if="dataCurta(completo.publicado)"><dt>{{ t('Publicado em') }}</dt><dd>{{ dataCurta(completo.publicado) }}</dd></div>
          <div v-if="dataCurta(completo.atualizado)"><dt>{{ t('Atualizado em') }}</dt><dd>{{ dataCurta(completo.atualizado) }}</dd></div>
        </dl>
      </div>

      <div v-if="completo.galeria.length" class="cartao det-corpo">
        <h3 class="det-sub">{{ t('Galeria') }}</h3>
        <div class="det-galeria">
          <button v-for="g in completo.galeria" :key="g.url" type="button" class="det-miniatura" :aria-label="g.titulo ?? t('Ampliar imagem')" @click="imagemAberta = g">
            <img :src="g.url" :alt="g.titulo ?? ''" loading="lazy">
          </button>
        </div>
      </div>

      <div v-if="corpoHtml" class="cartao det-corpo">
        <h3 class="det-sub">{{ t('Descrição completa') }}</h3>
        <!-- eslint-disable-next-line vue/no-v-html -->
        <div class="markdown" @click="cliqueNoCorpo" v-html="corpoHtml" />
      </div>

      <div v-if="completo.versoes.length" class="cartao det-corpo">
        <h3 class="det-sub">{{ t('Versões') }}</h3>
        <p v-if="aba !== 'modpack' && escolhida" class="apagado det-nota">{{ t('As compatíveis com {versao} {loader} vêm primeiro.', { versao: atual.versao, loader: atual.loaderRotulo }) }}</p>
        <ul class="det-versoes">
          <li v-for="v in versoesOrdenadas.slice(0, versoesVisiveis)" :key="v.id" :class="{ destaque: compativel(v) }">
            <div class="nome-linha">
              <strong>{{ v.nome }}</strong>
              <span v-if="compativel(v)" class="chip chip-ok">{{ t('Compatível com a instância') }}</span>
              <span class="chip">{{ tipoVersao(v.tipo) }}</span>
            </div>
            <span class="apagado det-meta">{{ v.numero }} · {{ v.loaders.map((l) => l.charAt(0).toUpperCase() + l.slice(1)).join(', ') }} · {{ v.jogo.slice(0, 6).join(', ') }}<template v-if="v.jogo.length > 6"> +{{ v.jogo.length - 6 }}</template></span>
            <span class="apagado det-meta">{{ dataCurta(v.data) }} · {{ t('{n} downloads', { n: downloads(v.downloads) }) }}</span>
          </li>
        </ul>
        <button v-if="versoesOrdenadas.length > versoesVisiveis" type="button" class="botao-2 det-tentar" @click="versoesVisiveis += 20">{{ t('Mostrar mais versões') }}</button>
      </div>
    </template>
  </section>

  <dialog v-if="imagemAberta" class="modal imagem-modal" open :aria-label="t('Imagem')" @keydown.esc.stop.prevent="imagemAberta = null" @click.self="imagemAberta = null">
    <img :src="imagemAberta.url" :alt="imagemAberta.titulo ?? ''">
    <p v-if="imagemAberta.titulo" class="apagado">{{ imagemAberta.titulo }}</p>
    <button type="button" class="botao-2" autofocus @click="imagemAberta = null">{{ t('Fechar') }}</button>
  </dialog>

  <div v-show="!detalhe" class="vista">
  <Cabecalho :titulo="t('Mods e conteúdo')" :sub="t('Mods, resource packs, shaders e modpacks do Modrinth, com as dependências.')" />

  <section v-if="escolhendo" class="escolher" aria-labelledby="titulo-escolher">
    <div class="passo">
      <span class="numero-passo">1</span>
      <div>
        <h2 id="titulo-escolher" class="titulo">{{ t('Onde instalar?') }}</h2>
        <p class="apagado">{{ t('Escolha a instância. A versão do jogo e o loader dela (Fabric, Forge, NeoForge, Quilt ou Vanilla) decidem quais mods aparecem.') }}</p>
      </div>
    </div>
    <p v-if="!noApp" class="cartao aviso apagado">{{ t('Abra pelo app (pnpm app:dev) para buscar e instalar conteúdo.') }}</p>
    <div class="grade-inst">
      <button v-for="i in lista" :key="i.id" type="button" class="inst" @click="escolher(i)">
        <IconeInstancia :icone="i.icone" :dados="i.iconeDados" :tamanho="48" />
        <span class="inst-textos">
          <span class="inst-nome">{{ nomeInstancia(i) }}</span>
          <span class="apagado inst-meta">{{ i.versao }} · {{ rotuloLoader(i.loader) }}</span>
        </span>
      </button>
      <button type="button" class="inst nova" :disabled="!noApp" @click="criando = true">
        <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
        <span class="inst-textos">
          <span class="inst-nome">{{ t('Criar instância nova') }}</span>
          <span class="apagado inst-meta">{{ t('Escolha a versão e o loader') }}</span>
        </span>
      </button>
    </div>
    <p class="apagado ou">{{ t('Prefere um pacote pronto?') }} <button type="button" class="link" @click="aba = 'modpack'">{{ t('Buscar modpacks') }}</button>: {{ t('cada um vira uma instância nova.') }}</p>
  </section>

  <template v-else>
  <div v-if="aba !== 'modpack'" class="instalando">
    <IconeInstancia :icone="atual.icone" :dados="atual.iconeDados" :tamanho="44" />
    <div class="inst-textos">
      <span class="apagado rotulo">{{ t('Instalando em') }}</span>
      <span class="inst-nome">{{ nomeInstancia(atual) }} <span class="selo-v">{{ atual.versao }}</span> <span class="selo-l">{{ atual.loaderRotulo }}</span></span>
    </div>
    <button type="button" class="botao-2" @click="trocarInstancia()">{{ t('Trocar instância') }}</button>
  </div>
  <div v-else-if="escolhida" class="instalando">
    <p class="apagado">{{ t('Modpacks criam uma instância nova; não entram em {nome}.', { nome: atual.nome }) }}</p>
    <button type="button" class="botao-2" @click="aba = 'mod'">{{ t('Voltar para {nome}', { nome: atual.nome }) }}</button>
  </div>

  <div class="abas" role="tablist" :aria-label="t('Tipo de conteúdo')">
    <button
      v-for="a in ABAS" :id="`aba-${a.tipo}`" :key="a.tipo" type="button" role="tab" class="aba"
      :aria-selected="aba === a.tipo" aria-controls="painel-conteudo" @click="aba = a.tipo"
    >
      {{ t(a.rotulo) }}
    </button>
  </div>

  <div id="painel-conteudo" role="tabpanel" :aria-labelledby="`aba-${aba}`" class="painel">
    <div class="barra">
      <label class="busca">
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5" /></svg>
        <span class="so-leitor">{{ t('Buscar no Modrinth') }}</span>
        <input v-model="termo" type="search" :placeholder="aba === 'modpack' ? t('Buscar modpacks no Modrinth') : t('Buscar no Modrinth')" :disabled="semShaders">
      </label>
    </div>

    <p v-if="!noApp" class="cartao aviso apagado">{{ t('Abra pelo app (pnpm app:dev) para buscar e instalar conteúdo.') }}</p>

    <section v-else-if="bloqueio" class="cartao aviso">
      <img src="/mascote-cabeca.svg" alt="" width="56" height="64">
      <div>
        <p class="forte">{{ bloqueio.titulo }}</p>
        <p class="apagado">{{ bloqueio.texto }}</p>
      </div>
      <NuxtLink to="/instancias" class="botao-2">{{ t('Ir para Instâncias') }}</NuxtLink>
    </section>

    <template v-else>
      <section v-if="aba === 'mod' && estado?.disponivel" class="boost" :class="{ ligado: boostLigado }">
        <div class="boost-linha">
          <div class="texto">
            <span class="titulo-boost">{{ boostLigado ? t('Boost de desempenho ligado') : t('Boost de desempenho') }}</span>
            <span class="apagado">
              {{ atual.loader === 'fabric'
                ? t('Deixa o jogo bem mais leve sem mexer no visual: mods de otimização, Java ajustado e duas opções quase invisíveis.')
                : t('Na 1.8.9: EntityCulling, geometria dos chunks na placa de vídeo e Java ajustado. O resto do desempenho vem do Ligeirinho Client.') }}
            </span>
          </div>
          <label class="interruptor">
            <input type="checkbox" :checked="boostLigado" :disabled="boostOcupado" @change="alternarBoost()">
            {{ boostOcupado ? (boostLigado ? t('Desligando…') : t('Instalando…')) : 'Boost' }}
          </label>
        </div>
        <button type="button" class="link" :aria-expanded="detalhesBoost" @click="detalhesBoost = !detalhesBoost">
          {{ detalhesBoost ? t('Esconder o que ele faz') : t('Ver o que ele faz') }}
        </button>
        <div v-if="detalhesBoost" class="detalhes">
          <p v-if="estado.aviso">{{ estado.aviso }}</p>
          <h3 v-if="estado.mods.length">{{ t('Mods') }}</h3>
          <ul v-if="estado.mods.length">
            <li v-for="m in estado.mods" :key="m"><strong>{{ MODS_BOOST[m]?.nome ?? m }}</strong>: {{ MODS_BOOST[m] ? t(MODS_BOOST[m].faz) : '' }}</li>
          </ul>
          <h3>{{ t('Opções do jogo') }}</h3>
          <ul v-if="atual.loader === 'fabric'">
            <li><strong>{{ t('Distância de simulação 8') }}</strong>: {{ t('o que está longe continua aparecendo (a distância de renderização não muda); só para de ser simulado.') }}</li>
            <li><strong>{{ t('Mistura de biomas 1') }}</strong>: {{ t('a transição de cor da grama e da água fica um pouco mais curta; os chunks carregam bem mais rápido.') }}</li>
          </ul>
          <ul v-else>
            <li><strong>{{ t('VBOs ligados') }}</strong>: {{ t('a placa de vídeo guarda a geometria dos chunks. Imagem igual, mais FPS.') }}</li>
          </ul>
          <h3>Java</h3>
          <ul>
            <li><strong>{{ t('Memória fixa') }}</strong>: {{ t('em PCs com 8 GB ou mais, o jogo já começa com toda a memória dele, sem perder tempo crescendo durante a partida.') }}</li>
            <li><strong>{{ t('Mods repetidos e incompatíveis') }}</strong>: {{ t('o que o modpack já trouxe não é instalado de novo, e o Boost avisa se houver um mod que não funciona com ele (como o OptiFabric).') }}</li>
            <li><strong>{{ t('Coletor G1 para jogo') }}</strong>: {{ t('pausas de no máximo 50 ms, mais espaço para objetos novos e reserva contra picos. Menos travadinhas.') }}</li>
            <li><strong>{{ t('Sem coletas forçadas') }}</strong>: {{ t('mods que pedem limpeza de memória no meio da partida são ignorados.') }}</li>
          </ul>
          <p class="apagado">{{ t('Desligar devolve tudo como estava: os mods ficam guardados desligados. Detalhes técnicos em docs/boost.md.') }}</p>
        </div>
      </section>

      <p v-if="aba === 'modpack'" class="nota apagado">{{ t('Instalar um modpack cria uma instância nova, só dele, com o loader e a versão que ele pede.') }}</p>
      <div v-if="aba !== 'modpack'" class="modos">
        <div class="segmento" role="group" :aria-label="t('Mostrar')">
          <button type="button" :aria-pressed="modo === 'explorar'" @click="modo = 'explorar'">{{ t('Explorar') }}</button>
          <button type="button" :aria-pressed="modo === 'instalados'" @click="modo = 'instalados'">{{ t('Instalados ({n})', { n: instalados.length }) }}</button>
        </div>
        <label v-if="modo === 'explorar'" class="campo linha">{{ t('Ordenar') }}
          <Seletor v-model="ordem" :opcoes="[{ valor: 'relevance', rotulo: t('Relevância') }, { valor: 'downloads', rotulo: t('Mais baixados') }, { valor: 'updated', rotulo: t('Atualizados') }]" />
        </label>
        <label v-if="modo === 'explorar'" class="campo linha">{{ t('Mostrar') }}
          <Seletor v-model="quantidade" :opcoes="QUANTIDADES.map((n) => ({ valor: String(n), rotulo: t('{n} por página', { n }) }))" />
        </label>
        <button v-else type="button" class="botao-2" @click="abrirPasta(instancia, tipo!)">{{ t('Abrir a pasta') }}</button>
      </div>

      <p v-if="jogoAberto" class="nota apagado">{{ t('O jogo está aberto nesta instância: as mudanças valem na próxima vez que ele abrir.') }}</p>
      <p v-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
      <p v-if="erroAcao" class="nota erro" role="alert">{{ erroAcao }}</p>

      <p v-if="progressoPack && progressoPack.total" class="nota apagado" role="status">{{ t('Baixando o modpack: {feitos} de {total} arquivos…', { feitos: progressoPack.feitos, total: progressoPack.total }) }}</p>
      <section v-if="modo === 'explorar' || aba === 'modpack'" class="cartao lista" :aria-busy="buscando">
        <div class="fonte">{{ t('Fonte: Modrinth') }} · {{ aba === 'modpack' ? t('modpacks de Fabric, Quilt, Forge e NeoForge') : t('compatível com {versao} {loader}', { versao: atual.versao, loader: atual.loaderRotulo }) }}<template v-if="total"> · {{ t('{n} resultados', { n: total.toLocaleString(localidade()) }) }}</template></div>
        <p v-if="erroBusca" class="linha-vazia erro" role="alert">{{ t('Não deu para buscar no Modrinth: {erro}', { erro: erroBusca }) }}</p>
        <p v-else-if="!buscando && !resultados.length" class="linha-vazia apagado">{{ termo ? t('Nada encontrado para "{termo}".', { termo }) : t('Nada encontrado.') }}</p>
        <div v-for="r in resultados" :key="r.projeto" class="item clicavel" tabindex="0" :title="t('Duplo clique para ver os detalhes')" @dblclick="abrirDetalhe(detalheDeResultado(r), $event)" @keydown.enter.self="abrirDetalhe(detalheDeResultado(r), $event)">
          <img v-if="r.icone" class="icone" :src="r.icone" alt="" width="48" height="48" loading="lazy">
          <div v-else class="icone letra" aria-hidden="true">{{ inicial(r.titulo) }}</div>
          <div class="info">
            <div class="nome-linha">
              <span class="nome">{{ r.titulo }}</span>
              <span v-if="categoriaPrincipal(r.categorias)" class="chip">{{ categoria(categoriaPrincipal(r.categorias)!) }}</span>
              <span class="apagado meta">{{ t('por {autor} · {n} downloads', { autor: r.autor, n: downloads(r.downloads) }) }}</span>
            </div>
            <span class="apagado desc">{{ r.descricao }}</span>
          </div>
          <span v-if="tipo && projetosInstalados.has(r.projeto)" class="instalado">
            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10" /></svg>{{ t('Instalado') }}
          </span>
          <button v-else type="button" class="instalar" :disabled="instalando.has(r.projeto)" :aria-label="t('Instalar {titulo}', { titulo: r.titulo })" @click="instalarItem(r)">
            <svg v-if="!instalando.has(r.projeto)" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11m0 0l-4-4m4 4l4-4M5 20h14" /></svg>
            <span v-else class="girando" aria-hidden="true" />
            {{ instalando.has(r.projeto) ? t('Instalando') : aba === 'modpack' ? t('Criar instância') : t('Instalar') }}
          </button>
        </div>
        <div v-if="buscando && !resultados.length" class="item" aria-hidden="true">
          <div class="icone letra" /><div class="info"><span class="esqueleto" /><span class="esqueleto curto" /></div>
        </div>
        <div v-if="resultados.length && resultados.length < total" class="mais">
          <button type="button" class="botao-2" :disabled="buscando" @click="pesquisar(true)">{{ buscando ? t('Carregando…') : t('Carregar mais') }}</button>
        </div>
      </section>

      <section v-else-if="aba !== 'modpack'" class="cartao lista">
        <div class="fonte fonte-acoes">
          <span>{{ t('Arraste arquivos {extensao} para esta janela para adicionar.', { extensao }) }}</span>
          <span class="acoes-lista">
            <button v-if="aba === 'mod'" type="button" class="botao-2" :disabled="verificando || !instalados.length" @click="verificar">
              {{ verificando ? t('Verificando…') : t('Verificar mods') }}
            </button>
            <button v-if="novas.length" type="button" class="botao" :disabled="atualizando" @click="atualizarTudo">
              {{ atualizando ? t('Atualizando…') : t('Atualizar tudo ({n})', { n: novas.length }) }}
            </button>
          </span>
        </div>
        <div v-if="verificacao" class="checagem" :class="{ perigo: perigosos.length || verificacao.rastros.length }" role="status">
          <template v-if="perigosos.length || verificacao.rastros.length">
            <p class="titulo-checagem">{{ t('Achamos malware conhecido. Não jogue esta instância.') }}</p>
            <p v-for="c in perigosos" :key="c.arquivo">{{ t('{arquivo}: {motivo}. Remova o arquivo.', { arquivo: c.arquivo, motivo: c.motivo ?? '' }) }}</p>
            <p v-if="verificacao.rastros.length">{{ t('O computador também tem arquivos deixados pelo malware: {lista}. Apague-os, troque as senhas e passe um antivírus.', { lista: verificacao.rastros.join(', ') }) }}</p>
          </template>
          <template v-else>
            <p class="titulo-checagem">{{ t('Nenhum malware conhecido nos mods.') }}</p>
            <p v-if="naoConferidos" class="apagado">
              {{ naoConferidos === 1 ? t('1 mod não veio do Modrinth: confira se você confia em quem o publicou.') : t('{n} mods não vieram do Modrinth: confira se você confia em quem os publicou.', { n: naoConferidos }) }}
            </p>
          </template>
        </div>
        <p v-if="erroLista" class="linha-vazia erro" role="alert">{{ erroLista }}</p>
        <p v-else-if="!instalados.length" class="linha-vazia apagado">{{ t('Nada instalado aqui ainda. Use Explorar ou arraste um arquivo {extensao}.', { extensao }) }}</p>
        <div v-for="i in instalados" :key="i.arquivo" class="item clicavel" :class="{ desligado: !i.ativo }" tabindex="0" :title="t('Duplo clique para ver os detalhes')" @dblclick="abrirDetalhe(detalheDeInstalado(i), $event)" @keydown.enter.self="abrirDetalhe(detalheDeInstalado(i), $event)">
          <img v-if="i.origem?.icone" class="icone" :src="i.origem.icone" alt="" width="48" height="48" loading="lazy">
          <img v-else-if="i.protegido" class="icone gato" src="/mascote-cabeca.svg" alt="" width="48" height="48">
          <div v-else class="icone letra" aria-hidden="true">{{ inicial(i.nome) }}</div>
          <div class="info">
            <div class="nome-linha">
              <span class="nome">{{ i.nome }}</span>
              <span v-if="i.versao" class="chip">{{ i.versao }}</span>
              <span v-if="i.protegido" class="chip">{{ t('Incluso no launcher') }}</span>
              <span v-if="novaDe.get(i.arquivo)" class="chip chip-nova">{{ t('Nova: {versao}', { versao: novaDe.get(i.arquivo)!.nova }) }}</span>
              <span v-if="checagemDe.get(i.arquivo)?.estado === 'perigoso'" class="chip chip-perigo">{{ t('Malware') }}</span>
              <span v-else-if="checagemDe.get(i.arquivo)?.estado === 'modrinth'" class="chip chip-ok">{{ t('Conferido no Modrinth') }}</span>
              <span v-else-if="checagemDe.get(i.arquivo)?.estado === 'naoConferido'" class="chip">{{ t('Origem desconhecida') }}</span>
            </div>
            <span class="apagado desc">{{ i.protegido ? t('Menus, HUD e cosméticos do Ligeirinho. Fica sempre ligado.') : i.arquivo }}</span>
          </div>
          <template v-if="!i.protegido">
            <label class="interruptor">
              <input type="checkbox" :checked="i.ativo" @change="alternarItem(i)">
              <span>{{ i.ativo ? t('Ligado') : t('Desligado') }}</span>
            </label>
            <button type="button" class="botao-2 remover" :aria-label="t('Remover {nome}', { nome: i.nome })" @click="confirmar = i">{{ t('Remover') }}</button>
          </template>
        </div>
      </section>
    </template>
  </div>

  </template>
  </div>

  <CriarInstancia :aberto="criando" @fechar="criando = false" @criada="criada" />

  <div v-if="arrastando" class="soltar" aria-hidden="true">
    <div>
      <p class="titulo">{{ t('Solte para adicionar') }}</p>
      <p class="apagado">{{ t('em {aba} · {instancia}', { aba: t(ABAS.find((a) => a.tipo === aba)?.rotulo ?? ''), instancia: rotuloInstancia(atual) }) }}</p>
    </div>
  </div>

  <dialog ref="modal" class="modal" aria-labelledby="titulo-remover" @close="confirmar = null">
    <template v-if="confirmar">
      <h2 id="titulo-remover" class="titulo">{{ t('Remover {nome}?', { nome: confirmar.nome }) }}</h2>
      <p class="apagado">{{ t('O arquivo {arquivo} sai da pasta da instância. Para usar de novo, é preciso instalar outra vez.', { arquivo: confirmar.arquivo }) }}</p>
      <div class="botoes">
        <button type="button" class="botao-2" @click="confirmar = null">{{ t('Cancelar') }}</button>
        <button type="button" class="botao" @click="removerConfirmado()">{{ t('Remover') }}</button>
      </div>
    </template>
  </dialog>
</template>

<style scoped>
.vista { display: contents; }
.clicavel { cursor: default; }
.clicavel:hover { background: var(--superficie-2); }
.clicavel:focus-visible { outline: 2px solid var(--lilas); outline-offset: -2px; }
.detalhe { display: flex; flex-direction: column; gap: 16px; }
.voltar { align-self: flex-start; display: inline-flex; align-items: center; gap: 8px; }
.det-topo { display: flex; align-items: center; gap: 20px; padding: 24px; flex-wrap: wrap; }
.det-icone { width: 96px; height: 96px; flex: none; background: #241f36; object-fit: cover; }
.det-icone.letra { font-size: 40px; }
.det-titulo { margin: 0; font-size: 28px; word-break: break-word; }
.det-corpo { padding: 24px; display: flex; flex-direction: column; gap: 12px; }
.det-sub { margin: 0; font-size: 13px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--lilas-claro); }
.det-texto { margin: 0; line-height: 1.6; white-space: pre-line; word-break: break-word; }
.det-dados { margin: 8px 0 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px 24px; }
.det-dados dt { font-size: 12px; color: var(--apagado); }
.det-dados dd { margin: 2px 0 0; font-weight: 600; word-break: break-word; }
.det-links { display: flex; flex-wrap: wrap; gap: 8px; }
.det-tentar { align-self: flex-start; }
.det-nota { margin: 0; font-size: 13px; }
.det-galeria { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px; }
.det-miniatura { padding: 0; border: 1px solid var(--borda); background: #241f36; cursor: zoom-in; aspect-ratio: 16 / 9; overflow: hidden; }
.det-miniatura:hover, .det-miniatura:focus-visible { border-color: var(--lilas); }
.det-miniatura img { width: 100%; height: 100%; object-fit: cover; display: block; }
.det-versoes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
.det-versoes li { display: flex; flex-direction: column; gap: 2px; padding: 12px 0; border-top: 1px solid #221d2e; }
.det-versoes li.destaque { border-left: 3px solid var(--roxo); padding-left: 12px; background: var(--superficie-2); }
.det-meta { font-size: 13px; word-break: break-word; }
.markdown { line-height: 1.6; word-break: break-word; overflow-wrap: anywhere; }
.markdown :deep(h3), .markdown :deep(h4), .markdown :deep(h5), .markdown :deep(h6) { margin: 20px 0 8px; font-size: 18px; }
.markdown :deep(p) { margin: 0 0 12px; }
.markdown :deep(ul), .markdown :deep(ol) { margin: 0 0 12px; padding-left: 24px; }
.markdown :deep(a) { color: var(--lilas-claro); text-decoration: underline; cursor: pointer; }
.markdown :deep(img) { max-width: 100%; height: auto; }
.markdown :deep(code) { background: #221d2e; padding: 1px 5px; font-size: 0.9em; }
.markdown :deep(pre) { background: #15111f; padding: 12px; overflow-x: auto; margin: 0 0 12px; }
.markdown :deep(pre code) { background: none; padding: 0; }
.markdown :deep(blockquote) { margin: 0 0 12px; padding-left: 12px; border-left: 3px solid var(--borda-forte); color: var(--apagado); }
.markdown :deep(hr) { border: 0; border-top: 1px solid var(--borda); margin: 16px 0; }
.imagem-modal { position: fixed; inset: 0; margin: auto; max-width: min(92vw, 1100px); max-height: 92vh; display: flex; flex-direction: column; align-items: center; gap: 12px; z-index: 30; overflow: auto; }
.imagem-modal img { max-width: 100%; max-height: 70vh; object-fit: contain; }
.imagem-modal p { margin: 0; }
.abas { display: flex; gap: 4px; border-bottom: 1px solid var(--borda); flex-wrap: wrap; }
.fonte-acoes { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.acoes-lista { display: flex; gap: 8px; }
.checagem { margin: 0 16px 12px; padding: 12px 16px; border: 1px solid var(--borda); border-left: 3px solid var(--roxo); }
.checagem.perigo { border-left-color: #ef4444; background: rgba(239, 68, 68, 0.08); }
.checagem p { margin: 4px 0; }
.titulo-checagem { font-weight: 600; }
.chip.chip-nova { color: var(--roxo-claro, #c4b5fd); }
.chip.chip-perigo { color: #fff; background: #b91c1c; }
.chip.chip-ok { color: #86efac; }
.aba { background: transparent; border: 0; border-bottom: 3px solid transparent; color: var(--apagado); padding: 12px 16px; min-height: 44px; font-size: 15px; }
.aba:hover { color: var(--texto); }
.aba[aria-selected='true'] { color: var(--texto); border-bottom-color: var(--roxo); font-weight: 600; }
.painel { display: flex; flex-direction: column; gap: 16px; }

.escolher { display: flex; flex-direction: column; gap: 20px; }
.passo { display: flex; gap: 16px; align-items: flex-start; }
.passo h2 { margin: 0 0 4px; font-size: 22px; }
.passo p { margin: 0; }
.numero-passo { flex: none; width: 36px; height: 36px; display: flex; align-items: center; justify-content: center; background: var(--roxo); font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 18px; }
.grade-inst { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 12px; }
.inst { display: flex; align-items: center; gap: 14px; padding: 14px 16px; min-height: 80px; text-align: left; background: var(--superficie); border: 1px solid var(--borda); color: var(--texto); cursor: pointer; }
.inst:hover:not(:disabled) { border-color: var(--lilas); background: var(--superficie-2); }
.inst.nova { border: 2px dashed var(--borda-forte); background: transparent; color: var(--apagado); }
.inst.nova svg { width: 48px; flex: none; }
.inst.nova:hover:not(:disabled) { color: var(--texto); }
.inst:disabled { opacity: 0.5; cursor: default; }
.inst-textos { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.inst-nome { font-weight: 700; font-size: 16px; }
.inst-meta { font-size: 13px; }
.ou { margin: 0; font-size: 14px; }
.link { background: none; border: 0; padding: 0; color: var(--lilas-claro); font: inherit; text-decoration: underline; cursor: pointer; }
.link:hover { color: var(--texto); }

.instalando { display: flex; align-items: center; gap: 14px; padding: 12px 16px; background: var(--superficie); border: 1px solid var(--borda); flex-wrap: wrap; }
.instalando .inst-textos { flex: 1; }
.instalando > p { flex: 1; margin: 0; font-size: 14px; }
.rotulo { font-size: 12px; }
.selo-v, .selo-l { font-size: 13px; padding: 2px 8px; background: var(--fundo); font-weight: 600; margin-left: 4px; }
.selo-v { font-family: var(--titulo); font-style: italic; font-weight: 800; }

.barra { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-end; }
.busca { flex: 1 1 320px; display: flex; align-items: center; gap: 10px; background: var(--superficie); border: 1px solid var(--borda); padding: 0 14px; min-height: 48px; color: var(--apagado); }
.busca:focus-within { border-color: var(--lilas); }
.busca input { flex: 1; background: transparent; border: 0; color: var(--texto); font: inherit; font-size: 15px; outline: none; min-width: 0; }
.so-leitor { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
.campo { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--apagado); }
.campo.linha { flex-direction: row; align-items: center; gap: 10px; font-size: 14px; }
select { background: var(--superficie); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 14px; }

.aviso { display: flex; align-items: center; gap: 20px; padding: 24px; flex-wrap: wrap; margin: 0; }
.aviso > div { flex: 1; min-width: 240px; }
.aviso p { margin: 0; line-height: 1.5; }
.forte { font-weight: 700; font-size: 17px; margin-bottom: 4px !important; }

.boost { background: var(--superficie-2); border: 1px solid #3a2a66; padding: 16px 20px; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
.boost.ligado { border-color: var(--roxo); }
.boost-linha { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; width: 100%; }
.boost .link { font-size: 14px; min-height: 32px; }
.detalhes { width: 100%; border-top: 1px solid #3a2a66; padding-top: 8px; font-size: 14px; }
.detalhes h3 { margin: 12px 0 6px; font-size: 13px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--lilas-claro); }
.detalhes ul { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 4px; line-height: 1.5; }
.detalhes p { margin: 12px 0 0; font-size: 13px; }
.boost .texto { flex: 1; min-width: 260px; display: flex; flex-direction: column; gap: 4px; }
.titulo-boost { font-family: var(--titulo); font-style: italic; font-weight: 800; font-size: 17px; }
.boost .apagado { font-size: 14px; }
.interruptor { display: flex; align-items: center; gap: 10px; font-size: 14px; min-height: 44px; cursor: pointer; white-space: nowrap; }
.interruptor input { width: 20px; height: 20px; accent-color: var(--roxo); cursor: pointer; }

.modos { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
.segmento { display: flex; border: 1px solid var(--borda); }
.segmento button { min-height: 40px; padding: 0 16px; background: transparent; color: var(--apagado); border: 0; font-size: 14px; }
.segmento button[aria-pressed='true'] { background: var(--superficie-2); color: var(--texto); font-weight: 600; box-shadow: inset 0 -2px 0 var(--roxo); }

.nota { margin: 0; font-size: 14px; }
.ok { color: var(--lilas-claro); }
.erro { color: #fca5a5; }

.lista { padding: 0; }
.fonte { padding: 14px 20px; font-size: 13px; color: var(--apagado); }
.linha-vazia { margin: 0; padding: 16px 20px; border-top: 1px solid #221d2e; }
.item { display: flex; align-items: center; gap: 16px; padding: 16px 20px; border-top: 1px solid #221d2e; }
.item.desligado .info, .item.desligado .icone { opacity: 0.5; }
.icone { width: 48px; height: 48px; flex: none; background: #241f36; object-fit: cover; }
.icone.gato { object-fit: contain; padding: 4px; }
.letra { display: flex; align-items: center; justify-content: center; font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 22px; color: var(--lilas-claro); }
.info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
.nome-linha { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
.nome { font-weight: 600; font-size: 16px; }
.chip { font-size: 12px; padding: 2px 8px; background: #221d2e; color: var(--lilas-claro); }
.meta { font-size: 12px; }
.desc { font-size: 14px; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; word-break: break-word; }
.instalado { display: inline-flex; align-items: center; gap: 6px; font-size: 14px; color: var(--lilas-claro); min-height: 44px; white-space: nowrap; }
.instalar {
  display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 40px; min-width: 128px; padding: 0 16px;
  background: transparent; color: var(--lilas-claro); border: 1px solid #3a2a66; font-weight: 600; font-size: 14px; white-space: nowrap;
}
.instalar:hover:not(:disabled) { background: var(--roxo); border-color: var(--roxo); color: #fff; }
.instalar:disabled { color: var(--apagado); cursor: default; }
.girando { width: 14px; height: 14px; border: 2px solid var(--borda-forte); border-top-color: var(--lilas); border-radius: 50%; }
@media (prefers-reduced-motion: no-preference) { .girando { animation: girar 0.8s linear infinite; } }
@keyframes girar { to { transform: rotate(360deg); } }
.remover { min-height: 40px; }
.mais { display: flex; justify-content: center; padding: 16px; border-top: 1px solid #221d2e; }
.esqueleto { display: block; height: 14px; width: 40%; background: var(--superficie-2); }
.esqueleto.curto { width: 70%; }
@media (prefers-reduced-motion: no-preference) {
  [aria-busy='true'] .esqueleto { animation: pulsar 1.4s ease-in-out infinite; }
}
@keyframes pulsar { 50% { opacity: 0.55; } }

.soltar { position: fixed; inset: 16px; z-index: 20; display: flex; align-items: center; justify-content: center; text-align: center; background: rgba(11, 9, 18, 0.86); border: 2px dashed var(--lilas); pointer-events: none; }
.soltar p { margin: 0; }
.soltar .titulo { font-size: 36px; }

.modal { max-width: 460px; padding: 28px; background: var(--superficie); color: var(--texto); border: 1px solid var(--borda-forte); }
.modal::backdrop { background: rgba(11, 9, 18, 0.7); }
.modal h2 { margin: 0 0 8px; font-size: 24px; }
.modal p { margin: 0 0 20px; line-height: 1.5; word-break: break-word; }
.botoes { display: flex; justify-content: flex-end; gap: 12px; }
</style>
