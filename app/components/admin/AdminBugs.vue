<script setup lang="ts">
// Bugs relatados pelos jogadores: filtro, print, log, status e "Marcar como útil".
import { invoke } from '@tauri-apps/api/core'
import { chamarAdmin, quandoAdmin, useAcaoAdmin, useCargaAdmin, type BugAdmin, type Detalhes } from '~/composables/useAdmin'

const STATUS = [
  { valor: 'novo', rotulo: _t('Novo'), plural: _t('Novos'), classe: 'espera' },
  { valor: 'confirmado', rotulo: _t('Confirmado'), plural: _t('Confirmados'), classe: 'ruim' },
  { valor: 'resolvido', rotulo: _t('Resolvido'), plural: _t('Resolvidos'), classe: 'bom' },
]
const statusDe = (s: string) => STATUS.find((x) => x.valor === s)
const opcoesStatus = computed(() => STATUS.map((x) => ({ valor: x.valor, rotulo: t(x.rotulo) })))
const opcoesFiltro = computed(() => [{ valor: '', rotulo: t('Todos') }, ...STATUS.map((x) => ({ valor: x.valor, rotulo: t(x.plural) }))])

const filtro = ref('novo')
const bugs = useCargaAdmin(() => chamarAdmin<BugAdmin[]>('admin_bugs', { status: filtro.value }))
onMounted(() => void bugs.carregar())
watch(filtro, () => {
  aviso.value = ''
  bugs.limpar()
  void bugs.carregar()
})

const aviso = ref('')
const { ocupado, erro, agir } = useAcaoAdmin()
const mudar = (b: BugAdmin, status?: string) => agir(async () => {
  if (!status || status === b.status) return
  aviso.value = ''
  await chamarAdmin('admin_mudar_bug', { id: b.id, status })
  aviso.value = t('"{titulo}" mudou para {status}.', { titulo: b.titulo, status: t(statusDe(status)!.rotulo) })
  await bugs.carregar()
})
const marcarUtil = (b: BugAdmin) => agir(async () => {
  aviso.value = ''
  await chamarAdmin('admin_bug_util', { id: b.id })
  aviso.value = t('"{titulo}" marcado como útil.', { titulo: b.titulo })
  await bugs.carregar()
})

const ONDE: Record<string, string> = { launcher: _t('No launcher'), jogo: _t('No jogo') }
const NOMES: Record<string, string> = {
  launcher: 'Launcher', versaoLauncher: 'Launcher', mod: 'Mod', versaoMod: 'Mod', minecraft: 'Minecraft', versaoMinecraft: 'Minecraft',
}
function detalhes(d: Detalhes) {
  if (!d || typeof d === 'string') return d ?? ''
  return Object.entries(d).filter(([, v]) => v).map(([k, v]) => (NOMES[k] ? `${NOMES[k]} ${v}` : String(v))).join(' · ')
}
const rodape = (b: BugAdmin) => [ONDE[b.onde] ? t(ONDE[b.onde]!) : b.onde, detalhes(b.versoes), detalhes(b.sistema)].filter(Boolean).join(' · ')
const autor = (b: BugAdmin) => b.conta?.nome || t('Jogador sem nome')

const print = ref<BugAdmin | null>(null)
/** Prints que não carregaram: sobra o link para o navegador. */
const semMiniatura = reactive(new Set<string>())
const erroLink = ref('')
async function abrirLink(url: string) {
  erroLink.value = ''
  await invoke('conteudo_abrir_link', { url }).catch((e) => (erroLink.value = String(e)))
}
</script>

<template>
  <section class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Bugs relatados') }}</h2>
      <div class="filtros">
        <Seletor v-model="filtro" :rotulo="t('Filtrar por status')" :opcoes="opcoesFiltro" />
        <button type="button" class="botao-2" :disabled="bugs.carregando.value" @click="bugs.carregar">{{ bugs.carregando.value ? t('Atualizando…') : t('Atualizar') }}</button>
      </div>
    </header>
    <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>
    <p v-if="erro || erroLink" class="erro" role="alert">{{ erro || erroLink }}</p>
    <AdminEstado
      :carregando="bugs.carregando.value" :erro="bugs.erro.value" :tem="!!bugs.dados.value?.length"
      :vazio="filtro ? t('Nenhum bug com este status.') : t('Nenhum bug relatado ainda.')" @tentar="bugs.carregar"
    >
      <ul class="bugs">
        <li v-for="b in bugs.dados.value" :key="b.id">
          <button v-if="b.printUrl && !semMiniatura.has(b.printUrl)" type="button" class="miniatura" :aria-label="t('Ampliar o print de {nome}', { nome: autor(b) })" @click="print = b">
            <img :src="b.printUrl" alt="" loading="lazy" referrerpolicy="no-referrer" @error="semMiniatura.add(b.printUrl)">
          </button>
          <div class="corpo">
            <div class="quem">
              <h3>{{ b.titulo }}</h3>
              <span class="etiqueta" :class="statusDe(b.status)?.classe">{{ statusDe(b.status) ? t(statusDe(b.status)!.rotulo) : b.status }}</span>
              <span v-if="b.util" class="etiqueta bom">{{ t('Útil') }}</span>
            </div>
            <small class="apagado">{{ autor(b) }}<template v-if="b.conta?.discordId"> · Discord {{ b.conta.discordId }}</template> · {{ quandoAdmin(b.em) }}</small>
            <p v-if="b.descricao" class="descricao">{{ b.descricao }}</p>
            <small v-if="rodape(b)" class="apagado">{{ rodape(b) }}</small>
            <div v-if="b.logUrl || (b.printUrl && semMiniatura.has(b.printUrl))" class="links">
              <button v-if="b.printUrl && semMiniatura.has(b.printUrl)" type="button" class="link" @click="abrirLink(b.printUrl)">{{ t('Abrir print no navegador') }}</button>
              <button v-if="b.logUrl" type="button" class="link" @click="abrirLink(b.logUrl)">{{ t('Abrir log') }}</button>
            </div>
          </div>
          <div class="acoes">
            <Seletor :model-value="b.status" :rotulo="t('Status de {titulo}', { titulo: b.titulo })" :opcoes="opcoesStatus" :vazio="b.status" :desativado="ocupado" @update:model-value="mudar(b, $event)" />
            <button v-if="!b.util" type="button" class="botao-2" :disabled="ocupado" :aria-label="t('Marcar como útil: {titulo}', { titulo: b.titulo })" @click="marcarUtil(b)">{{ t('Marcar como útil') }}</button>
          </div>
        </li>
      </ul>
    </AdminEstado>
  </section>

  <Modal :aberto="!!print" :titulo="t('Print de {nome}', { nome: print ? autor(print) : '' })" class="modal-print" largo @fechar="print = null">
    <img v-if="print?.printUrl" class="print" :src="print.printUrl" :alt="t('Print enviado por {nome}', { nome: autor(print) })" referrerpolicy="no-referrer">
    <template #botoes>
      <button type="button" class="botao-2" @click="print?.printUrl && abrirLink(print.printUrl)">{{ t('Abrir no navegador') }}</button>
      <button type="button" class="botao" @click="print = null">{{ t('Fechar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.filtros { display: flex; gap: 12px; flex-wrap: wrap; }
/* O mínimo deixa espaço para a lista de status da última linha. */
.bugs { list-style: none; margin: 0; padding: 0 0 72px; }
.bugs > li { display: flex; gap: 16px; padding: 18px 0; border-top: 1px solid var(--borda); }
.miniatura { flex: none; width: 144px; height: 81px; padding: 0; background: var(--superficie-2); border: 1px solid var(--borda-forte); overflow: hidden; cursor: zoom-in; }
.miniatura:hover { border-color: var(--lilas); }
.miniatura img { display: block; width: 100%; height: 100%; object-fit: cover; }
.corpo { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px; overflow-wrap: anywhere; }
.quem { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
h3 { margin: 0; font-size: 16px; font-weight: 700; }
.descricao { white-space: pre-line; line-height: 1.5; max-width: 70ch; }
.links { display: flex; gap: 16px; flex-wrap: wrap; }
.link { padding: 0; background: none; border: 0; color: var(--lilas-claro); font-size: 13px; text-align: left; text-decoration: underline; text-underline-offset: 3px; }
.link:hover { color: var(--claro); }
.acoes { flex: none; width: 200px; display: flex; flex-direction: column; gap: 8px; }
.modal-print.modal-print { width: min(1100px, calc(100vw - 48px)); }
.print { display: block; max-width: 100%; max-height: calc(100vh - 240px); margin: 0 auto; object-fit: contain; }
</style>
