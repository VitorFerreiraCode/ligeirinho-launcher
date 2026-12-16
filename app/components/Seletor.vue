<script setup lang="ts">
// Lista de escolha no visual do launcher. O <select> nativo abre com o visual do sistema
// (no Linux, o do GTK), que não dá para estilizar.
// Teclado como num select: setas, Home/End, Enter/Espaço, Esc, e letra para pular.
export interface OpcaoSeletor { valor: string; rotulo: string; detalhe?: string }

const props = defineProps<{ opcoes: OpcaoSeletor[]; rotulo?: string; desativado?: boolean; vazio?: string }>()
// Pode chegar vazio (ex.: instância ainda não escolhida): mostra o texto de "vazio".
const modelo = defineModel<string | undefined>()

const aberto = ref(false)
const ativo = ref(0)
const raiz = ref<HTMLElement | null>(null)
const lista = ref<HTMLElement | null>(null)
const id = useId()
const atual = computed(() => props.opcoes.find((o) => o.valor === modelo.value))

function abrir() {
  if (props.desativado || !props.opcoes.length) return
  aberto.value = true
  ativo.value = Math.max(0, props.opcoes.findIndex((o) => o.valor === modelo.value))
  nextTick(rolarAteAtivo)
}
function fechar() {
  aberto.value = false
}
function escolher(i: number) {
  const o = props.opcoes[i]
  if (o) modelo.value = o.valor
  fechar()
  raiz.value?.querySelector<HTMLButtonElement>('button')?.focus()
}
function rolarAteAtivo() {
  lista.value?.children[ativo.value]?.scrollIntoView({ block: 'nearest' })
}
function mover(passo: number) {
  if (!aberto.value) return abrir()
  ativo.value = Math.min(props.opcoes.length - 1, Math.max(0, ativo.value + passo))
  nextTick(rolarAteAtivo)
}
function tecla(e: KeyboardEvent) {
  const n = props.opcoes.length
  if (e.key === 'ArrowDown') mover(1)
  else if (e.key === 'ArrowUp') mover(-1)
  else if (e.key === 'Home' && aberto.value) { ativo.value = 0; nextTick(rolarAteAtivo) }
  else if (e.key === 'End' && aberto.value) { ativo.value = n - 1; nextTick(rolarAteAtivo) }
  else if ((e.key === 'Enter' || e.key === ' ') && aberto.value) escolher(ativo.value)
  else if (e.key === 'Escape' && aberto.value) fechar()
  else if (e.key === 'Tab') fechar()
  else if (e.key.length === 1 && /\S/.test(e.key)) {
    // Letra: pula para a próxima opção que começa com ela.
    const l = e.key.toLowerCase()
    const inicio = aberto.value ? ativo.value + 1 : 0
    const achou = [...props.opcoes.keys()].map((k) => (k + inicio) % n).find((k) => props.opcoes[k]!.rotulo.toLowerCase().startsWith(l))
    if (achou === undefined) return
    if (aberto.value) { ativo.value = achou; nextTick(rolarAteAtivo) } else modelo.value = props.opcoes[achou]!.valor
  } else return
  e.preventDefault()
}

function fora(e: PointerEvent) {
  if (aberto.value && raiz.value && !raiz.value.contains(e.target as Node)) fechar()
}
onMounted(() => document.addEventListener('pointerdown', fora))
onBeforeUnmount(() => document.removeEventListener('pointerdown', fora))
</script>

<template>
  <div ref="raiz" class="seletor" :class="{ aberto, desativado }">
    <button
      type="button" class="caixa" role="combobox" :aria-label="rotulo" :aria-expanded="aberto" :aria-controls="`${id}-lista`"
      :aria-activedescendant="aberto ? `${id}-${ativo}` : undefined" :disabled="desativado" @click="aberto ? fechar() : abrir()" @keydown="tecla"
    >
      <span class="escolhido">{{ atual?.rotulo ?? vazio ?? '' }}</span>
      <svg class="seta" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path d="M6 9l6 6 6-6" fill="none" stroke="currentColor" stroke-width="2" /></svg>
    </button>
    <ul v-show="aberto" :id="`${id}-lista`" ref="lista" class="lista" role="listbox" :aria-label="rotulo">
      <li
        v-for="(o, i) in opcoes" :id="`${id}-${i}`" :key="o.valor" role="option" :aria-selected="o.valor === modelo"
        :class="{ ativo: i === ativo }" @pointerenter="ativo = i" @click="escolher(i)"
      >
        <span>{{ o.rotulo }}</span>
        <small v-if="o.detalhe" class="apagado">{{ o.detalhe }}</small>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.seletor { position: relative; min-width: 200px; }
.caixa {
  width: 100%; min-height: 44px; display: flex; align-items: center; gap: 8px; padding: 0 12px;
  background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); font-size: 14px; text-align: left;
}
.caixa:hover:not(:disabled), .aberto .caixa { border-color: var(--lilas); }
.caixa:disabled { opacity: 0.55; cursor: not-allowed; }
/* Não usar "texto": é a classe dos campos no painel de admin, e o estilo deles vazava para cá. */
.escolhido { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.seta { color: var(--lilas); flex: none; transition: transform 0.15s; }
.aberto .seta { transform: rotate(180deg); }
.lista {
  position: absolute; z-index: 30; top: calc(100% + 4px); right: 0; min-width: 100%; width: max-content; max-width: 420px; margin: 0; padding: 4px; list-style: none;
  max-height: 280px; overflow: auto; background: var(--superficie-2); border: 1px solid var(--borda-forte);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
}
.lista li { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; padding: 9px 10px; font-size: 14px; cursor: pointer; }
.lista li.ativo { background: rgba(124, 58, 237, 0.22); }
.lista li[aria-selected='true'] { color: var(--lilas-claro); font-weight: 600; }
.lista li[aria-selected='true']::after { content: '✓'; margin-left: auto; color: var(--lilas); }
.lista small { font-size: 12px; }
</style>
