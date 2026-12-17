<script setup lang="ts">
// Painel de admin (só com sessão). Dev vê só Testes; só a aba aberta é montada e busca dados. A aba fica em ?aba= na URL.
import { carregarAdmin, NOMES_NIVEL, useAdmin } from '~/composables/useAdmin'
import { noTauri } from '~/composables/useNucleo'

const ABAS = [
  { id: 'inicio', rotulo: _t('Início') },
  { id: 'testes', rotulo: _t('Testes') },
  { id: 'keys', rotulo: _t('Keys') },
  { id: 'bugs', rotulo: _t('Bugs') },
  { id: 'online', rotulo: _t('Online') },
  { id: 'discord', rotulo: _t('Discord') },
  { id: 'configuracoes', rotulo: _t('Configurações') },
] as const
type Aba = (typeof ABAS)[number]['id']

const admin = useAdmin()
const rota = useRoute()
const abas = computed(() => ABAS.filter((a) => a.id === 'testes' || (admin.value && admin.value.nivel !== 'dev')))
const aba = computed<Aba>(() => abas.value.find((a) => a.id === rota.query.aba)?.id ?? abas.value[0]!.id)
const irPara = (id: Aba) => navigateTo({ query: { aba: id } }, { replace: true })

const sair = () => navigateTo('/configuracoes?secao=admin', { replace: true })
onMounted(async () => {
  if (!noTauri()) return
  if (!admin.value) await carregarAdmin().catch(() => {})
  if (!admin.value) void sair()
})
// Sessão recusada com o painel aberto: Configurações mostra o motivo.
watch(admin, (a) => {
  if (!a && noTauri()) void sair()
})

function tecla(e: KeyboardEvent) {
  const passo = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
  if (!passo) return
  e.preventDefault()
  const lista = abas.value
  const i = (lista.findIndex((a) => a.id === aba.value) + passo + lista.length) % lista.length
  void irPara(lista[i]!.id)
  document.getElementById(`aba-${lista[i]!.id}`)?.focus()
}
</script>

<template>
  <Cabecalho :titulo="t('Admin')" :sub="admin ? t('Você entrou como {nome} ({nivel}).', { nome: admin.nome, nivel: t(NOMES_NIVEL[admin.nivel]) }) : undefined" />
  <p v-if="!noTauri()" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para usar o painel de admin.') }}</p>

  <div v-else-if="admin" class="painel-admin">
    <div class="abas" role="tablist" :aria-label="t('Seções do painel')" @keydown="tecla">
      <button
        v-for="a in abas" :id="`aba-${a.id}`" :key="a.id" type="button" role="tab" aria-controls="painel-aba"
        :aria-selected="aba === a.id" :tabindex="aba === a.id ? 0 : -1" @click="irPara(a.id)"
      >
        {{ t(a.rotulo) }}
      </button>
    </div>
    <div id="painel-aba" class="aba" role="tabpanel" :aria-labelledby="`aba-${aba}`">
      <AdminInicio v-if="aba === 'inicio'" />
      <AdminTestes v-else-if="aba === 'testes'" />
      <AdminKeys v-else-if="aba === 'keys'" />
      <AdminBugs v-else-if="aba === 'bugs'" />
      <AdminOnline v-else-if="aba === 'online'" />
      <AdminVersaoMinima v-else-if="aba === 'configuracoes'" />
      <AdminDiscord v-else />
    </div>
  </div>
</template>

<style>
/* Partes comuns às abas (sem scoped: os componentes ficam dentro de .painel-admin). */
.painel-admin { max-width: 1080px; }
.painel-admin .abas { display: flex; gap: 4px; margin-bottom: 20px; border-bottom: 1px solid var(--borda); }
.painel-admin .abas button { min-height: 44px; padding: 0 18px; background: none; border: 0; border-bottom: 3px solid transparent; margin-bottom: -1px; color: var(--apagado); font-weight: 600; }
.painel-admin .abas button:hover { color: var(--texto); }
.painel-admin .abas button[aria-selected='true'] { color: var(--texto); border-bottom-color: var(--roxo); }
.painel-admin .aba { display: flex; flex-direction: column; gap: 20px; }
.painel-admin .bloco { padding: 24px; display: flex; flex-direction: column; gap: 16px; min-width: 0; }
.painel-admin .bloco h2 { margin: 0; font-size: 18px; font-weight: 800; }
.painel-admin p { margin: 0; }
.painel-admin small { font-size: 13px; }
.painel-admin .topo { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.painel-admin .form { display: flex; flex-direction: column; gap: 14px; }
.painel-admin .campo-form { display: flex; flex-direction: column; gap: 6px; }
.painel-admin .texto { width: 100%; min-height: 44px; padding: 10px 12px; background: var(--fundo); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; }
.painel-admin .texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.painel-admin .ok { color: #86efac; }
/* O detalhe técnico do erro vem na linha de baixo. */
.painel-admin .erro { color: #fca5a5; white-space: pre-line; overflow-wrap: anywhere; }
.painel-admin .atencao { color: #fcd34d; }
.painel-admin .key { display: block; padding: 14px; background: var(--fundo); border: 1px solid var(--borda-forte); color: var(--lilas-claro); font-size: 16px; overflow-wrap: anywhere; user-select: all; }
.painel-admin .perigo { color: #fca5a5; }
.painel-admin .perigo:not(:disabled):hover { border-color: #f87171; color: #fca5a5; }
.painel-admin .botao-2:disabled { opacity: 0.5; cursor: default; }
.painel-admin .etiqueta { display: inline-block; padding: 3px 9px; background: var(--superficie-2); color: var(--apagado); font-size: 12px; font-weight: 700; white-space: nowrap; }
.painel-admin .etiqueta.bom { background: rgb(74 222 128 / 0.14); color: #86efac; }
.painel-admin .etiqueta.ruim { background: rgb(248 113 113 / 0.14); color: #fca5a5; }
.painel-admin .etiqueta.espera { background: rgb(167 139 250 / 0.16); color: var(--lilas-claro); }
.painel-admin .rolagem { overflow-x: auto; }
.painel-admin table { width: 100%; border-collapse: collapse; font-size: 14px; }
.painel-admin th { padding: 8px 12px; text-align: left; color: var(--apagado); font-weight: 600; font-size: 13px; white-space: nowrap; }
.painel-admin td { padding: 10px 12px; border-top: 1px solid var(--borda); font-variant-numeric: tabular-nums; }
.painel-admin th:first-child, .painel-admin td:first-child { padding-left: 0; }
.painel-admin td.fim { padding-right: 0; text-align: right; }
.painel-admin .so-leitor { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
