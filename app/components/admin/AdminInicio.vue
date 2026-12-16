<script setup lang="ts">
// Início: números do período (7, 30 ou 90 dias) em cartões e gráficos.
import { chamarAdmin, tipoKey, useCargaAdmin, type Metricas } from '~/composables/useAdmin'

const PERIODOS = [7, 30, 90]
const dias = ref(7)
// O período vai junto dos dados: ao trocar, os gráficos antigos ficam inteiros até a resposta chegar.
const carga = useCargaAdmin(async () => {
  const periodo = dias.value
  return { periodo, m: await chamarAdmin<Metricas>('admin_metricas', { dias: periodo }) }
})
onMounted(() => void carga.carregar())
watch(dias, () => void carga.carregar())

const m = computed(() => carga.dados.value?.m)
const soma = (lista: { total: number }[]) => lista.reduce((s, x) => s + x.total, 0)

/** Um ponto por dia, até hoje: dia sem ninguém não vem da API e vale zero. */
const jogadores = computed(() => {
  if (!carga.dados.value) return []
  const totais = new Map(carga.dados.value.m.jogadoresPorDia.map((d) => [d.dia.slice(0, 10), d.total]))
  // sv-SE escreve AAAA-MM-DD. A API pode já ter virado o dia.
  const fim = [...totais.keys(), new Date().toLocaleDateString('sv-SE')].sort().at(-1)!
  return Array.from({ length: carga.dados.value.periodo }, (_, i, n = carga.dados.value!.periodo) => {
    const dia = new Date(Date.parse(`${fim}T00:00:00Z`) - (n - 1 - i) * 86_400_000).toISOString().slice(0, 10)
    return { dia, total: totais.get(dia) ?? 0 }
  })
})
const versoes = computed(() => m.value?.versoes.map((v) => ({ nome: v.versao || t('Desconhecida'), total: v.contas })) ?? [])
const crashes = computed(() => m.value?.crashesPorVersao.map((v) => ({ nome: v.versao || t('Desconhecida'), total: v.total })) ?? [])
const keys = computed(() => {
  const porTipo = new Map<string, number>()
  for (const k of m.value?.keysAtivadas ?? []) porTipo.set(k.tipo, (porTipo.get(k.tipo) ?? 0) + k.total)
  return [...porTipo].map(([tipo, total]) => ({ nome: t(tipoKey(tipo)?.nome ?? tipo), total }))
})
const cartoes = computed(() => (m.value
  ? [
      { nome: t('Jogadores hoje'), valor: jogadores.value.at(-1)?.total ?? 0 },
      { nome: t('Versões em uso'), valor: versoes.value.length },
      { nome: t('Crashes'), valor: soma(crashes.value) },
      { nome: t('Keys ativadas'), valor: soma(keys.value) },
      { nome: t('Bugs novos'), valor: m.value.bugs.novos, detalhe: t('{a} confirmados, {b} resolvidos', { a: m.value.bugs.confirmados, b: m.value.bugs.resolvidos }) },
      { nome: t('Relatos úteis'), valor: m.value.relatos.uteis, detalhe: t('de {n} relatos', { n: m.value.relatos.total }) },
    ]
  : []))
</script>

<template>
  <header class="topo">
    <div class="periodos" role="group" :aria-label="t('Período')">
      <button v-for="d in PERIODOS" :key="d" type="button" :aria-pressed="dias === d" @click="dias = d">{{ t('{n} dias', { n: d }) }}</button>
    </div>
    <button type="button" class="botao-2" :disabled="carga.carregando.value" @click="carga.carregar">{{ carga.carregando.value ? t('Atualizando…') : t('Atualizar') }}</button>
  </header>
  <AdminEstado :carregando="carga.carregando.value" :erro="carga.erro.value" :tem="!!m" :vazio="t('Sem números ainda.')" @tentar="carga.carregar">
    <dl class="cartoes" :aria-busy="carga.carregando.value">
      <div v-for="c in cartoes" :key="c.nome" class="cartao">
        <dt>{{ c.nome }}</dt>
        <dd>{{ c.valor }}<small v-if="c.detalhe" class="apagado">{{ c.detalhe }}</small></dd>
      </div>
    </dl>
    <section class="cartao bloco">
      <h2>{{ t('Jogadores por dia') }}</h2>
      <AdminLinha :pontos="jogadores" :rotulo="t('Jogadores por dia')" />
    </section>
    <div class="graficos">
      <section class="cartao bloco"><h2>{{ t('Contas por versão') }}</h2><AdminBarras :itens="versoes" :vazio="t('Nenhuma versão em uso no período.')" /></section>
      <section class="cartao bloco"><h2>{{ t('Crashes por versão') }}</h2><AdminBarras :itens="crashes" :vazio="t('Nenhum crash no período.')" ruim /></section>
      <section class="cartao bloco"><h2>{{ t('Keys ativadas por tipo') }}</h2><AdminBarras :itens="keys" :vazio="t('Nenhuma key ativada no período.')" /></section>
    </div>
  </AdminEstado>
</template>

<style scoped>
.periodos { display: flex; border: 1px solid var(--borda-forte); }
.periodos button { min-height: 44px; padding: 0 16px; background: none; border: 0; color: var(--apagado); font-weight: 600; }
.periodos button:hover { color: var(--texto); }
.periodos button[aria-pressed='true'] { background: var(--roxo); color: #fff; }
.cartoes { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 14px; margin: 0; }
.cartoes > div { padding: 18px; }
dt { color: var(--apagado); font-size: 14px; }
dd { margin: 8px 0 0; font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 32px; line-height: 1; font-variant-numeric: tabular-nums; }
dd small { display: block; margin-top: 8px; font-family: var(--corpo, inherit); font-style: normal; font-weight: 400; line-height: 1.3; }
.graficos { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 20px; align-items: start; }
</style>
