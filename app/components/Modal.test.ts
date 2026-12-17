// O Modal dentro de uma tela Lazy (AvisoCrash, RelatarBug): a tela carrega depois e já nasce aberta.
import { createRenderer, defineAsyncComponent, defineComponent, h, ref, Suspense } from 'vue'
import { expect, it } from 'vitest'
import Modal from './Modal.vue'

/** O mínimo do DOM que o Vue usa, com o <dialog> do navegador. */
class No {
  pai: No | null = null
  filhos: No[] = []
  open = false
  aoFechar?: () => void
  constructor(public tag: string, public texto = '') {}

  showModal() {
    if (this.open) throw new Error('o dialog já estava aberto')
    this.open = true
  }
  close() {
    this.open = false
    this.aoFechar?.()
  }
  achar(tag: string): No | undefined {
    return this.tag === tag ? this : this.filhos.map(f => f.achar(tag)).find(Boolean)
  }
}

function tirar(no: No) {
  if (no.pai) no.pai.filhos = no.pai.filhos.filter(f => f !== no)
  no.pai = null
}

const { createApp } = createRenderer<No, No>({
  createElement: tag => new No(tag),
  createText: texto => new No('#texto', texto),
  createComment: texto => new No('#comentario', texto),
  setText: (no, texto) => { no.texto = texto },
  setElementText: (no, texto) => { no.filhos = []; no.texto = texto },
  insert(no, pai, antes) {
    tirar(no)
    const i = antes ? pai.filhos.indexOf(antes) : -1
    pai.filhos.splice(i < 0 ? pai.filhos.length : i, 0, no)
    no.pai = pai
  },
  remove: tirar,
  parentNode: no => no.pai,
  nextSibling: no => no.pai?.filhos[no.pai.filhos.indexOf(no) + 1] ?? null,
  patchProp(no, nome, _antes, valor) {
    if (nome === 'onClose') no.aoFechar = valor
  },
})

const esperar = () => new Promise(r => setTimeout(r, 20))

/** Como no app.vue: `<LazyTela v-if="mostrar" />` dentro do Suspense que o Nuxt põe na raiz. */
function montar() {
  const mostrar = ref(false)
  const aberto = ref(true)
  const Tela = defineComponent(() => () => h(Modal, { aberto: aberto.value, titulo: 'O jogo fechou com erro', onFechar: () => { mostrar.value = false } }))
  const LazyTela = defineAsyncComponent(() => new Promise<typeof Tela>(r => setTimeout(() => r(Tela), 1)))
  const raiz = new No('raiz')
  createApp({ render: () => h(Suspense, null, { default: () => h('div', [mostrar.value ? h(LazyTela) : null]) }) }).mount(raiz)
  return { raiz, mostrar, aberto }
}

it('abre na tela Lazy que já nasce aberta, e de novo depois de fechar', async () => {
  const { raiz, mostrar } = montar()
  await esperar()
  for (const vez of [1, 2]) {
    mostrar.value = true
    await esperar()
    const dialog = raiz.achar('dialog')
    expect(dialog, `vez ${vez}: a tela montou`).toBeDefined()
    expect(dialog!.open, `vez ${vez}: showModal foi chamado`).toBe(true)
    dialog!.close()
    await esperar()
    expect(raiz.achar('dialog')).toBeUndefined()
  }
})

it('acompanha o aberto depois de montado', async () => {
  const { raiz, mostrar, aberto } = montar()
  aberto.value = false
  mostrar.value = true
  await esperar()
  expect(raiz.achar('dialog')!.open).toBe(false)
  aberto.value = true
  await esperar()
  expect(raiz.achar('dialog')!.open).toBe(true)
})
