<script setup lang="ts">
import {
  ABAS, BOOST, abrirPasta, adicionar, alternar, boost, buscar, categoria, categoriaPrincipal, downloads, instalar, listar, remover,
  type Instalado, type Ordem, type ResultadoBusca, type TipoConteudo,
} from '~/composables/useConteudo'
import { useJogo } from '~/composables/useJogo'
import { buscarModpacks, carregarInstancias, instalarModpack, rotuloInstancia, rotuloLoader, useInstancias } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'

const jogo = useJogo()
const noApp = ref(false)

const rota = useRoute()
const lista = useInstancias()
const aba = ref<TipoConteudo | 'modpack'>(ABAS.some((a) => a.tipo === rota.query.aba) ? (rota.query.aba as TipoConteudo | 'modpack') : 'mod')
const instancia = ref<string>(typeof rota.query.instancia === 'string' ? rota.query.instancia : 'mais-recente')
const modo = ref<'explorar' | 'instalados'>('explorar')
const termo = ref('')
const ordem = ref<Ordem>('relevance')

const atual = computed(() => {
  const i = lista.value.find((x) => x.id === instancia.value) ?? lista.value[0]!
  return { ...i, loaderRotulo: rotuloLoader(i.loader) }
})
const tipo = computed<TipoConteudo | null>(() => (aba.value === 'modpack' ? null : aba.value))
/** Combinações que não dão: vanilla com mods/shaders e shaders na Forge antiga. */
const bloqueio = computed(() => {
  if (atual.value.loader === 'vanilla' && (aba.value === 'mod' || aba.value === 'shader'))
    return { titulo: 'Instâncias vanilla não aceitam mods', texto: 'O jogo puro não carrega mods nem shaders. Resource packs funcionam. Para mods, crie uma instância com Fabric em Instâncias.' }
  if (aba.value === 'shader' && atual.value.loader === 'forge')
    return { titulo: `Shaders na ${atual.value.versao} precisam do OptiFine`, texto: 'O OptiFine não pode ser redistribuído, então o Ligeirinho não instala shaders no Forge antigo. Em instâncias Fabric eles funcionam com o Iris, que entra sozinho.' }
  return null
})
const semShaders = computed(() => !!bloqueio.value)
const jogoAberto = computed(() => jogo.value.fase === 'rodando' && jogo.value.instancia === instancia.value)

// --- Instalados -----------------------------------------------------------
const instalados = ref<Instalado[]>([])
const modsInstalados = ref<Instalado[]>([])
const erroLista = ref('')

async function carregarInstalados() {
  if (!noApp.value || !tipo.value) return
  erroLista.value = ''
  try {
    instalados.value = await listar(instancia.value, tipo.value)
    modsInstalados.value = tipo.value === 'mod' ? instalados.value : await listar(instancia.value, 'mod')
  } catch (e) {
    erroLista.value = String(e)
  }
}

const projetosInstalados = computed(() => new Set(instalados.value.map((i) => i.origem?.projeto).filter(Boolean)))
const boostLigado = computed(() => {
  const ativos = new Set(modsInstalados.value.filter((i) => i.ativo).map((i) => i.origem?.slug))
  return BOOST.every((s) => ativos.has(s))
})

// --- Explorar (Modrinth) -----------------------------------------------------
const resultados = ref<ResultadoBusca[]>([])
const total = ref(0)
const buscando = ref(false)
const erroBusca = ref('')
let pedido = 0

async function pesquisar(mais = false) {
  if (!noApp.value || semShaders.value) return
  const meu = ++pedido
  buscando.value = true
  erroBusca.value = ''
  try {
    // Sem termo, mostra os mais baixados.
    const o: Ordem = termo.value.trim() || ordem.value !== 'relevance' ? ordem.value : 'downloads'
    const offset = mais ? resultados.value.length : 0
    const p = tipo.value ? await buscar(instancia.value, tipo.value, termo.value, o, offset) : await buscarModpacks(termo.value, o, offset)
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
  resultados.value = []
  total.value = 0
  void carregarInstalados()
  void pesquisar()
})
watch(ordem, () => void pesquisar())

onMounted(async () => {
  noApp.value = noTauri()
  if (!rota.query.instancia && jogo.value.instancia) instancia.value = jogo.value.instancia
  await carregarInstancias().catch(() => {})
  if (!lista.value.some((i) => i.id === instancia.value)) instancia.value = lista.value[0]!.id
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
      avisar(`${nova.nome} instalado como instância nova (${nova.versao} ${rotuloLoader(nova.loader)}). Jogue pela tela Instâncias.`)
      return
    }
    const feitos = await instalar(instancia.value, tipo.value, r.projeto)
    const extras = feitos.filter((t) => t !== r.titulo)
    avisar(`${r.titulo} instalado${extras.length ? `, com ${extras.join(', ')}` : ''}.`)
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
async function alternarBoost() {
  boostOcupado.value = true
  erroAcao.value = ''
  const ligar = !boostLigado.value
  try {
    await boost(instancia.value, ligar)
    avisar(ligar ? 'Boost ligado. Vale a partir da próxima vez que o jogo abrir.' : 'Boost desligado. Os mods ficam guardados para religar sem baixar de novo.')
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
    avisar(`${i.nome} removido.`)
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
        avisar(copiados.length === 1 ? `${copiados[0]} adicionado.` : `${copiados.length} arquivos adicionados.`)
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
</script>

<template>
  <Cabecalho titulo="Mods e conteúdo" sub="Mods, resource packs, shaders e modpacks do Modrinth, com as dependências." />

  <div class="abas" role="tablist" aria-label="Tipo de conteúdo">
    <button
      v-for="a in ABAS" :id="`aba-${a.tipo}`" :key="a.tipo" type="button" role="tab" class="aba"
      :aria-selected="aba === a.tipo" aria-controls="painel-conteudo" @click="aba = a.tipo"
    >
      {{ a.rotulo }}
    </button>
  </div>

  <div id="painel-conteudo" role="tabpanel" :aria-labelledby="`aba-${aba}`" class="painel">
    <div class="barra">
      <label class="busca">
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5" /></svg>
        <span class="so-leitor">Buscar no Modrinth</span>
        <input v-model="termo" type="search" :placeholder="aba === 'modpack' ? 'Buscar modpacks no Modrinth' : 'Buscar no Modrinth'" :disabled="semShaders">
      </label>
      <label v-if="aba !== 'modpack'" class="campo">Instalar em
        <select v-model="instancia">
          <option v-for="i in lista" :key="i.id" :value="i.id">{{ rotuloInstancia(i) }}</option>
        </select>
      </label>
    </div>

    <p v-if="!noApp" class="cartao aviso apagado">Abra pelo app (pnpm app:dev) para buscar e instalar conteúdo.</p>

    <section v-else-if="bloqueio" class="cartao aviso">
      <img src="/mascote-cabeca.svg" alt="" width="56" height="64">
      <div>
        <p class="forte">{{ bloqueio.titulo }}</p>
        <p class="apagado">{{ bloqueio.texto }}</p>
      </div>
      <NuxtLink to="/instancias" class="botao-2">Ir para Instâncias</NuxtLink>
    </section>

    <template v-else>
      <section v-if="aba === 'mod' && atual.loader === 'fabric'" class="boost">
        <div class="texto">
          <span class="titulo-boost">{{ boostLigado ? 'Boost de desempenho ligado' : 'Boost de desempenho' }}</span>
          <span class="apagado">Deixa o jogo mais leve sem mudar o visual: Sodium, Lithium, FerriteCore, ImmediatelyFast, EntityCulling, BadOptimizations e Dynamic FPS (o FPS cai com a janela minimizada). Também ajusta a memória do Java e duas opções quase invisíveis: distância de simulação 8 e mistura de biomas 1.</span>
        </div>
        <label class="interruptor">
          <input type="checkbox" :checked="boostLigado" :disabled="boostOcupado" @change="alternarBoost()">
          {{ boostOcupado ? (boostLigado ? 'Desligando…' : 'Instalando…') : 'Boost' }}
        </label>
      </section>

      <p v-if="aba === 'modpack'" class="nota apagado">Instalar um modpack cria uma instância nova, só dele. Por enquanto, só modpacks de Fabric.</p>
      <div v-if="aba !== 'modpack'" class="modos">
        <div class="segmento" role="group" aria-label="Mostrar">
          <button type="button" :aria-pressed="modo === 'explorar'" @click="modo = 'explorar'">Explorar</button>
          <button type="button" :aria-pressed="modo === 'instalados'" @click="modo = 'instalados'">Instalados ({{ instalados.length }})</button>
        </div>
        <label v-if="modo === 'explorar'" class="campo linha">Ordenar
          <select v-model="ordem">
            <option value="relevance">Relevância</option>
            <option value="downloads">Mais baixados</option>
            <option value="updated">Atualizados</option>
          </select>
        </label>
        <button v-else type="button" class="botao-2" @click="abrirPasta(instancia, tipo!)">Abrir a pasta</button>
      </div>

      <p v-if="jogoAberto" class="nota apagado">O jogo está aberto nesta instância: as mudanças valem na próxima vez que ele abrir.</p>
      <p v-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
      <p v-if="erroAcao" class="nota erro" role="alert">{{ erroAcao }}</p>

      <p v-if="progressoPack && progressoPack.total" class="nota apagado" role="status">Baixando o modpack: {{ progressoPack.feitos }} de {{ progressoPack.total }} arquivos…</p>
      <section v-if="modo === 'explorar' || aba === 'modpack'" class="cartao lista" :aria-busy="buscando">
        <div class="fonte">Fonte: Modrinth · {{ aba === 'modpack' ? 'modpacks de Fabric' : `compatível com ${atual.versao} ${atual.loaderRotulo}` }}{{ total ? ` · ${total.toLocaleString('pt-BR')} resultados` : '' }}</div>
        <p v-if="erroBusca" class="linha-vazia erro" role="alert">Não deu para buscar no Modrinth: {{ erroBusca }}</p>
        <p v-else-if="!buscando && !resultados.length" class="linha-vazia apagado">Nada encontrado{{ termo ? ` para "${termo}"` : '' }}.</p>
        <div v-for="r in resultados" :key="r.projeto" class="item">
          <img v-if="r.icone" class="icone" :src="r.icone" alt="" width="48" height="48" loading="lazy">
          <div v-else class="icone letra" aria-hidden="true">{{ inicial(r.titulo) }}</div>
          <div class="info">
            <div class="nome-linha">
              <span class="nome">{{ r.titulo }}</span>
              <span v-if="categoriaPrincipal(r.categorias)" class="chip">{{ categoria(categoriaPrincipal(r.categorias)!) }}</span>
              <span class="apagado meta">por {{ r.autor }} · {{ downloads(r.downloads) }} downloads</span>
            </div>
            <span class="apagado desc">{{ r.descricao }}</span>
          </div>
          <span v-if="tipo && projetosInstalados.has(r.projeto)" class="instalado">
            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10" /></svg>Instalado
          </span>
          <button v-else type="button" class="instalar" :disabled="instalando.has(r.projeto)" :aria-label="`Instalar ${r.titulo}`" @click="instalarItem(r)">
            <svg v-if="!instalando.has(r.projeto)" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11m0 0l-4-4m4 4l4-4M5 20h14" /></svg>
            <span v-else class="girando" aria-hidden="true" />
            {{ instalando.has(r.projeto) ? 'Instalando' : aba === 'modpack' ? 'Criar instância' : 'Instalar' }}
          </button>
        </div>
        <div v-if="buscando && !resultados.length" class="item" aria-hidden="true">
          <div class="icone letra" /><div class="info"><span class="esqueleto" /><span class="esqueleto curto" /></div>
        </div>
        <div v-if="resultados.length && resultados.length < total" class="mais">
          <button type="button" class="botao-2" :disabled="buscando" @click="pesquisar(true)">{{ buscando ? 'Carregando…' : 'Carregar mais' }}</button>
        </div>
      </section>

      <section v-else-if="aba !== 'modpack'" class="cartao lista">
        <div class="fonte">Arraste arquivos {{ extensao }} para esta janela para adicionar.</div>
        <p v-if="erroLista" class="linha-vazia erro" role="alert">{{ erroLista }}</p>
        <p v-else-if="!instalados.length" class="linha-vazia apagado">Nada instalado aqui ainda. Use Explorar ou arraste um arquivo {{ extensao }}.</p>
        <div v-for="i in instalados" :key="i.arquivo" class="item" :class="{ desligado: !i.ativo }">
          <img v-if="i.origem?.icone" class="icone" :src="i.origem.icone" alt="" width="48" height="48" loading="lazy">
          <img v-else-if="i.protegido" class="icone gato" src="/mascote-cabeca.svg" alt="" width="48" height="48">
          <div v-else class="icone letra" aria-hidden="true">{{ inicial(i.nome) }}</div>
          <div class="info">
            <div class="nome-linha">
              <span class="nome">{{ i.nome }}</span>
              <span v-if="i.versao" class="chip">{{ i.versao }}</span>
              <span v-if="i.protegido" class="chip">Incluso no launcher</span>
            </div>
            <span class="apagado desc">{{ i.protegido ? 'Menus, HUD e cosméticos do Ligeirinho. Fica sempre ligado.' : i.arquivo }}</span>
          </div>
          <template v-if="!i.protegido">
            <label class="interruptor">
              <input type="checkbox" :checked="i.ativo" @change="alternarItem(i)">
              <span>{{ i.ativo ? 'Ligado' : 'Desligado' }}</span>
            </label>
            <button type="button" class="botao-2 remover" :aria-label="`Remover ${i.nome}`" @click="confirmar = i">Remover</button>
          </template>
        </div>
      </section>
    </template>
  </div>

  <div v-if="arrastando" class="soltar" aria-hidden="true">
    <div>
      <p class="titulo">Solte para adicionar</p>
      <p class="apagado">em {{ ABAS.find((a) => a.tipo === aba)?.rotulo }} · {{ rotuloInstancia(atual) }}</p>
    </div>
  </div>

  <dialog ref="modal" class="modal" aria-labelledby="titulo-remover" @close="confirmar = null">
    <template v-if="confirmar">
      <h2 id="titulo-remover" class="titulo">Remover {{ confirmar.nome }}?</h2>
      <p class="apagado">O arquivo {{ confirmar.arquivo }} sai da pasta da instância. Para usar de novo, é preciso instalar outra vez.</p>
      <div class="botoes">
        <button type="button" class="botao-2" @click="confirmar = null">Cancelar</button>
        <button type="button" class="botao" @click="removerConfirmado()">Remover</button>
      </div>
    </template>
  </dialog>
</template>

<style scoped>
.abas { display: flex; gap: 4px; border-bottom: 1px solid var(--borda); flex-wrap: wrap; }
.aba { background: transparent; border: 0; border-bottom: 3px solid transparent; color: var(--apagado); padding: 12px 16px; min-height: 44px; font-size: 15px; }
.aba:hover { color: var(--texto); }
.aba[aria-selected='true'] { color: var(--texto); border-bottom-color: var(--roxo); font-weight: 600; }
.painel { display: flex; flex-direction: column; gap: 16px; }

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

.boost { background: var(--superficie-2); border: 1px solid #3a2a66; padding: 16px 20px; display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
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
