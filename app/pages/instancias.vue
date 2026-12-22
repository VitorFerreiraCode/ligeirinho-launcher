<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import {
  abrirPastaInstancia, carregarInstancias, criarAtalho, definirIcone, definirPerfil, duplicarInstancia, escolherModpack, exportarModpack, importarModpack, instalarLigeirinho,
  nomeInstancia, removerInstancia, renomearInstancia, rotuloLoader, useInstancias, type Instancia,
} from '~/composables/useInstancias'
import { PERFIS, type Perfil } from '~/composables/useConfig'
import { jogar, useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'
import { detectarJavas, gravarJvm, lerJvm, textoEscolha, textoFaixa, textoRecusa, type AjustesJvm, type InfoJvm, type JavaEncontrado } from '~/composables/useJava'
import { comValorAtual, opcoesMinima } from '~/lib/java'

const lista = useInstancias()
const jogo = useJogo()
const noApp = ref(false)
const ocupado = computed(() => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando')
const aviso = ref('')
const erro = ref('')

function avisar(texto: string) {
  aviso.value = texto
  erro.value = ''
}

// --- Importar de outros launchers (Prism, MultiMC, CurseForge, oficial) -----------------
interface Encontrada { launcher: string; nome: string; versao: string; loader: string; pasta: string; mods: number; mundos: number; motivo: string | null }
// Nome de launcher que o núcleo manda em português (os outros são nomes próprios).
_t('Minecraft oficial')
const procurando = ref(false)
const encontradas = ref<Encontrada[] | null>(null)
const importandoDe = ref('')

async function procurarOutros() {
  procurando.value = true
  try {
    encontradas.value = await invoke<Encontrada[]>('importar_procurar')
  } catch (e) {
    erro.value = String(e)
  } finally {
    procurando.value = false
  }
}

async function importarDeOutro(e: Encontrada) {
  importandoDe.value = e.pasta
  try {
    const i = await invoke<Instancia>('importar_instancia', { pasta: e.pasta })
    await carregarInstancias()
    encontradas.value = null
    avisar(t('{nome} importada do {launcher}: mods, mundos e configurações copiados. A original continua lá.', { nome: i.nome, launcher: t(e.launcher) }))
  } catch (x) {
    erro.value = String(x)
    encontradas.value = null
  } finally {
    importandoDe.value = ''
  }
}
async function tentar(acao: () => Promise<unknown>) {
  erro.value = ''
  try {
    await acao()
  } catch (e) {
    erro.value = String(e)
  }
}

function estado(i: Instancia) {
  if (jogo.value.instancia === i.id && jogo.value.fase === 'rodando') return t('Jogando agora')
  if (jogo.value.instancia === i.id && jogo.value.fase === 'preparando') return t('Preparando…')
  return t('Pronta para jogar')
}
function descricao(i: Instancia) {
  if (i.descricao) return i.fixa ? t(i.descricao) : i.descricao
  if (i.modpack) return t('Modpack {nome}, versão {versao}.', { nome: i.modpack.nome, versao: i.modpack.versao })
  return i.loader === 'vanilla' ? t('O jogo puro, sem mods.') : t('Sua instância {loader}. Adicione mods em Mods e conteúdo.', { loader: rotuloLoader(i.loader) })
}

async function jogarInstancia(i: Instancia) {
  await jogar(i.id)
  await navigateTo('/')
}

// --- Menu de cada card -----------------------------------------------------------
const menuAberto = ref<string | null>(null)
function alternarMenu(id: string) {
  menuAberto.value = menuAberto.value === id ? null : id
}
function fecharMenuFora(e: MouseEvent) {
  if (!(e.target as HTMLElement).closest('.menu-card')) menuAberto.value = null
}

// --- Criar ---------------------------------------------------------------------------
// ?criar=1 (vindo dos primeiros passos): abre a criação e, ao criar, segue direto para os mods.
const rota = useRoute()
const montando = rota.query.criar === '1'
const criando = ref(montando)
const erroModal = ref('')
function abrirCriar() {
  criando.value = true
}
function criada(i: Instancia) {
  criando.value = false
  if (montando) {
    void navigateTo({ path: '/conteudo', query: { instancia: i.id } })
    return
  }
  avisar(t('{nome} criada. Adicione mods em Mods e conteúdo ou exporte como .mrpack para mandar aos amigos.', { nome: i.nome }))
}

// --- Ícone ------------------------------------------------------------------------------
const trocandoIcone = ref<Instancia | null>(null)
const iconeEditado = ref('')
const iconeDados = ref<string | null>(null)
function abrirIcone(i: Instancia) {
  menuAberto.value = null
  iconeEditado.value = i.icone
  iconeDados.value = i.iconeDados ?? null
  erroModal.value = ''
  trocandoIcone.value = i
}
async function confirmarIcone() {
  const i = trocandoIcone.value
  if (!i) return
  try {
    await definirIcone(i.id, iconeEditado.value, iconeEditado.value === 'imagem' ? iconeDados.value ?? undefined : undefined)
    trocandoIcone.value = null
  } catch (e) {
    erroModal.value = String(e)
  }
}

// --- Desempenho ---------------------------------------------------------------------------
const ajustando = ref<Instancia | null>(null)
const perfilEditado = ref<Perfil | ''>('')
const OPCOES_PERFIL = [
  { id: '' as const, rotulo: _t('Igual às Configurações'), detalhe: _t('Usa o perfil e a memória escolhidos em Configurações.') },
  ...PERFIS,
]
// Memória, Java e argumentos só desta instância (vazio = segue as Configurações).
const infoJvm = ref<InfoJvm | null>(null)
const ajustesEditados = ref<AjustesJvm>({ memoriaMb: null, memoriaMinMb: null, java: null, jvmExtra: '' })
const javasPc = ref<JavaEncontrado[]>([])
const gbMem = (mb: number) => (mb < 1024 ? `${mb} MB` : `${(mb / 1024).toLocaleString(localidade(), { maximumFractionDigits: 1 })} GB`)
async function abrirPerfil(i: Instancia) {
  menuAberto.value = null
  perfilEditado.value = i.perfil ?? ''
  erroModal.value = ''
  infoJvm.value = null
  ajustesEditados.value = { memoriaMb: null, memoriaMinMb: null, java: null, jvmExtra: '' }
  ajustando.value = i
  // A lista de Javas fica no cache do núcleo: abrir de novo é instantâneo.
  void detectarJavas().then((l) => (javasPc.value = l)).catch(() => {})
  try {
    const info = await lerJvm(i.id)
    if (ajustando.value?.id !== i.id) return
    infoJvm.value = info
    ajustesEditados.value = { ...info.ajustes }
  } catch (e) {
    erroModal.value = String(e)
  }
}
const opcoesMinInstancia = computed(() => {
  const info = infoJvm.value
  if (!info) return []
  const teto = ajustesEditados.value.memoriaMb ?? info.memoriaGlobalMb ?? Math.max(1024, info.memoriaTotalMb - 2048)
  const padrao = info.memoriaMinGlobalMb != null ? t('Igual às Configurações ({gb})', { gb: gbMem(info.memoriaMinGlobalMb) }) : t('Automática')
  return [
    { valor: '', rotulo: padrao },
    ...comValorAtual(opcoesMinima(teto), ajustesEditados.value.memoriaMinMb).map((mb) => ({ valor: String(mb), rotulo: gbMem(mb) })),
  ]
})
const memoriaMinInstancia = computed({
  get: () => (ajustesEditados.value.memoriaMinMb == null ? '' : String(ajustesEditados.value.memoriaMinMb)),
  set: (v: string | undefined) => (ajustesEditados.value.memoriaMinMb = v ? Number(v) : null),
})
// Baixar a máxima abaixo da mínima puxa a mínima junto (o núcleo confere de novo ao gravar).
watch(() => ajustesEditados.value.memoriaMb, (max) => {
  const a = ajustesEditados.value
  if (max != null && a.memoriaMinMb != null && a.memoriaMinMb > max) a.memoriaMinMb = max
})
async function confirmarPerfil() {
  const i = ajustando.value
  if (!i) return
  try {
    await definirPerfil(i.id, perfilEditado.value || null)
    if (infoJvm.value) await gravarJvm(i.id, ajustesEditados.value)
    ajustando.value = null
  } catch (e) {
    erroModal.value = String(e)
  }
}

// --- Renomear e remover -------------------------------------------------------------------
const renomeando = ref<Instancia | null>(null)
const nomeEditado = ref('')
function abrirRenomear(i: Instancia) {
  menuAberto.value = null
  nomeEditado.value = i.nome
  erroModal.value = ''
  renomeando.value = i
}
async function confirmarRenomear() {
  const i = renomeando.value
  if (!i) return
  try {
    await renomearInstancia(i.id, nomeEditado.value)
    renomeando.value = null
  } catch (e) {
    erroModal.value = String(e)
  }
}

const removendo = ref<Instancia | null>(null)
async function confirmarRemover() {
  const i = removendo.value
  removendo.value = null
  if (i) await tentar(async () => {
    await removerInstancia(i.id)
    avisar(t('{nome} apagada.', { nome: nomeInstancia(i) }))
  })
}

const trabalhando = ref('')
async function duplicar(i: Instancia) {
  menuAberto.value = null
  trabalhando.value = t('Duplicando {nome}…', { nome: nomeInstancia(i) })
  await tentar(async () => {
    const c = await duplicarInstancia(i.id)
    avisar(t('{copia} criada com os mods, configurações e mundos de {nome}.', { copia: c.nome, nome: nomeInstancia(i) }))
  })
  trabalhando.value = ''
}
const reparando = ref('')
const ETAPAS_REPARO: Record<string, string> = { versao: _t('versão'), bibliotecas: _t('bibliotecas'), assets: _t('assets (sons e texturas)'), java: 'Java' }
async function reparar(i: Instancia) {
  menuAberto.value = null
  reparando.value = nomeInstancia(i)
  trabalhando.value = t('Verificando {nome}…', { nome: reparando.value })
  progresso.value = null
  await tentar(async () => {
    const r = await invoke<{ assetsRuins: number; baixados: number }>('instancias_reparar', { id: i.id })
    avisar(r.baixados || r.assetsRuins
      ? (r.baixados === 1
          ? t('{nome} reparada: 1 arquivo baixado de novo. Os natives foram refeitos.', { nome: nomeInstancia(i) })
          : t('{nome} reparada: {n} arquivos baixados de novo. Os natives foram refeitos.', { nome: nomeInstancia(i), n: r.baixados }))
      : t('{nome} está em ordem: todos os arquivos conferem. Os natives foram refeitos.', { nome: nomeInstancia(i) }))
  })
  trabalhando.value = ''
  reparando.value = ''
  progresso.value = null
}
async function ligeirinho(i: Instancia) {
  menuAberto.value = null
  trabalhando.value = t('Instalando o Ligeirinho em {nome}…', { nome: nomeInstancia(i) })
  await tentar(async () => {
    const n = await instalarLigeirinho(i.id)
    avisar(n.loader !== i.loader
      ? t('Ligeirinho instalado em {nome}. A instância passou para o Fabric.', { nome: nomeInstancia(i) })
      : t('Ligeirinho instalado em {nome}.', { nome: nomeInstancia(i) }))
  })
  trabalhando.value = ''
}
async function atalho(i: Instancia) {
  menuAberto.value = null
  await tentar(async () => {
    const caminho = await criarAtalho(i.id)
    avisar(t('Atalho criado em {caminho}. Ele abre o Ligeirinho já jogando {nome}.', { caminho, nome: nomeInstancia(i) }))
  })
}
async function exportar(i: Instancia) {
  menuAberto.value = null
  trabalhando.value = t('Exportando {nome}…', { nome: nomeInstancia(i) })
  await tentar(async () => {
    const caminho = await exportarModpack(i.id)
    avisar(t('Modpack salvo em {caminho}. Mande o arquivo para um amigo: no Ligeirinho, é só arrastar para esta tela.', { caminho }))
  })
  trabalhando.value = ''
}

// --- Importar .mrpack (arrastar) e progresso ---------------------------------------------
const arrastando = ref(false)
const progresso = ref<{ feitos: number; total: number } | null>(null)
let parar: Array<() => void> = []

onMounted(async () => {
  noApp.value = noTauri()
  document.addEventListener('click', fecharMenuFora)
  if (!noApp.value) return
  await carregarInstancias()
  const { getCurrentWebview } = await import('@tauri-apps/api/webview')
  const { listen } = await import('@tauri-apps/api/event')
  parar.push(await listen<{ feitos: number; total: number }>('modpack-progresso', ({ payload }) => (progresso.value = payload)))
  parar.push(await listen<{ etapa: string; feitos: number; total: number }>('reparo-progresso', ({ payload }) => {
    progresso.value = payload
    if (trabalhando.value && reparando.value) trabalhando.value = t('Verificando {nome}: {etapa}…', { nome: reparando.value, etapa: ETAPAS_REPARO[payload.etapa] ? t(ETAPAS_REPARO[payload.etapa]!) : payload.etapa })
  }))
  parar.push(await getCurrentWebview().onDragDropEvent(async (ev) => {
    const p = ev.payload
    if (p.type === 'enter' || p.type === 'over') arrastando.value = true
    else if (p.type === 'leave') arrastando.value = false
    else if (p.type === 'drop') {
      arrastando.value = false
      const pack = p.paths.find((c) => c.toLowerCase().endsWith('.mrpack'))
      if (!pack) {
        erro.value = t('Arraste um arquivo .mrpack para importar um modpack.')
        return
      }
      await importarArquivo(pack)
    }
  }))
})

/** Cria a instância a partir de um .mrpack no disco (arrastado ou escolhido). */
async function importarArquivo(pack: string) {
  trabalhando.value = t('Importando o modpack…')
  progresso.value = null
  await tentar(async () => {
    const i = await importarModpack(pack)
    avisar(t('{nome} importado ({versao} {loader}).', { nome: i.nome, versao: i.versao, loader: rotuloLoader(i.loader) }))
  })
  trabalhando.value = ''
  progresso.value = null
}

async function escolherArquivo() {
  if (trabalhando.value) return
  const pack = await escolherModpack().catch(() => null)
  if (pack) await importarArquivo(pack)
}
onBeforeUnmount(() => {
  document.removeEventListener('click', fecharMenuFora)
  parar.forEach((f) => f())
})

const rotuloProgresso = computed(() => (progresso.value && progresso.value.total ? ' ' + t('{feitos} de {total} arquivos', { feitos: progresso.value.feitos, total: progresso.value.total }) : ''))
</script>

<template>
  <Cabecalho :titulo="t('Instâncias')" :sub="t('Cada instância tem a sua versão, os seus mods e as suas configurações.')" />

  <p v-if="!noApp" class="cartao nota-app apagado">{{ t('Abra pelo app (pnpm app:dev) para criar e gerenciar instâncias.') }}</p>
  <p v-if="trabalhando" class="nota apagado" role="status" aria-live="polite">{{ trabalhando }}{{ rotuloProgresso }}</p>
  <p v-else-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
  <p v-if="erro" class="nota erro" role="alert">{{ erro }}</p>

  <div class="grade">
    <article v-for="i in lista" :key="i.id" class="card">
      <div class="topo-card">
        <button type="button" class="icone-card" :aria-label="t('Trocar o ícone de {nome}', { nome: nomeInstancia(i) })" :disabled="!noApp" @click="abrirIcone(i)">
          <IconeInstancia :icone="i.icone" :dados="i.iconeDados" :tamanho="56" />
        </button>
      <div class="selos">
        <span class="selo versao">{{ i.versao }}</span>
        <span class="selo">{{ rotuloLoader(i.loader) }}</span>
        <span v-if="i.modpack" class="selo lilas">Modpack</span>
      </div>
      </div>
      <div class="corpo">
        <h2 class="titulo">{{ nomeInstancia(i) }}</h2>
        <p class="apagado">{{ descricao(i) }}</p>
        <p class="status">{{ estado(i) }}</p>
      </div>
      <div class="acoes">
        <button type="button" class="botao jogar" :disabled="ocupado || !noApp" @click="jogarInstancia(i)">{{ t('JOGAR') }}</button>
        <button type="button" class="botao-2 icone" :aria-label="t('Abrir a pasta de {nome}', { nome: nomeInstancia(i) })" :disabled="!noApp" @click="tentar(() => abrirPastaInstancia(i.id))">
          <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h6l2 2h10v11H3z" /></svg>
        </button>
        <div class="menu-card">
          <button
            type="button" class="botao-2 icone" :aria-label="t('Mais opções de {nome}', { nome: nomeInstancia(i) })" aria-haspopup="menu"
            :aria-expanded="menuAberto === i.id" :disabled="!noApp" @click="alternarMenu(i.id)"
          >
            <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
          </button>
          <div v-if="menuAberto === i.id" class="menu" role="menu">
            <NuxtLink role="menuitem" :to="`/conteudo?instancia=${i.id}`">{{ t('Mods e conteúdo') }}</NuxtLink>
            <button type="button" role="menuitem" @click="abrirIcone(i)">{{ t('Trocar ícone') }}</button>
            <button type="button" role="menuitem" @click="abrirPerfil(i)">{{ t('Desempenho e Java') }}</button>
            <button v-if="!i.fixa" type="button" role="menuitem" @click="abrirRenomear(i)">{{ t('Renomear') }}</button>
            <button v-if="!i.fixa" type="button" role="menuitem" :disabled="ocupado || !!trabalhando" @click="ligeirinho(i)">{{ t('Instalar o Ligeirinho') }}</button>
            <button type="button" role="menuitem" @click="duplicar(i)">{{ t('Duplicar') }}</button>
            <button type="button" role="menuitem" @click="exportar(i)">{{ t('Exportar .mrpack') }}</button>
            <button type="button" role="menuitem" @click="atalho(i)">{{ t('Criar atalho na área de trabalho') }}</button>
            <NuxtLink role="menuitem" class="item-menu" :to="{ path: '/logs', query: { instancia: i.id } }">{{ t('Ver logs') }}</NuxtLink>
            <button type="button" role="menuitem" :disabled="ocupado" @click="reparar(i)">{{ t('Verificar e reparar') }}</button>
            <button v-if="!i.fixa" type="button" role="menuitem" class="perigo" @click="menuAberto = null; removendo = i">{{ t('Apagar') }}</button>
          </div>
        </div>
      </div>
    </article>
  </div>

  <section v-if="!lista.some((i) => !i.fixa)" class="cartao importar">
    <h2 class="titulo">{{ t('Nenhuma instância sua ainda') }}</h2>
    <p class="apagado">{{ t('Crie uma instância ou instale um modpack pronto do Modrinth.') }}</p>
    <div class="botoes-importar">
      <NuxtLink to="/modpacks" class="botao">{{ t('Buscar modpacks') }}</NuxtLink>
      <button v-if="noApp" type="button" class="botao-2" :disabled="!!trabalhando" @click="escolherArquivo">{{ t('Importar arquivo .mrpack') }}</button>
    </div>
  </section>

  <button type="button" class="criar" :disabled="!noApp" @click="abrirCriar()">
    <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
    {{ t('Criar instância') }}
  </button>

  <section class="cartao importar">
    <h2 class="titulo">{{ t('Modpacks') }}</h2>
    <p class="apagado" v-html="t('Use <strong>Importar arquivo .mrpack</strong> (ou arraste o arquivo para esta janela) para criar uma instância com ele, ou instale um modpack do Modrinth. Para montar o seu, crie uma instância, adicione os mods e use <strong>Exportar .mrpack</strong> no menu dela.')" />
    <div class="botoes-importar">
      <NuxtLink to="/modpacks" class="botao-2">{{ t('Buscar modpacks no Modrinth') }}</NuxtLink>
      <button v-if="noApp" type="button" class="botao-2" :disabled="!!trabalhando" @click="escolherArquivo">{{ t('Importar arquivo .mrpack') }}</button>
      <button v-if="noApp" type="button" class="botao-2" :disabled="procurando" @click="procurarOutros">
        {{ procurando ? t('Procurando…') : t('Importar de outro launcher') }}
      </button>
    </div>
  </section>

  <div v-if="arrastando" class="soltar" aria-hidden="true">
    <div><p class="titulo">{{ t('Solte o .mrpack') }}</p><p class="apagado">{{ t('para criar uma instância com o modpack') }}</p></div>
  </div>

  <CriarInstancia :aberto="criando" @fechar="criando = false" @criada="criada" />

  <Modal :aberto="!!trocandoIcone" :titulo="t('Ícone de {nome}', { nome: trocandoIcone ? nomeInstancia(trocandoIcone) : '' })" largo @fechar="trocandoIcone = null">
    <SeletorIcone v-model:icone="iconeEditado" v-model:dados="iconeDados" />
    <p v-if="erroModal" class="erro" role="alert">{{ erroModal }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="trocandoIcone = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="iconeEditado === 'imagem' && !iconeDados" @click="confirmarIcone()">{{ t('Salvar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!ajustando" :titulo="t('Desempenho de {nome}', { nome: ajustando ? nomeInstancia(ajustando) : '' })" largo @fechar="ajustando = null">
    <div class="perfis" role="radiogroup" :aria-label="t('Perfil de desempenho')">
      <label v-for="o in OPCOES_PERFIL" :key="o.id" class="perfil" :class="{ marcado: perfilEditado === o.id }">
        <input v-model="perfilEditado" type="radio" name="perfil" :value="o.id">
        <span><strong>{{ t(o.rotulo) }}</strong><small class="apagado">{{ t(o.detalhe) }}</small></span>
      </label>
    </div>
    <p class="apagado nota">{{ t('Com um perfil próprio, a memória das Configurações não vale aqui: fica a automática ou a escolhida abaixo.') }}</p>

    <p v-if="!infoJvm && !erroModal" class="apagado nota">{{ t('Carregando…') }}</p>
    <div v-if="infoJvm" class="jvm">
      <h3>{{ t('Memória') }}</h3>
      <p class="apagado nota">
        {{ t('Recomendado para esta instância: {gb}.', { gb: gbMem(infoJvm.recomendadaMb) }) }}
        <template v-if="infoJvm.memoriaGlobalMb != null && !perfilEditado">{{ t('Sem escolha aqui, vale a das Configurações ({gb}).', { gb: gbMem(infoJvm.memoriaGlobalMb) }) }}</template>
      </p>
      <BarraMemoria v-model="ajustesEditados.memoriaMb" :total-mb="infoJvm.memoriaTotalMb" :recomendado-mb="infoJvm.recomendadaMb" />
      <div class="linha">
        <span>{{ t('Memória mínima') }}</span>
        <Seletor v-model="memoriaMinInstancia" :rotulo="t('Memória mínima')" :opcoes="opcoesMinInstancia" />
      </div>

      <h3>Java</h3>
      <p class="apagado nota">{{ t('Esta versão precisa de {faixa}.', { faixa: textoFaixa(infoJvm.faixa) }) }}</p>
      <p v-if="ajustesEditados.java === infoJvm.ajustes.java" class="nota agora">
        {{ t('Vai abrir com: {java}', { java: textoEscolha(infoJvm) }) }}<template v-if="infoJvm.escolha.tipo === 'proprio'"> · <code>{{ infoJvm.escolha.caminho }}</code></template>
      </p>
      <p v-if="ajustesEditados.java === infoJvm.ajustes.java && textoRecusa(infoJvm)" class="nota alerta" role="alert">{{ textoRecusa(infoJvm) }}</p>
      <SeletorJava v-model="ajustesEditados.java" :javas="javasPc" :faixa="infoJvm.faixa" :rotulo="t('Java desta instância')" :automatico="t('Igual às Configurações (automático)')" />

      <h3>{{ t('Argumentos do Java') }}</h3>
      <p class="apagado nota">{{ t('Só desta instância, depois dos das Configurações. Memória (-Xmx/-Xms), classpath e agentes são ignorados.') }}</p>
      <input v-model="ajustesEditados.jvmExtra" type="text" class="texto-jvm" spellcheck="false" maxlength="2000" :aria-label="t('Argumentos do Java desta instância')" placeholder="-Dexemplo=1">
    </div>
    <p v-if="erroModal" class="erro" role="alert">{{ erroModal }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="ajustando = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" @click="confirmarPerfil()">{{ t('Salvar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!renomeando" :titulo="t('Renomear instância')" @fechar="renomeando = null">
    <form class="form" @submit.prevent="confirmarRenomear()">
      <label class="campo">{{ t('Nome') }}
        <input v-model="nomeEditado" type="text" maxlength="40" required autofocus>
      </label>
      <p v-if="erroModal" class="erro" role="alert">{{ erroModal }}</p>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="renomeando = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="!nomeEditado.trim()" @click="confirmarRenomear()">{{ t('Salvar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="!!encontradas" :titulo="t('Importar de outro launcher')" largo @fechar="encontradas = null">
    <p class="apagado">{{ t('Prism Launcher, MultiMC, CurseForge e o launcher oficial. Copiamos mods, resource packs, shaders, mundos e configurações; a instância original não muda.') }}</p>
    <p v-if="!encontradas?.length" class="nota">{{ t('Não achamos instâncias de outros launchers neste computador.') }}</p>
    <ul v-else class="encontradas">
      <li v-for="e in encontradas" :key="e.pasta">
        <div>
          <strong>{{ e.nome }}</strong>
          <span class="apagado">{{ t(e.launcher) }} · {{ e.versao }} {{ rotuloLoader(e.loader) }}</span>
          <small class="apagado">{{ e.mods === 1 ? t('1 mod') : t('{n} mods', { n: e.mods }) }} · {{ e.mundos === 1 ? t('1 mundo') : t('{n} mundos', { n: e.mundos }) }}</small>
          <small v-if="e.motivo" class="erro">{{ e.motivo }}</small>
        </div>
        <button type="button" class="botao-2" :disabled="!!e.motivo || !!importandoDe" @click="importarDeOutro(e)">
          {{ importandoDe === e.pasta ? t('Importando…') : t('Importar') }}
        </button>
      </li>
    </ul>
  </Modal>

  <Modal :aberto="!!removendo" :titulo="t('Apagar {nome}?', { nome: removendo ? nomeInstancia(removendo) : '' })" @fechar="removendo = null">
    <p class="apagado" v-html="t('Os mods, as configurações e os <strong>mundos</strong> desta instância são apagados do PC. Isso não tem volta.')" />
    <template #botoes>
      <button type="button" class="botao-2" @click="removendo = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao perigo" @click="confirmarRemover()">{{ t('Apagar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.nota-app { margin: 0; padding: 20px; }
.nota { margin: 0; font-size: 14px; }
.ok { color: var(--lilas-claro); }
.erro { margin: 0; color: #fca5a5; font-size: 14px; }

.grade { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 20px; }
.card { background: var(--superficie); border: 1px solid var(--borda); display: flex; flex-direction: column; }
.topo-card { display: flex; align-items: flex-start; gap: 14px; padding: 16px 20px 0; }
.icone-card { padding: 4px; background: var(--fundo); border: 1px solid var(--borda); cursor: pointer; flex-shrink: 0; }
.icone-card:hover:not(:disabled) { border-color: var(--lilas); }
.icone-card:disabled { cursor: default; }
.selos { display: flex; gap: 8px; flex-wrap: wrap; padding-top: 4px; }
.selo { background: var(--fundo); padding: 4px 10px; font-size: 13px; font-weight: 600; }
.selo.versao { font-family: var(--titulo); font-style: italic; font-weight: 800; font-size: 15px; }
.selo.lilas { color: var(--lilas-claro); }
.corpo { flex: 1; padding: 14px 20px 16px; display: flex; flex-direction: column; gap: 6px; }
.corpo h2 { margin: 0; font-size: 20px; font-weight: 800; }
.corpo p { margin: 0; font-size: 14px; line-height: 1.5; }
.status { color: var(--lilas-claro); font-size: 13px !important; }
.acoes { display: flex; gap: 8px; padding: 0 20px 20px; align-items: center; }
.jogar { flex: 1; }
.icone { padding: 0; width: 44px; }
.menu-card { position: relative; }
.menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 10; min-width: 200px; display: flex; flex-direction: column; background: var(--superficie-2); border: 1px solid var(--borda-forte); box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5); }
.menu a, .menu button { display: block; text-align: left; padding: 12px 16px; background: transparent; border: 0; color: var(--texto); font-size: 14px; text-decoration: none; }
.menu a:hover, .menu button:hover { background: var(--superficie); color: var(--texto); }
.menu .perigo { color: #fca5a5; border-top: 1px solid var(--borda); }

.criar { border: 2px dashed var(--borda-forte); background: transparent; color: var(--apagado); min-height: 96px; display: flex; align-items: center; justify-content: center; gap: 10px; font-size: 16px; font-weight: 600; }
.criar:hover:not(:disabled) { border-color: var(--lilas); color: var(--texto); }
.criar:disabled { opacity: 0.5; cursor: default; }

.importar { padding: 24px; display: flex; flex-direction: column; gap: 12px; }
.importar h2 { margin: 0; font-size: 20px; font-weight: 800; }
.importar p { margin: 0; line-height: 1.5; font-size: 14px; }
.encontradas { list-style: none; margin: 12px 0 0; padding: 0; display: flex; flex-direction: column; gap: 8px; max-height: 50vh; overflow: auto; }
.encontradas li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px; border: 1px solid var(--borda); }
.encontradas li > div { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.botoes-importar { display: flex; gap: 12px; flex-wrap: wrap; }

.perfis { display: flex; flex-direction: column; gap: 8px; margin-bottom: 12px; }
.perfil { display: flex; align-items: flex-start; gap: 12px; padding: 12px 14px; border: 1px solid var(--borda-forte); cursor: pointer; }
.perfil:hover { border-color: var(--lilas); }
.perfil.marcado { border-color: var(--roxo); background: var(--superficie-2); }
.perfil input { margin: 3px 0 0; accent-color: var(--roxo); }
.perfil span { display: flex; flex-direction: column; gap: 2px; }
.perfil small { font-size: 13px; line-height: 1.45; }

.jvm { display: flex; flex-direction: column; gap: 10px; margin-top: 8px; }
.jvm h3 { margin: 12px 0 0; font-size: 16px; font-weight: 800; }
.jvm .linha { display: flex; align-items: center; justify-content: space-between; gap: 16px; font-size: 14px; }
.agora { color: var(--lilas-claro); word-break: break-all; }
.alerta { color: #facc15; }
.texto-jvm { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 14px; }
.texto-jvm:focus { border-color: var(--lilas); outline: none; }

.form { display: flex; flex-direction: column; gap: 16px; }
.campo { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--apagado); border: 0; padding: 0; margin: 0; }
.campo legend { padding: 0; margin-bottom: 6px; }
.campo input[type='text'], .campo select { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda); min-height: 44px; padding: 0 12px; font: inherit; font-size: 15px; }
.campo input[type='text']:focus, .campo select:focus { border-color: var(--lilas); outline: none; }
.botao.perigo { background: #b91c1c; }
.botao.perigo:hover { background: #dc2626; }

.soltar { position: fixed; inset: 16px; z-index: 20; display: flex; align-items: center; justify-content: center; text-align: center; background: rgba(11, 9, 18, 0.86); border: 2px dashed var(--lilas); pointer-events: none; }
.soltar p { margin: 0; }
.soltar .titulo { font-size: 36px; }
</style>
