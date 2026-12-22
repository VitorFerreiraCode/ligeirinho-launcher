<script setup lang="ts">
// Pré-visualização 3D do jogador com os cosméticos (three.js). A lógica de montar o boneco fica
// em ~/lib/boneco; aqui só o ciclo de vida, o tamanho, o arraste e o movimento reduzido.
import { invoke } from '@tauri-apps/api/core'
import type { ItemCatalogo } from '~/composables/useCosmeticos'
import { noTauri } from '~/composables/useNucleo'
import { carregarImagem, carregarModelo, Cena, skinPadrao, type Equipado } from '~/lib/boneco'

const props = defineProps<{
  skin: string | null
  itens: ItemCatalogo[]
  /** Tipo em foco: capas e asas giram o boneco para mostrar as costas. */
  foco?: string | null
  rotulo?: string
}>()

const canvas = ref<HTMLCanvasElement>()
const caixa = ref<HTMLDivElement>()
const falhou = ref('')
const avisoItens = ref('')
let cena: Cena | null = null
let observador: ResizeObserver | null = null
let midia: MediaQueryList | null = null
let pedido = 0

const aoMudarMovimento = () => {
  if (cena && midia) cena.movimentoReduzido = midia.matches
}

let pedidoSkin = 0
async function aplicarSkin() {
  if (!cena) return
  const meu = ++pedidoSkin
  let fonte: HTMLImageElement | HTMLCanvasElement = skinPadrao()
  if (props.skin) {
    try {
      // Skin da Mojang: pelo núcleo, como data URL (o cache do webview pode servir a imagem sem CORS).
      const url = props.skin.startsWith('https://textures.minecraft.net/') && noTauri()
        ? (await invoke<string | null>('skin_imagem', { url: props.skin })) ?? props.skin
        : props.skin
      fonte = await carregarImagem(url)
    } catch {
      // Sem a skin (offline ou fora do ar): fica a padrão.
    }
  }
  // A skin mudou enquanto esta carregava: vale a mais nova.
  if (meu === pedidoSkin) cena?.definirJogador(fonte)
}

async function aplicarItens() {
  const meu = ++pedido
  avisoItens.value = ''
  const carregados = await Promise.all(
    // Insígnia não tem modelo: fica ao lado do nick, não no boneco.
    props.itens.flatMap((i) => (i.modelo ? [{ modelo: i.modelo, textura: i.textura }] : [])).map(async (i): Promise<Equipado | null> => {
      try {
        const [modelo, imagem] = await Promise.all([carregarModelo(i.modelo), i.textura ? carregarImagem(i.textura) : Promise.resolve(null)])
        return { modelo, imagem }
      } catch {
        return null
      }
    }),
  )
  if (meu !== pedido || !cena) return
  if (carregados.some((c) => !c)) avisoItens.value = _t('Não deu para carregar um dos itens. Tente de novo mais tarde.')
  cena.definirCosmeticos(carregados.filter((c): c is Equipado => !!c))
}

function olhar() {
  if (!cena) return
  // Capas e asas mostram as costas; o pet (à direita do jogador) fica de frente para a câmera.
  cena.olharPara(props.foco === 'capa' || props.foco === 'asas' ? Math.PI - 0.5 : props.foco === 'pet' ? 0.5 : -0.5)
}

onMounted(async () => {
  try {
    cena = new Cena(canvas.value!)
  } catch {
    falhou.value = _t('Não foi possível abrir a pré-visualização 3D neste computador.')
    return
  }
  midia = window.matchMedia('(prefers-reduced-motion: reduce)')
  midia.addEventListener('change', aoMudarMovimento)
  cena.movimentoReduzido = midia.matches
  observador = new ResizeObserver(([e]) => e && cena?.redimensionar(e.contentRect.width, e.contentRect.height))
  observador.observe(caixa.value!)
  await aplicarSkin()
  olhar()
  await aplicarItens()
})

onBeforeUnmount(() => {
  observador?.disconnect()
  midia?.removeEventListener('change', aoMudarMovimento)
  cena?.descartar()
  cena = null
})

watch(() => props.skin, aplicarSkin)
watch(() => props.itens.map((i) => i.id).join(','), aplicarItens)
watch(() => props.foco, olhar)

// Arrastar com o mouse (ou o dedo) gira o boneco.
let ultimoX: number | null = null
function apertar(e: PointerEvent) {
  ultimoX = e.clientX
  canvas.value?.setPointerCapture(e.pointerId)
  if (cena) cena.segurando = true
}
function mover(e: PointerEvent) {
  if (ultimoX === null || !cena) return
  cena.arrastar(e.clientX - ultimoX)
  ultimoX = e.clientX
}
function soltar() {
  ultimoX = null
  if (cena) cena.segurando = false
}
function teclado(e: KeyboardEvent) {
  if (e.key === 'ArrowLeft') cena?.arrastar(-20)
  else if (e.key === 'ArrowRight') cena?.arrastar(20)
  else return
  e.preventDefault()
}
</script>

<template>
  <div ref="caixa" class="preview">
    <canvas
      ref="canvas"
      role="img"
      tabindex="0"
      :aria-label="rotulo ?? t('Pré-visualização do jogador. Arraste ou use as setas para girar.')"
      @pointerdown="apertar"
      @pointermove="mover"
      @pointerup="soltar"
      @pointercancel="soltar"
      @keydown="teclado"
    />
    <p v-if="falhou" class="aviso" role="alert">{{ t(falhou) }}</p>
    <p v-else-if="avisoItens" class="aviso" role="status">{{ t(avisoItens) }}</p>
  </div>
</template>

<style scoped>
.preview { position: relative; width: 100%; height: 100%; min-height: 0; }
canvas { display: block; width: 100%; height: 100%; image-rendering: pixelated; cursor: grab; touch-action: none; }
canvas:active { cursor: grabbing; }
.aviso { position: absolute; left: 16px; right: 16px; bottom: 12px; margin: 0; text-align: center; color: var(--texto-2); font-size: 14px; }
</style>
