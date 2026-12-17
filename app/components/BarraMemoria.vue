<script setup lang="ts">
// Memória do jogo numa barra de arrastar: marcas por GB, o recomendado marcado na barra,
// e "Automático" (null) como um botão. Arrastar passa para o manual.
const props = defineProps<{ totalMb: number; recomendadoMb: number }>()
const modelo = defineModel<number | null>({ required: true })

const MIN = 1024
const PASSO = 512
/** Deixa 2 GB para o sistema (como o núcleo), sem passar de 32 GB (mais que isso só atrapalha o coletor). */
const max = computed(() => Math.min(32768, Math.max(1536, Math.floor((props.totalMb - 2048) / PASSO) * PASSO)))
const valor = computed(() => modelo.value ?? props.recomendadoMb)
const automatico = computed(() => modelo.value == null)
const pos = (mb: number) => `${((Math.min(mb, max.value) - MIN) / (max.value - MIN)) * 100}%`
const marcas = computed(() => {
  const passo = max.value > 16384 ? 4096 : 2048
  const l: number[] = []
  for (let mb = passo; mb <= max.value; mb += passo) l.push(mb)
  return l
})
const gb = (mb: number) => `${(mb / 1024).toLocaleString(localidade(), { maximumFractionDigits: 1 })} GB`
/** Perto do total o PC começa a usar disco no lugar da memória. */
const muito = computed(() => valor.value > props.totalMb * 0.75)

function mover(e: Event) {
  modelo.value = Number((e.target as HTMLInputElement).value)
}
</script>

<template>
  <div class="memoria" :class="{ automatico }">
    <div class="topo">
      <strong class="numero">{{ gb(valor) }}</strong>
      <span v-if="automatico" class="apagado">{{ t('automático; cresce com os mods') }}</span>
      <button v-else type="button" class="link" @click="modelo = null">{{ t('Voltar para o automático') }}</button>
    </div>
    <div class="trilho-caixa">
      <input
        type="range" :min="MIN" :max="max" :step="PASSO" :value="valor" :aria-label="t('Memória do jogo')"
        :aria-valuetext="gb(valor)" :style="{ '--cheio': pos(valor) }" @input="mover"
      >
      <span class="recomendado" :style="{ left: pos(recomendadoMb) }" :title="t('Recomendado: {gb}', { gb: gb(recomendadoMb) })" aria-hidden="true" />
    </div>
    <div class="marcas" aria-hidden="true">
      <span v-for="m in marcas" :key="m" :style="{ left: pos(m) }">{{ gb(m) }}</span>
    </div>
    <p v-if="muito" class="alerta">{{ t('Quase toda a memória do PC: o sistema pode ficar lento. Deixe pelo menos um quarto livre.') }}</p>
  </div>
</template>

<style scoped>
.memoria { display: flex; flex-direction: column; gap: 10px; }
.topo { display: flex; align-items: baseline; gap: 12px; }
.numero { font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 26px; }
.automatico .numero { color: var(--lilas-claro); }
.link { background: none; border: 0; padding: 0; color: var(--lilas-claro); text-decoration: underline; font-size: 14px; }
.trilho-caixa { position: relative; height: 24px; display: flex; align-items: center; }
input[type='range'] {
  -webkit-appearance: none; appearance: none; width: 100%; height: 8px; margin: 0; cursor: pointer;
  background: linear-gradient(to right, var(--roxo) 0 var(--cheio), var(--borda-forte) var(--cheio) 100%);
}
input[type='range']::-webkit-slider-thumb {
  -webkit-appearance: none; width: 22px; height: 22px; background: var(--claro); border: 4px solid var(--roxo);
  transform: rotate(45deg); cursor: grab;
}
input[type='range']:active::-webkit-slider-thumb { cursor: grabbing; }
input[type='range']::-moz-range-thumb { width: 16px; height: 16px; background: var(--claro); border: 4px solid var(--roxo); border-radius: 0; }
.recomendado { position: absolute; top: 0; width: 2px; height: 24px; background: #4ade80; transform: translateX(-1px); pointer-events: none; opacity: 0.8; }
.marcas { position: relative; height: 16px; font-size: 12px; color: var(--apagado); }
.marcas span { position: absolute; transform: translateX(-50%); white-space: nowrap; }
.marcas span:last-child:not(:first-child) { transform: translateX(-100%); }
.alerta { margin: 0; font-size: 13px; color: #facc15; }
</style>
