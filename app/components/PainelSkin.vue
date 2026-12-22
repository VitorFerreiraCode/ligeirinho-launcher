<script setup lang="ts">
// Skin do personagem: troca a skin da conta oficial (Mojang) pelo launcher.
import { invoke } from '@tauri-apps/api/core'
import { contaAtiva, relerContas, useContas } from '~/composables/useContas'

interface SkinGuardada { hash: string; slim: boolean; quando: number }
interface Historico { ativa: string | null; pendente: boolean; itens: SkinGuardada[] }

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
const historico = ref<Historico>({ ativa: null, pendente: false, itens: [] })

async function lerHistorico() {
  try {
    historico.value = await invoke<Historico>('skin_historico')
  } catch (e) {
    erro.value = String(e)
  }
}

// A skin muda na tela quando a lista de contas é relida (troca, outra conta ou busca em segundo plano).
watch(() => [ativa.value?.id, ativa.value?.skin], lerHistorico, { immediate: true })

const dataDe = (ms: number) => new Date(ms).toLocaleDateString()

/** Faz a troca e mostra o resultado: na conta, ou só neste computador por enquanto. */
async function trocar(pedido: () => Promise<{ aviso: string | null }>) {
  ocupado.value = true
  erro.value = ''
  feito.value = ''
  try {
    const { aviso } = await pedido()
    feito.value = aviso
      ? `${t('A skin já vale neste computador. Ela vai para a sua conta quando der.')} ${t(aviso)}`
      : t('Skin trocada na sua conta oficial. Em outros lugares ela pode levar alguns minutos para aparecer.')
    previa.value = null
    arquivo.value = null
    await relerContas()
    await lerHistorico()
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    ocupado.value = false
  }
}

const usar = (s: SkinGuardada) => trocar(() => invoke('skin_usar', { hash: s.hash }))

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
  const campo = e.target as HTMLInputElement
  const f = campo.files?.[0]
  if (!f) return
  const b = new Uint8Array(await f.arrayBuffer())
  campo.value = '' // escolher o mesmo arquivo de novo também conta
  const problema = conferir(b)
  if (problema) {
    erro.value = problema
    arquivo.value = null
    previa.value = null
    return
  }
  arquivo.value = b
  // data URL: a política de segurança do app bloqueia imagem em blob:.
  previa.value = `data:image/png;base64,${btoa(String.fromCharCode(...b))}`
}

interface Importada { png: number[]; slim: boolean; modeloConhecido: boolean; nome: string | null }
const busca = ref('')
const importando = ref(false)

/** Nick, UUID ou link do NameMC/Mojang: mostra na prévia e já guarda no histórico. */
async function importar() {
  const entrada = busca.value.trim()
  if (!entrada || importando.value) return
  importando.value = true
  erro.value = ''
  feito.value = ''
  try {
    const i = await invoke<Importada>('skin_importar', { entrada })
    const b = new Uint8Array(i.png)
    arquivo.value = b
    previa.value = `data:image/png;base64,${btoa(String.fromCharCode(...b))}`
    modelo.value = i.slim ? 'slim' : 'classico'
    feito.value = i.modeloConhecido
      ? t('Skin de {nome} importada. Confira na prévia e clique em Aplicar skin.', { nome: i.nome ?? entrada })
      : t('Skin importada. O modelo foi adivinhado pelos braços: confira se é Clássico ou Slim antes de aplicar.')
    busca.value = ''
    await lerHistorico()
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    importando.value = false
  }
}

async function aplicar() {
  const png = arquivo.value
  if (png) await trocar(() => invoke('skin_trocar', { png: Array.from(png), slim: modelo.value === 'slim' }))
}

async function resetar() {
  ocupado.value = true
  erro.value = ''
  try {
    await invoke('skin_resetar')
    previa.value = null
    arquivo.value = null
    feito.value = t('Voltou para a skin padrão da Mojang.')
    await relerContas()
    await lerHistorico()
  } catch (e) {
    erro.value = t(String(e))
  } finally {
    ocupado.value = false
  }
}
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
            <form class="importar" @submit.prevent="importar()">
              <label for="skin-importar">{{ t('Ou importe do NameMC') }}</label>
              <span class="linha">
                <input
                  id="skin-importar" v-model="busca" class="texto" type="text" maxlength="300" autocomplete="off" spellcheck="false"
                  :placeholder="t('Nick, link do perfil ou da skin no NameMC')" aria-describedby="skin-importar-ajuda"
                >
                <button type="submit" class="botao-2 pequeno" :disabled="!busca.trim() || importando || ocupado">{{ importando ? t('Buscando…') : t('Importar') }}</button>
              </span>
              <small id="skin-importar-ajuda" class="apagado">{{ t('Ex.: Notch, namemc.com/profile/Notch ou namemc.com/skin/…') }}</small>
            </form>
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

    <div v-if="ativa" class="historico">
      <h3 class="titulo">{{ t('Skins guardadas') }}</h3>
      <p class="apagado">{{ t('Ficam neste computador e funcionam sem internet. Clique em uma para usar.') }}</p>
      <p v-if="historico.pendente" class="pendente" role="status">{{ t('A skin em uso ainda não foi para a sua conta. O launcher tenta de novo ao abrir.') }}</p>
      <ul v-if="historico.itens.length">
        <li v-for="s in historico.itens" :key="s.hash">
          <button
            type="button"
            class="guardada"
            :class="{ usada: s.hash === historico.ativa }"
            :aria-pressed="s.hash === historico.ativa"
            :aria-label="t('Usar a skin guardada em {data}', { data: dataDe(s.quando) })"
            :disabled="ocupado || s.hash === historico.ativa"
            @click="usar(s)"
          >
            <MiniaturaSkin :hash="s.hash" :slim="s.slim" />
            <span>{{ s.hash === historico.ativa ? t('Em uso') : dataDe(s.quando) }}</span>
          </button>
        </li>
      </ul>
      <p v-else class="apagado">{{ t('Nenhuma skin guardada ainda. A da sua conta entra aqui assim que o launcher baixar.') }}</p>
    </div>
  </section>
</template>

<style scoped>
.skin { padding: 28px; display: flex; flex-direction: column; gap: 18px; margin-top: 16px; }
.aviso-oficial { padding: 12px 16px; background: #2a2410; border: 1px solid #854d0e; font-size: 14px; }
.grade { display: grid; grid-template-columns: 220px 1fr; gap: 24px; align-items: start; }
.boneco { height: 280px; background: var(--superficie-2); }
.historico { border-top: 1px solid var(--borda); padding-top: 18px; }
.historico h3 { margin: 0; font-size: 18px; font-weight: 800; }
.historico p { margin: 4px 0 0; font-size: 14px; }
.historico .pendente { color: #fcd34d; }
.historico ul { list-style: none; margin: 14px 0 0; padding: 2px; display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 10px; max-height: 320px; overflow-y: auto; }
.guardada { width: 100%; display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 12px 6px 10px; background: var(--superficie-2); border: 1px solid var(--borda); color: var(--texto-2); font: inherit; font-size: 13px; cursor: pointer; }
.guardada:hover:not(:disabled), .guardada:focus-visible { border-color: var(--roxo); color: var(--claro); }
.guardada:disabled { cursor: default; }
.guardada.usada { border-color: var(--roxo); color: var(--claro); font-weight: 700; }
ol { margin: 0; padding: 0; list-style: none; counter-reset: passo; display: flex; flex-direction: column; gap: 16px; }
ol li { counter-increment: passo; display: flex; flex-direction: column; gap: 4px; padding-left: 40px; position: relative; }
ol li::before { content: counter(passo); position: absolute; left: 0; top: 0; width: 26px; height: 26px; display: grid; place-items: center; background: var(--superficie-2); border: 1px solid var(--borda-forte); font-weight: 800; }
ol li.ok::before { content: '✓'; background: var(--roxo); border-color: var(--roxo); color: #fff; }
.linha { display: flex; align-items: center; gap: 10px; margin-top: 6px; flex-wrap: wrap; }
.escondido { display: none; }
.importar { display: flex; flex-direction: column; gap: 2px; margin-top: 10px; font-size: 14px; }
.importar .texto { flex: 1; min-width: 200px; max-width: 360px; padding: 8px 10px; background: var(--superficie-2); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; }
.importar .texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.importar small { font-size: 13px; }
.erro { color: #fca5a5; margin: 12px 0 0; }
.ok-texto { color: #4ade80; margin: 12px 0 0; }
.link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 14px; cursor: pointer; }
.link:disabled { opacity: 0.5; cursor: default; }
.link.perigo { color: #fca5a5; }
</style>
