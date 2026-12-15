<script setup lang="ts">
// Ctrl+K: ir para qualquer tela, jogar uma instância ou buscar mods sem tirar a mão do teclado.
import { fecharJogo, jogar, useJogo } from '~/composables/useJogo'
import { porUltimoJogo, rotuloLoader, useInstancias } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'

interface Comando {
  id: string
  rotulo: string
  dica: string
  grupo: string
  executar: () => void | Promise<void>
}

// Estado global: o botão do menu lateral também abre.
const aberta = usePaleta()
const texto = ref('')
const marcado = ref(0)
const campo = ref<HTMLInputElement | null>(null)
const lista = ref<HTMLElement | null>(null)
const jogo = useJogo()
const instancias = useInstancias()
const router = useRouter()

const TELAS = [
  ['/', _t('Início')],
  ['/instancias', _t('Instâncias')],
  ['/modpacks', _t('Modpacks')],
  ['/conteudo', _t('Mods e conteúdo')],
  ['/mundos', _t('Mundos e backups')],
  ['/servidores', _t('Servidores')],
  ['/amigos', _t('Amigos')],
  ['/cosmeticos', _t('Cosméticos')],
  ['/logs', _t('Logs do jogo')],
  ['/contas', _t('Contas')],
  ['/configuracoes', _t('Configurações')],
  ['/privacidade', _t('Privacidade e meus dados')],
] as const

/** Sem acento e minúsculo, para "configuracoes" achar "Configurações". Os rótulos já vêm traduzidos: busca no que se vê. */
const normal = (s: string) => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()

const comandos = computed<Comando[]>(() => {
  const ocupado = jogo.value.fase === 'preparando' || jogo.value.fase === 'rodando'
  const r: Comando[] = []
  if (jogo.value.fase === 'rodando') {
    r.push({ id: 'fechar', rotulo: t('Fechar o jogo'), dica: t('O jogo aberto agora'), grupo: t('Jogo'), executar: () => fecharJogo() })
  }
  if (!ocupado && noTauri()) {
    for (const i of porUltimoJogo(instancias.value)) {
      r.push({
        id: `jogar:${i.id}`,
        rotulo: t('Jogar {nome}', { nome: nomeInstancia(i) }),
        dica: `${i.versao} ${rotuloLoader(i.loader)}`,
        grupo: t('Jogar'),
        executar: async () => {
          await router.push('/')
          await jogar(i.id)
        },
      })
    }
  }
  for (const [para, rotulo] of TELAS) {
    r.push({ id: `ir:${para}`, rotulo: t(rotulo), dica: t('Ir para a tela'), grupo: t('Telas'), executar: () => void router.push(para) })
  }
  const busca = texto.value.trim()
  if (busca) {
    r.push({
      id: 'buscar',
      rotulo: t('Buscar "{busca}" no Modrinth', { busca }),
      dica: t('Mods, resource packs e shaders'),
      grupo: t('Buscar'),
      executar: () => void router.push({ path: '/conteudo', query: { busca } }),
    })
  }
  return r
})

const filtrados = computed(() => {
  const partes = normal(texto.value).split(/\s+/).filter(Boolean)
  if (!partes.length) return comandos.value
  return comandos.value.filter((c) => c.id === 'buscar' || partes.every((p) => normal(`${c.rotulo} ${c.dica} ${c.grupo}`).includes(p)))
})

watch(filtrados, () => { marcado.value = 0 })

function abrir() {
  aberta.value = true
}
watch(aberta, (a) => {
  if (!a) return
  texto.value = ''
  marcado.value = 0
  void nextTick(() => campo.value?.focus())
})
function fechar() {
  aberta.value = false
}
async function executar(c: Comando | undefined) {
  if (!c) return
  fechar()
  await c.executar()
}
function mover(d: number) {
  const n = filtrados.value.length
  if (!n) return
  marcado.value = (marcado.value + d + n) % n
  void nextTick(() => lista.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }))
}
function teclaNaPaleta(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') { e.preventDefault(); mover(1) }
  else if (e.key === 'ArrowUp') { e.preventDefault(); mover(-1) }
  else if (e.key === 'Enter') { e.preventDefault(); void executar(filtrados.value[marcado.value]) }
  else if (e.key === 'Escape') { e.preventDefault(); fechar() }
}
function teclaGlobal(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    if (aberta.value) fechar()
    else abrir()
  }
}
onMounted(() => window.addEventListener('keydown', teclaGlobal))
onBeforeUnmount(() => window.removeEventListener('keydown', teclaGlobal))
</script>

<template>
  <div v-if="aberta" class="fundo" @mousedown.self="fechar">
    <div class="paleta" role="dialog" aria-modal="true" :aria-label="t('Paleta de comandos')">
      <input
        ref="campo" v-model="texto" type="text" :placeholder="t('Ir para, jogar ou buscar mods…')" :aria-label="t('Comando')"
        role="combobox" aria-expanded="true" aria-controls="paleta-lista" :aria-activedescendant="filtrados[marcado] ? `paleta-${marcado}` : undefined"
        @keydown="teclaNaPaleta"
      >
      <ul id="paleta-lista" ref="lista" role="listbox">
        <li
          v-for="(c, n) in filtrados" :id="`paleta-${n}`" :key="c.id" role="option" :aria-selected="n === marcado"
          :class="{ marcado: n === marcado }" @mousemove="marcado = n" @click="executar(c)"
        >
          <span class="grupo">{{ c.grupo }}</span>
          <span class="rotulo-cmd">{{ c.rotulo }}</span>
          <span class="apagado dica">{{ c.dica }}</span>
        </li>
        <li v-if="!filtrados.length" class="vazio apagado">{{ t('Nada encontrado.') }}</li>
      </ul>
      <p class="rodape apagado"><kbd>↑</kbd><kbd>↓</kbd> {{ t('escolher') }} · <kbd>Enter</kbd> {{ t('abrir') }} · <kbd>Esc</kbd> {{ t('fechar') }}</p>
    </div>
  </div>
</template>

<style scoped>
.fundo { position: fixed; inset: 0; z-index: 50; background: rgb(5 4 10 / 0.6); display: flex; justify-content: center; align-items: flex-start; padding-top: 12vh; }
.paleta { width: min(620px, 92vw); background: var(--superficie); border: 1px solid var(--borda-forte); box-shadow: 0 24px 60px rgb(0 0 0 / 0.5); display: flex; flex-direction: column; }
input { font: inherit; font-size: 17px; color: var(--texto); background: transparent; border: 0; border-bottom: 1px solid var(--borda); padding: 18px 20px; outline: none; }
ul { list-style: none; margin: 0; padding: 6px; max-height: 360px; overflow-y: auto; }
li { display: grid; grid-template-columns: 64px 1fr auto; align-items: center; gap: 12px; padding: 10px 14px; cursor: pointer; }
li.marcado { background: var(--superficie-2); box-shadow: inset 2px 0 0 var(--roxo); }
.grupo { font-size: 11px; text-transform: uppercase; letter-spacing: 1px; color: var(--lilas); }
.rotulo-cmd { font-weight: 600; }
.dica { font-size: 13px; }
.vazio { display: block; cursor: default; }
.rodape { margin: 0; padding: 10px 16px; border-top: 1px solid var(--borda); font-size: 12px; }
kbd { font: inherit; font-size: 11px; padding: 1px 5px; border: 1px solid var(--borda-forte); margin: 0 2px; }
</style>
