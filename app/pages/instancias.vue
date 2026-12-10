<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import {
  abrirPastaInstancia, carregarInstancias, criarAtalho, definirIcone, duplicarInstancia, exportarModpack, importarModpack,
  removerInstancia, renomearInstancia, rotuloLoader, useInstancias, type Instancia,
} from '~/composables/useInstancias'
import { jogar, useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'

const lista = useInstancias()
const jogo = useJogo()
const noApp = ref(false)
const ocupado = computed(() => jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando')
const aviso = ref('')
const erro = ref('')

function avisar(t: string) {
  aviso.value = t
  erro.value = ''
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
  if (jogo.value.instancia === i.id && jogo.value.fase === 'rodando') return 'Jogando agora'
  if (jogo.value.instancia === i.id && jogo.value.fase === 'preparando') return 'Preparando…'
  return 'Pronta para jogar'
}
function descricao(i: Instancia) {
  if (i.descricao) return i.descricao
  if (i.modpack) return `Modpack ${i.modpack.nome}, versão ${i.modpack.versao}.`
  return i.loader === 'vanilla' ? 'O jogo puro, sem mods.' : `Sua instância ${rotuloLoader(i.loader)}. Adicione mods em Mods e conteúdo.`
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
const criando = ref(false)
const erroModal = ref('')
function abrirCriar() {
  criando.value = true
}
function criada(i: Instancia) {
  criando.value = false
  avisar(`${i.nome} criada. Adicione mods em Mods e conteúdo ou exporte como .mrpack para mandar aos amigos.`)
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
    avisar(`${i.nome} apagada.`)
  })
}

const trabalhando = ref('')
async function duplicar(i: Instancia) {
  menuAberto.value = null
  trabalhando.value = `Duplicando ${i.nome}…`
  await tentar(async () => {
    const c = await duplicarInstancia(i.id)
    avisar(`${c.nome} criada com os mods, configurações e mundos de ${i.nome}.`)
  })
  trabalhando.value = ''
}
const reparando = ref('')
const ETAPAS_REPARO: Record<string, string> = { versao: 'versão', bibliotecas: 'bibliotecas', assets: 'assets (sons e texturas)', java: 'Java' }
async function reparar(i: Instancia) {
  menuAberto.value = null
  reparando.value = i.nome
  trabalhando.value = `Verificando ${i.nome}…`
  progresso.value = null
  await tentar(async () => {
    const r = await invoke<{ assetsRuins: number; baixados: number }>('instancias_reparar', { id: i.id })
    avisar(r.baixados || r.assetsRuins
      ? `${i.nome} reparada: ${r.baixados} ${r.baixados === 1 ? 'arquivo baixado' : 'arquivos baixados'} de novo. Os natives foram refeitos.`
      : `${i.nome} está em ordem: todos os arquivos conferem. Os natives foram refeitos.`)
  })
  trabalhando.value = ''
  progresso.value = null
}
async function atalho(i: Instancia) {
  menuAberto.value = null
  await tentar(async () => {
    const caminho = await criarAtalho(i.id)
    avisar(`Atalho criado em ${caminho}. Ele abre o Ligeirinho já jogando ${i.nome}.`)
  })
}
async function exportar(i: Instancia) {
  menuAberto.value = null
  trabalhando.value = `Exportando ${i.nome}…`
  await tentar(async () => {
    const caminho = await exportarModpack(i.id)
    avisar(`Modpack salvo em ${caminho}. Mande o arquivo para um amigo: no Ligeirinho, é só arrastar para esta tela.`)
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
    if (trabalhando.value.startsWith('Verificando')) trabalhando.value = `Verificando ${reparando.value}: ${ETAPAS_REPARO[payload.etapa] ?? payload.etapa}…`
  }))
  parar.push(await getCurrentWebview().onDragDropEvent(async (ev) => {
    const p = ev.payload
    if (p.type === 'enter' || p.type === 'over') arrastando.value = true
    else if (p.type === 'leave') arrastando.value = false
    else if (p.type === 'drop') {
      arrastando.value = false
      const pack = p.paths.find((c) => c.toLowerCase().endsWith('.mrpack'))
      if (!pack) {
        erro.value = 'Arraste um arquivo .mrpack para importar um modpack.'
        return
      }
      trabalhando.value = 'Importando o modpack…'
      progresso.value = null
      await tentar(async () => {
        const i = await importarModpack(pack)
        avisar(`${i.nome} importado (${i.versao} ${rotuloLoader(i.loader)}).`)
      })
      trabalhando.value = ''
      progresso.value = null
    }
  }))
})
onBeforeUnmount(() => {
  document.removeEventListener('click', fecharMenuFora)
  parar.forEach((f) => f())
})

const rotuloProgresso = computed(() => (progresso.value && progresso.value.total ? ` ${progresso.value.feitos} de ${progresso.value.total} arquivos` : ''))
</script>

<template>
  <Cabecalho titulo="Instâncias" sub="Cada instância tem a sua versão, os seus mods e as suas configurações." />

  <p v-if="!noApp" class="cartao nota-app apagado">Abra pelo app (pnpm app:dev) para criar e gerenciar instâncias.</p>
  <p v-if="trabalhando" class="nota apagado" role="status" aria-live="polite">{{ trabalhando }}{{ rotuloProgresso }}</p>
  <p v-else-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
  <p v-if="erro" class="nota erro" role="alert">{{ erro }}</p>

  <div class="grade">
    <article v-for="i in lista" :key="i.id" class="card">
      <div class="topo-card">
        <button type="button" class="icone-card" :aria-label="`Trocar o ícone de ${i.nome}`" :disabled="!noApp" @click="abrirIcone(i)">
          <IconeInstancia :icone="i.icone" :dados="i.iconeDados" :tamanho="56" />
        </button>
      <div class="selos">
        <span class="selo versao">{{ i.versao }}</span>
        <span class="selo">{{ rotuloLoader(i.loader) }}</span>
        <span v-if="i.modpack" class="selo lilas">Modpack</span>
      </div>
      </div>
      <div class="corpo">
        <h2 class="titulo">{{ i.nome }}</h2>
        <p class="apagado">{{ descricao(i) }}</p>
        <p class="status">{{ estado(i) }}</p>
      </div>
      <div class="acoes">
        <button type="button" class="botao jogar" :disabled="ocupado || !noApp" @click="jogarInstancia(i)">JOGAR</button>
        <button type="button" class="botao-2 icone" :aria-label="`Abrir a pasta de ${i.nome}`" :disabled="!noApp" @click="tentar(() => abrirPastaInstancia(i.id))">
          <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h6l2 2h10v11H3z" /></svg>
        </button>
        <div class="menu-card">
          <button
            type="button" class="botao-2 icone" :aria-label="`Mais opções de ${i.nome}`" aria-haspopup="menu"
            :aria-expanded="menuAberto === i.id" :disabled="!noApp" @click="alternarMenu(i.id)"
          >
            <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
          </button>
          <div v-if="menuAberto === i.id" class="menu" role="menu">
            <NuxtLink role="menuitem" :to="`/conteudo?instancia=${i.id}`">Mods e conteúdo</NuxtLink>
            <button type="button" role="menuitem" @click="abrirIcone(i)">Trocar ícone</button>
            <button v-if="!i.fixa" type="button" role="menuitem" @click="abrirRenomear(i)">Renomear</button>
            <button type="button" role="menuitem" @click="duplicar(i)">Duplicar</button>
            <button type="button" role="menuitem" @click="exportar(i)">Exportar .mrpack</button>
            <button type="button" role="menuitem" @click="atalho(i)">Criar atalho na área de trabalho</button>
            <NuxtLink role="menuitem" class="item-menu" :to="{ path: '/logs', query: { instancia: i.id } }">Ver logs</NuxtLink>
            <button type="button" role="menuitem" :disabled="ocupado" @click="reparar(i)">Verificar e reparar</button>
            <button v-if="!i.fixa" type="button" role="menuitem" class="perigo" @click="menuAberto = null; removendo = i">Apagar</button>
          </div>
        </div>
      </div>
    </article>
  </div>

  <button type="button" class="criar" :disabled="!noApp" @click="abrirCriar()">
    <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
    Criar instância
  </button>

  <section class="cartao importar">
    <h2 class="titulo">Modpacks</h2>
    <p class="apagado">Arraste um arquivo <strong>.mrpack</strong> para esta janela para criar uma instância com ele, ou instale um modpack do Modrinth. Para montar o seu, crie uma instância, adicione os mods e use <strong>Exportar .mrpack</strong> no menu dela.</p>
    <div class="botoes-importar">
      <NuxtLink to="/conteudo?aba=modpack" class="botao-2">Buscar modpacks no Modrinth</NuxtLink>
    </div>
  </section>

  <div v-if="arrastando" class="soltar" aria-hidden="true">
    <div><p class="titulo">Solte o .mrpack</p><p class="apagado">para criar uma instância com o modpack</p></div>
  </div>

  <CriarInstancia :aberto="criando" @fechar="criando = false" @criada="criada" />

  <Modal :aberto="!!trocandoIcone" :titulo="`Ícone de ${trocandoIcone?.nome ?? ''}`" largo @fechar="trocandoIcone = null">
    <SeletorIcone v-model:icone="iconeEditado" v-model:dados="iconeDados" />
    <p v-if="erroModal" class="erro" role="alert">{{ erroModal }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="trocandoIcone = null">Cancelar</button>
      <button type="button" class="botao" :disabled="iconeEditado === 'imagem' && !iconeDados" @click="confirmarIcone()">Salvar</button>
    </template>
  </Modal>

  <Modal :aberto="!!renomeando" titulo="Renomear instância" @fechar="renomeando = null">
    <form class="form" @submit.prevent="confirmarRenomear()">
      <label class="campo">Nome
        <input v-model="nomeEditado" type="text" maxlength="40" required autofocus>
      </label>
      <p v-if="erroModal" class="erro" role="alert">{{ erroModal }}</p>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="renomeando = null">Cancelar</button>
      <button type="button" class="botao" :disabled="!nomeEditado.trim()" @click="confirmarRenomear()">Salvar</button>
    </template>
  </Modal>

  <Modal :aberto="!!removendo" :titulo="`Apagar ${removendo?.nome ?? ''}?`" @fechar="removendo = null">
    <p class="apagado">Os mods, as configurações e os <strong>mundos</strong> desta instância são apagados do PC. Isso não tem volta.</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="removendo = null">Cancelar</button>
      <button type="button" class="botao perigo" @click="confirmarRemover()">Apagar</button>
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
.botoes-importar { display: flex; gap: 12px; flex-wrap: wrap; }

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
