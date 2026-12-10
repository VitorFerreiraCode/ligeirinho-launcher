<script setup lang="ts">
// Skin do personagem: troca a skin da conta oficial (Mojang) pelo launcher.
import { invoke } from '@tauri-apps/api/core'
import { contaAtiva, useContas } from '~/composables/useContas'

const contas = useContas()
const ativa = computed(() => contaAtiva(contas.value))
const modelo = ref<'classico' | 'slim'>('classico')
const OPCOES_MODELO = computed(() => [
  { valor: 'classico', rotulo: t('Clássico'), detalhe: t('braços de 4 px') },
  { valor: 'slim', rotulo: t('Slim'), detalhe: t('braços de 3 px') },
])
const arquivo = ref<Uint8Array | null>(null)
const previa = ref<string | null>(null)
const ocupado = ref(false)
const erro = ref('')
const feito = ref('')
const entrada = ref<HTMLInputElement>()

/** Mesmas regras do núcleo, para avisar antes: PNG 64×64 ou 64×32, até 24 KB. */
function conferir(b: Uint8Array): string {
  if (b.length > 24 * 1024) return t('A skin precisa ter no máximo 24 KB.')
  const png = [0x89, 0x50, 0x4e, 0x47].every((v, i) => b[i] === v)
  if (!png || b.length < 24) return t('O arquivo precisa ser uma imagem PNG.')
  const v = new DataView(b.buffer, b.byteOffset)
  const l = v.getUint32(16)
  const a = v.getUint32(20)
  if (l !== 64 || (a !== 64 && a !== 32)) return t('A skin precisa ter 64×64 pixels (ou 64×32, formato antigo).')
  return ''
}

async function escolher(e: Event) {
  erro.value = ''
  feito.value = ''
  const f = (e.target as HTMLInputElement).files?.[0]
  if (!f) return
  const b = new Uint8Array(await f.arrayBuffer())
  const problema = conferir(b)
  if (problema) {
    erro.value = problema
    arquivo.value = null
    previa.value = null
    return
  }
  arquivo.value = b
  if (previa.value) URL.revokeObjectURL(previa.value)
  previa.value = URL.createObjectURL(new Blob([b], { type: 'image/png' }))
}

async function aplicar() {
  if (!arquivo.value) return
  ocupado.value = true
  erro.value = ''
  try {
    await invoke('skin_trocar', { png: Array.from(arquivo.value), slim: modelo.value === 'slim' })
    feito.value = t('Skin trocada na sua conta oficial. Em outros lugares ela pode levar alguns minutos para aparecer.')
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}

async function resetar() {
  ocupado.value = true
  erro.value = ''
  try {
    await invoke('skin_resetar')
    previa.value = null
    arquivo.value = null
    feito.value = t('Voltou para a skin padrão da Mojang.')
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}

onBeforeUnmount(() => previa.value && URL.revokeObjectURL(previa.value))
</script>

<template>
  <section class="cartao skin">
    <h2 class="titulo">{{ t('Skin do personagem') }}</h2>

    <div class="aviso-oficial" role="note">
      <strong>{{ t('A troca vale na sua conta oficial do Minecraft.') }}</strong>
      {{ t('A skin muda no site do Minecraft (minecraft.net) e aparece em qualquer launcher e servidor, não só no Ligeirinho.') }}
    </div>

    <div class="grade">
      <div class="boneco">
        <PreviewJogador :skin="previa ?? ativa?.skin ?? null" :itens="[]" :rotulo="ativa ? t('Skin de {nome}', { nome: ativa.nome }) : t('Skin padrão')" />
      </div>

      <div class="passos">
        <ol>
          <li :class="{ ok: !!ativa }">
            <strong>{{ t('Conecte o personagem') }}</strong>
            <span v-if="ativa" class="apagado">{{ t('Conectado: {nome}, pela conta Microsoft.', { nome: ativa.nome }) }}</span>
            <span v-else class="apagado">{{ t('Entre com a conta Microsoft aqui em cima. O personagem é o da sua conta do Minecraft.') }}</span>
          </li>
          <li :class="{ ok: !!arquivo }">
            <strong>{{ t('Escolha a skin') }}</strong>
            <span class="apagado">{{ t('Um PNG de 64×64 pixels, de até 24 KB.') }}</span>
            <span class="linha">
              <input ref="entrada" type="file" accept="image/png" class="escondido" @change="escolher">
              <button type="button" class="botao-2 pequeno" :disabled="!ativa" @click="entrada?.click()">{{ t('Escolher arquivo') }}</button>
              <Seletor v-model="modelo" :opcoes="OPCOES_MODELO" :rotulo="t('Modelo')" :desativado="!ativa" />
            </span>
          </li>
          <li>
            <strong>{{ t('Aplique') }}</strong>
            <span class="apagado">{{ t('O launcher manda a skin para a Mojang com a sua conta. Nada passa pelos servidores do Ligeirinho.') }}</span>
            <span class="linha">
              <button type="button" class="botao" :disabled="!ativa || !arquivo || ocupado" @click="aplicar()">{{ ocupado ? t('Enviando…') : t('Aplicar skin') }}</button>
              <button type="button" class="link" :disabled="!ativa || ocupado" @click="resetar()">{{ t('Voltar para a padrão') }}</button>
            </span>
          </li>
        </ol>
        <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
        <p v-if="feito" class="ok-texto" role="status">{{ feito }}</p>
      </div>
    </div>
  </section>
</template>

<style scoped>
.skin { padding: 28px; display: flex; flex-direction: column; gap: 18px; margin-top: 16px; }
.aviso-oficial { padding: 12px 16px; background: #2a2410; border: 1px solid #854d0e; font-size: 14px; }
.grade { display: grid; grid-template-columns: 220px 1fr; gap: 24px; align-items: start; }
.boneco { height: 280px; background: var(--superficie-2); }
ol { margin: 0; padding: 0; list-style: none; counter-reset: passo; display: flex; flex-direction: column; gap: 16px; }
li { counter-increment: passo; display: flex; flex-direction: column; gap: 4px; padding-left: 40px; position: relative; }
li::before { content: counter(passo); position: absolute; left: 0; top: 0; width: 26px; height: 26px; display: grid; place-items: center; background: var(--superficie-2); border: 1px solid var(--borda-forte); font-weight: 800; }
li.ok::before { content: '✓'; background: var(--roxo); border-color: var(--roxo); color: #fff; }
.linha { display: flex; align-items: center; gap: 10px; margin-top: 6px; flex-wrap: wrap; }
.escondido { display: none; }
.erro { color: #fca5a5; margin: 12px 0 0; }
.ok-texto { color: #4ade80; margin: 12px 0 0; }
.link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 14px; cursor: pointer; }
.link:disabled { opacity: 0.5; cursor: default; }
.link.perigo { color: #fca5a5; }
</style>
