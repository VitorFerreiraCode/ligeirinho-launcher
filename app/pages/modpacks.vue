<script setup lang="ts">
import { QUANTIDADES, type Quantidade, type Ordem, type ResultadoBusca, categoria, categoriaPrincipal, downloads } from '~/composables/useConteudo'
import { buscarModpacks, carregarInstancias, escolherModpack, importarModpack, instalarModpack, rotuloLoader } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'

const noApp = ref(false)
const termo = ref('')
const ordem = ref<Ordem>('relevance')
const quantidade = ref<string>((() => {
  const q = Number(globalThis.localStorage?.getItem('ligeirinho.quantidade'))
  return String((QUANTIDADES as readonly number[]).includes(q) ? q : 25)
})())
const resultados = ref<ResultadoBusca[]>([])
const total = ref(0)
const buscando = ref(false)
const erroBusca = ref('')
const instalando = ref(new Set<string>())
const aviso = ref('')
const erroAcao = ref('')
const progresso = ref<{ feitos: number; total: number } | null>(null)
let pedido = 0

async function pesquisar(mais = false) {
  if (!noApp.value) return
  const meu = ++pedido
  buscando.value = true
  erroBusca.value = ''
  try {
    // Sem termo, mostra os mais baixados.
    const o: Ordem = termo.value.trim() || ordem.value !== 'relevance' ? ordem.value : 'downloads'
    const p = await buscarModpacks(termo.value, o, mais ? resultados.value.length : 0, Number(quantidade.value) as Quantidade)
    if (meu !== pedido) return
    resultados.value = mais ? [...resultados.value, ...p.itens] : p.itens
    total.value = p.total
  } catch (e) {
    if (meu === pedido) erroBusca.value = String(e)
  } finally {
    if (meu === pedido) buscando.value = false
  }
}

async function instalarItem(r: ResultadoBusca) {
  instalando.value = new Set([...instalando.value, r.projeto])
  aviso.value = ''
  erroAcao.value = ''
  progresso.value = null
  try {
    const nova = await instalarModpack(r.projeto)
    aviso.value = t('{nome} instalado como instância nova ({versao} {loader}). Jogue pela tela Instâncias.', { nome: nova.nome, versao: nova.versao, loader: rotuloLoader(nova.loader) })
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    const s = new Set(instalando.value)
    s.delete(r.projeto)
    instalando.value = s
    progresso.value = null
  }
}

/** Um .mrpack que o jogador já tem no computador (baixado do site do Modrinth ou de um amigo). */
const importando = ref(false)
async function importarArquivo() {
  const pack = await escolherModpack().catch(() => null)
  if (!pack) return
  importando.value = true
  aviso.value = ''
  erroAcao.value = ''
  progresso.value = null
  try {
    const nova = await importarModpack(pack)
    aviso.value = t('{nome} importado como instância nova ({versao} {loader}). Jogue pela tela Instâncias.', { nome: nova.nome, versao: nova.versao, loader: rotuloLoader(nova.loader) })
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    importando.value = false
    progresso.value = null
  }
}

let espera: ReturnType<typeof setTimeout> | undefined
watch(termo, () => {
  clearTimeout(espera)
  espera = setTimeout(() => void pesquisar(), 350)
})
watch(ordem, () => void pesquisar())
watch(quantidade, (q) => {
  globalThis.localStorage?.setItem('ligeirinho.quantidade', q)
  void pesquisar()
})

let pararProgresso: (() => void) | undefined
onMounted(async () => {
  noApp.value = noTauri()
  if (noApp.value) {
    const { listen } = await import('@tauri-apps/api/event')
    pararProgresso = await listen<{ feitos: number; total: number }>('modpack-progresso', ({ payload }) => (progresso.value = payload))
    await carregarInstancias().catch(() => {})
  }
  await pesquisar()
})
onBeforeUnmount(() => {
  clearTimeout(espera)
  pararProgresso?.()
})

const inicial = (s: string) => s.trim().charAt(0).toUpperCase() || '?'
</script>

<template>
  <Cabecalho :titulo="t('Modpacks')" :sub="t('Pacotes prontos do Modrinth. Cada um vira uma instância nova, só dele.')" />

  <div class="painel">
    <div class="barra">
      <label class="busca">
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5" /></svg>
        <span class="so-leitor">{{ t('Buscar modpacks no Modrinth') }}</span>
        <input v-model="termo" type="search" :placeholder="t('Buscar modpacks no Modrinth')">
      </label>
      <label class="campo linha">{{ t('Ordenar') }}
        <Seletor v-model="ordem" :opcoes="[{ valor: 'relevance', rotulo: t('Relevância') }, { valor: 'downloads', rotulo: t('Mais baixados') }, { valor: 'updated', rotulo: t('Atualizados') }]" />
      </label>
      <label class="campo linha">{{ t('Mostrar') }}
        <Seletor v-model="quantidade" :opcoes="QUANTIDADES.map((n) => ({ valor: String(n), rotulo: t('{n} por página', { n }) }))" />
      </label>
      <button v-if="noApp" type="button" class="botao-2 importar-arquivo" :disabled="importando" @click="importarArquivo">{{ importando ? t('Importando…') : t('Importar arquivo .mrpack') }}</button>
    </div>

    <p v-if="!noApp" class="cartao aviso apagado">{{ t('Abra pelo app (pnpm app:dev) para buscar e instalar conteúdo.') }}</p>

    <template v-else>
      <p class="nota apagado">{{ t('Instalar um modpack cria uma instância nova, só dele, com o loader e a versão que ele pede.') }} <NuxtLink to="/instancias" class="link">{{ t('Ver minhas instâncias') }}</NuxtLink></p>
      <p v-if="aviso" class="nota ok" role="status">{{ aviso }}</p>
      <p v-if="erroAcao" class="nota erro" role="alert">{{ erroAcao }}</p>
      <p v-if="progresso && progresso.total" class="nota apagado" role="status">{{ t('Baixando o modpack: {feitos} de {total} arquivos…', { feitos: progresso.feitos, total: progresso.total }) }}</p>

      <section class="cartao lista" :aria-busy="buscando">
        <div class="fonte">{{ t('Fonte: Modrinth') }} · {{ t('modpacks de Fabric, Quilt, Forge e NeoForge') }}<template v-if="total"> · {{ t('{n} resultados', { n: total.toLocaleString(localidade()) }) }}</template></div>
        <p v-if="erroBusca" class="linha-vazia erro" role="alert">{{ t('Não deu para buscar no Modrinth: {erro}', { erro: erroBusca }) }}</p>
        <p v-else-if="!buscando && !resultados.length" class="linha-vazia apagado">{{ termo ? t('Nada encontrado para "{termo}".', { termo }) : t('Nada encontrado.') }}</p>
        <div v-for="r in resultados" :key="r.projeto" class="item">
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
          <button type="button" class="instalar" :disabled="instalando.has(r.projeto)" :aria-label="t('Instalar {titulo}', { titulo: r.titulo })" @click="instalarItem(r)">
            <svg v-if="!instalando.has(r.projeto)" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11m0 0l-4-4m4 4l4-4M5 20h14" /></svg>
            <span v-else class="girando" aria-hidden="true" />
            {{ instalando.has(r.projeto) ? t('Instalando') : t('Criar instância') }}
          </button>
        </div>
        <div v-if="buscando && !resultados.length" class="item" aria-hidden="true">
          <div class="icone letra" /><div class="info"><span class="esqueleto" /><span class="esqueleto curto" /></div>
        </div>
        <div v-if="resultados.length && resultados.length < total" class="mais">
          <button type="button" class="botao-2" :disabled="buscando" @click="pesquisar(true)">{{ buscando ? t('Carregando…') : t('Carregar mais') }}</button>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.painel { display: flex; flex-direction: column; gap: 16px; }
.barra { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-end; }
.busca { flex: 1 1 320px; display: flex; align-items: center; gap: 10px; background: var(--superficie); border: 1px solid var(--borda); padding: 0 14px; min-height: 48px; color: var(--apagado); }
.busca:focus-within { border-color: var(--lilas); }
.busca input { flex: 1; background: transparent; border: 0; color: var(--texto); font: inherit; font-size: 15px; outline: none; min-width: 0; }
.so-leitor { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
.campo { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--apagado); }
.campo.linha { flex-direction: row; align-items: center; gap: 10px; font-size: 14px; }
.aviso { padding: 24px; margin: 0; }
.nota { margin: 0; font-size: 14px; }
.ok { color: var(--lilas-claro); }
.erro { color: #fca5a5; }
.link { color: var(--lilas-claro); text-decoration: underline; }
.link:hover { color: var(--texto); }
.lista { padding: 0; }
.fonte { padding: 14px 20px; font-size: 13px; color: var(--apagado); }
.linha-vazia { margin: 0; padding: 16px 20px; border-top: 1px solid #221d2e; }
.item { display: flex; align-items: center; gap: 16px; padding: 16px 20px; border-top: 1px solid #221d2e; }
.icone { width: 48px; height: 48px; flex: none; background: #241f36; object-fit: cover; }
.letra { display: flex; align-items: center; justify-content: center; font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 22px; color: var(--lilas-claro); }
.info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
.nome-linha { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
.nome { font-weight: 600; font-size: 16px; }
.chip { font-size: 12px; padding: 2px 8px; background: #221d2e; color: var(--lilas-claro); }
.meta { font-size: 12px; }
.desc { font-size: 14px; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; word-break: break-word; }
.instalar {
  display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 40px; min-width: 128px; padding: 0 16px;
  background: transparent; color: var(--lilas-claro); border: 1px solid #3a2a66; font-weight: 600; font-size: 14px; white-space: nowrap;
}
.instalar:hover:not(:disabled) { background: var(--roxo); border-color: var(--roxo); color: #fff; }
.instalar:disabled { color: var(--apagado); cursor: default; }
.girando { width: 14px; height: 14px; border: 2px solid var(--borda-forte); border-top-color: var(--lilas); border-radius: 50%; }
@media (prefers-reduced-motion: no-preference) { .girando { animation: girar 0.8s linear infinite; } }
@keyframes girar { to { transform: rotate(360deg); } }
.mais { padding: 16px 20px; border-top: 1px solid #221d2e; display: flex; justify-content: center; }
</style>
