<script setup lang="ts">
// Escolha do ícone da instância: um bloco da grade ou uma imagem do PC (reduzida para 128×128 PNG).
import { blocos } from '~/lib/blocos'

const icone = defineModel<string>('icone', { required: true })
const dados = defineModel<string | null>('dados', { default: null })
const erro = ref('')
const arquivo = ref<HTMLInputElement | null>(null)

function escolherBloco(id: string) {
  icone.value = `bloco:${id}`
  erro.value = ''
}

/** Lê a imagem, corta no centro em quadrado e salva como PNG 128×128 (fica bem abaixo dos 512 KB do núcleo). */
async function enviar(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]
  ;(e.target as HTMLInputElement).value = ''
  if (!f) return
  if (!f.type.startsWith('image/')) {
    erro.value = t('Escolha um arquivo de imagem (PNG, JPG, GIF ou WebP).')
    return
  }
  try {
    const img = await createImageBitmap(f)
    const lado = Math.min(img.width, img.height)
    const tela = document.createElement('canvas')
    tela.width = tela.height = 128
    const ctx = tela.getContext('2d')!
    // Pixel art pequena (até 64 px) fica nítida; foto fica suave.
    ctx.imageSmoothingEnabled = lado > 64
    ctx.drawImage(img, (img.width - lado) / 2, (img.height - lado) / 2, lado, lado, 0, 0, 128, 128)
    dados.value = tela.toDataURL('image/png')
    icone.value = 'imagem'
    erro.value = ''
  } catch {
    erro.value = t('Não deu para abrir essa imagem.')
  }
}
</script>

<template>
  <div class="seletor">
    <div class="atual">
      <IconeInstancia :icone="icone" :dados="dados" :tamanho="72" />
      <div class="lado">
        <button type="button" class="botao-2" @click="arquivo?.click()">
          <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4M6 10l6-6 6 6M4 20h16" /></svg>
          {{ t('Enviar imagem') }}
        </button>
        <span class="apagado dica">{{ t('Ou escolha um bloco abaixo.') }}</span>
      </div>
      <input ref="arquivo" type="file" accept="image/*" hidden @change="enviar">
    </div>
    <div class="blocos" role="radiogroup" :aria-label="t('Blocos')">
      <button
        v-for="b in blocos()" :key="b.id" type="button" role="radio" class="bloco"
        :aria-checked="icone === `bloco:${b.id}`" :title="b.nome" :aria-label="b.nome" @click="escolherBloco(b.id)"
      >
        <IconeInstancia :icone="`bloco:${b.id}`" :tamanho="40" />
      </button>
    </div>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  </div>
</template>

<style scoped>
.seletor { display: flex; flex-direction: column; gap: 12px; }
.atual { display: flex; align-items: center; gap: 16px; }
.atual > :first-child { background: var(--fundo); border: 1px solid var(--borda); padding: 6px; box-sizing: content-box; }
.lado { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
.lado .botao-2 { display: inline-flex; align-items: center; gap: 8px; }
.dica { font-size: 13px; }
.blocos { display: grid; grid-template-columns: repeat(auto-fill, minmax(52px, 1fr)); gap: 6px; }
.bloco { display: flex; align-items: center; justify-content: center; height: 52px; padding: 0; background: var(--fundo); border: 1px solid var(--borda); cursor: pointer; }
.bloco:hover { border-color: var(--borda-forte); background: var(--superficie-2); }
.bloco[aria-checked='true'] { border: 2px solid var(--lilas); background: var(--superficie-2); }
.erro { margin: 0; color: #fca5a5; font-size: 14px; }
</style>
