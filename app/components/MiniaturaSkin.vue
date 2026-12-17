<script setup lang="ts">
// Boneco de frente (16×32 pixels) de uma skin guardada. A imagem só é lida quando a miniatura aparece.
import { invoke } from '@tauri-apps/api/core'
import { carregarImagem } from '~/lib/boneco'

const props = defineProps<{ hash: string; slim: boolean }>()
const canvas = ref<HTMLCanvasElement>()
let observador: IntersectionObserver | null = null

async function desenhar() {
  try {
    const url = await invoke<string | null>('skin_guardada', { hash: props.hash })
    const g = canvas.value?.getContext('2d')
    if (!url || !g) return
    const img = await carregarImagem(url)
    const b = props.slim ? 3 : 4
    g.clearRect(0, 0, 16, 32)
    const parte = (sx: number, sy: number, l: number, a: number, x: number, y: number) => g.drawImage(img, sx, sy, l, a, x, y, l, a)
    parte(8, 8, 8, 8, 4, 0)
    parte(20, 20, 8, 12, 4, 8)
    parte(44, 20, b, 12, 4 - b, 8)
    parte(4, 20, 4, 12, 4, 20)
    if (img.height >= 64) {
      parte(36, 52, b, 12, 12, 8)
      parte(20, 52, 4, 12, 8, 20)
      // Segunda camada: casaco, mangas e calças.
      parte(20, 36, 8, 12, 4, 8)
      parte(44, 36, b, 12, 4 - b, 8)
      parte(52, 52, b, 12, 12, 8)
      parte(4, 36, 4, 12, 4, 20)
      parte(4, 52, 4, 12, 8, 20)
    } else {
      // Skin antiga: o lado esquerdo é o direito espelhado.
      g.save()
      g.scale(-1, 1)
      g.drawImage(img, 44, 20, 4, 12, -16, 8, 4, 12)
      g.drawImage(img, 4, 20, 4, 12, -12, 20, 4, 12)
      g.restore()
    }
    parte(40, 8, 8, 8, 4, 0)
  } catch {
    // Sem a imagem, a miniatura fica vazia; o botão continua valendo.
  }
}

onMounted(() => {
  observador = new IntersectionObserver((entradas) => {
    if (!entradas.some((e) => e.isIntersecting)) return
    observador?.disconnect()
    void desenhar()
  })
  observador.observe(canvas.value!)
})
onBeforeUnmount(() => observador?.disconnect())
watch(() => props.slim, desenhar)
</script>

<template>
  <canvas ref="canvas" class="miniatura" width="16" height="32" aria-hidden="true" />
</template>

<style scoped>
.miniatura { display: block; width: 48px; height: 96px; image-rendering: pixelated; }
</style>
