import { describe, expect, it } from 'vitest'
import { imagemPeloNucleo, modeloPeloNucleo } from './origem'

// Regressão do commit 2ed8222: no app, os cosméticos não apareciam no boneco porque o WebView
// pedia imagens e modelos direto ao servidor (sem CORS). Agora passam pelo núcleo.
describe('origem dos arquivos dos cosméticos', () => {
  const servidor = 'https://cosmeticos.exemplo/asas/textura.png'

  it('no app, pede as imagens do servidor de cosméticos ao núcleo', () => {
    expect(imagemPeloNucleo(servidor, true)).toBe(true)
    expect(imagemPeloNucleo('http://localhost:8080/capa.png', true)).toBe(true)
  })

  it('no app, as skins da Mojang (com CORS) e os data URLs vão direto', () => {
    expect(imagemPeloNucleo('https://textures.minecraft.net/texture/abc', true)).toBe(false)
    expect(imagemPeloNucleo('data:image/png;base64,AAAA', true)).toBe(false)
    expect(imagemPeloNucleo('/skins/padrao.png', true)).toBe(false)
  })

  it('no navegador, nada passa pelo núcleo', () => {
    expect(imagemPeloNucleo(servidor, false)).toBe(false)
    expect(modeloPeloNucleo(false)).toBe(false)
  })

  it('no app, os modelos sempre passam pelo núcleo', () => {
    expect(modeloPeloNucleo(true)).toBe(true)
  })
})
