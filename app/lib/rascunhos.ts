// Rascunho do checklist de testes, só neste computador, por teste e por item. O texto fica no
// localStorage (grava na hora); o print, que pode ter 8 MB, no IndexedDB.
import type { RascunhoItem } from '~/composables/useTester'

type ItemSalvo = Omit<RascunhoItem, 'print'>
interface TesteSalvo {
  itens: Record<string, ItemSalvo>
  /** "Anexar o log do jogo". */
  comLog?: boolean
}

const CHAVE = 'ligeirinho.rascunhos-teste'
const PRINTS = 'prints'

/** Com a versão, um teste de mesmo id no servidor de teste não usa o rascunho do normal. */
export const chaveDoTeste = (teste: { id: string; versao: string }) => `${teste.id}@${teste.versao}`

export const rascunhoVazio = (r: RascunhoItem) => !r.status && !r.mensagem.trim() && !r.print

function lerTodos(): Record<string, TesteSalvo> {
  try {
    return JSON.parse(localStorage.getItem(CHAVE) ?? '{}') ?? {}
  } catch {
    return {}
  }
}

/** Muda o rascunho de um teste. false = não deu para gravar. */
function alterar(teste: string, mudar: (t: TesteSalvo) => void): boolean {
  const todos = lerTodos()
  const t = (todos[teste] ??= { itens: {} })
  mudar(t)
  if (!Object.keys(t.itens).length && t.comLog !== false) delete todos[teste]
  try {
    localStorage.setItem(CHAVE, JSON.stringify(todos))
    return true
  } catch {
    return false
  }
}

function comPrints<T>(modo: IDBTransactionMode, usar: (prints: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((ok, falha) => {
    const abrir = indexedDB.open('ligeirinho-testes', 1)
    abrir.onupgradeneeded = () => abrir.result.createObjectStore(PRINTS)
    abrir.onerror = () => falha(abrir.error)
    abrir.onsuccess = () => {
      const banco = abrir.result
      const tx = banco.transaction(PRINTS, modo)
      const pedido = usar(tx.objectStore(PRINTS))
      tx.oncomplete = () => {
        banco.close()
        ok(pedido.result)
      }
      tx.onabort = () => {
        banco.close()
        falha(tx.error)
      }
    }
  })
}

const chavePrint = (teste: string, item: string) => `${teste}/${item}`

/** Grava status, texto e nome do print; vazio, apaga. O print em si vai por [`guardarPrint`]. */
export function guardarItem(teste: string, item: string, r: RascunhoItem): boolean {
  return alterar(teste, (t) => {
    if (rascunhoVazio(r)) delete t.itens[item]
    else t.itens[item] = { status: r.status, mensagem: r.mensagem, nomePrint: r.nomePrint }
  })
}

export const guardarComLog = (teste: string, comLog: boolean) => alterar(teste, (t) => (t.comLog = comLog))

/** null apaga. false = não deu para gravar. */
export const guardarPrint = (teste: string, item: string, print: string | null): Promise<boolean> =>
  comPrints<unknown>('readwrite', (p) => (print ? p.put(print, chavePrint(teste, item)) : p.delete(chavePrint(teste, item)))).then(() => true, () => false)

/** O que estava salvo de um teste, já com os prints. */
export async function lerRascunhos(teste: string): Promise<{ itens: Record<string, RascunhoItem>; comLog: boolean }> {
  const salvo = lerTodos()[teste]
  const itens: Record<string, RascunhoItem> = {}
  for (const [id, r] of Object.entries(salvo?.itens ?? {})) {
    const print = r.nomePrint ? await comPrints<string | undefined>('readonly', (p) => p.get(chavePrint(teste, id))).catch(() => undefined) : undefined
    itens[id] = { status: r.status, mensagem: r.mensagem, print: print ?? null, nomePrint: print ? r.nomePrint : '' }
  }
  return { itens, comLog: salvo?.comLog ?? true }
}

/** Apaga o rascunho dos itens enviados. */
export async function apagarRascunhos(teste: string, itens: string[]) {
  const comPrint = itens.filter((i) => lerTodos()[teste]?.itens[i]?.nomePrint)
  alterar(teste, (t) => itens.forEach((i) => delete t.itens[i]))
  for (const i of comPrint) await guardarPrint(teste, i, null)
}
