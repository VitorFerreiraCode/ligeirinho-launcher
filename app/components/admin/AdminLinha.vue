<script setup lang="ts">
// Gráfico de linha em SVG: um ponto por dia. Passar o mouse no dia mostra o valor.
const props = defineProps<{ pontos: { dia: string; total: number }[]; rotulo: string }>()

const L = 600
const A = 160
const maximo = computed(() => Math.max(1, ...props.pontos.map((p) => p.total)))
const passo = computed(() => L / Math.max(1, props.pontos.length - 1))
const y = (total: number) => A - (total / maximo.value) * (A - 8)
const linha = computed(() => props.pontos.map((p, i) => `${(i * passo.value).toFixed(1)},${y(p.total).toFixed(1)}`).join(' '))
const dia = (d: string) => d.split('-').reverse().slice(0, 2).join('/')
const resumo = computed(() => {
  const ultimo = props.pontos.at(-1)
  return ultimo ? t('{rotulo}. Maior valor: {max}. Último dia: {n}.', { rotulo: props.rotulo, max: Math.max(...props.pontos.map((p) => p.total)), n: ultimo.total }) : props.rotulo
})
</script>

<template>
  <figure class="linha">
    <div class="area">
      <span class="escala" aria-hidden="true">{{ maximo }}</span>
      <svg :viewBox="`0 0 ${L} ${A}`" preserveAspectRatio="none" role="img" :aria-label="resumo">
        <path class="guia" :d="`M0 8H${L}M0 ${A / 2 + 4}H${L}M0 ${A}H${L}`" />
        <polygon class="fundo" :points="`0,${A} ${linha} ${L},${A}`" />
        <polyline class="traco" :points="linha" />
        <rect v-for="(p, i) in pontos" :key="p.dia" class="alvo" :x="(i - 0.5) * passo" y="0" :width="passo" :height="A"><title>{{ dia(p.dia) }}: {{ p.total }}</title></rect>
      </svg>
    </div>
    <figcaption v-if="pontos.length" class="apagado" aria-hidden="true"><span>{{ dia(pontos[0]!.dia) }}</span><span>{{ dia(pontos.at(-1)!.dia) }}</span></figcaption>
  </figure>
</template>

<style scoped>
.linha { margin: 0; }
.area { position: relative; }
svg { display: block; width: 100%; height: 180px; }
.guia { stroke: var(--borda); stroke-width: 1; fill: none; vector-effect: non-scaling-stroke; }
.fundo { fill: var(--roxo); opacity: 0.16; }
.traco { fill: none; stroke: var(--lilas); stroke-width: 2; stroke-linejoin: round; vector-effect: non-scaling-stroke; }
.alvo { fill: transparent; }
.alvo:hover { fill: var(--lilas); fill-opacity: 0.14; }
.escala { position: absolute; top: 12px; left: 4px; font-size: 12px; color: var(--apagado); font-variant-numeric: tabular-nums; pointer-events: none; }
figcaption { display: flex; justify-content: space-between; margin-top: 6px; font-size: 12px; font-variant-numeric: tabular-nums; }
</style>
