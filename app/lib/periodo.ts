// Período dos itens de evento. Sem Nuxt nem Tauri, para testar direto.

export interface Periodo {
  /** ISO 8601 com fuso; nulo = sem limite. */
  disponivelDe?: string | null
  disponivelAte?: string | null
}

/** Se o item está no período dele. Data ilegível não esconde o item: a API é quem decide. */
export const noPeriodo = (i: Periodo, agora = Date.now()) =>
  !(i.disponivelDe && agora < Date.parse(i.disponivelDe)) && !(i.disponivelAte && agora > Date.parse(i.disponivelAte))

/** "halloween-2027" → "Halloween 2027": nome do evento que ainda não tem tradução própria. */
export const nomeDoEvento = (id: string) => id.split('-').map((p) => p.charAt(0).toUpperCase() + p.slice(1)).join(' ')

export interface EventoAnterior<T> { id: string; de: string; ate: string; itens: T[] }

/** Eventos que já acabaram, do mais recente ao mais antigo, com os itens que passam no `filtro`. */
export function eventosAnteriores<T extends Periodo & { evento?: string | null }>(itens: T[], filtro: (i: T) => boolean, agora = Date.now()): EventoAnterior<T>[] {
  const eventos = new Map<string, EventoAnterior<T>>()
  for (const i of itens) {
    if (!i.evento || !i.disponivelAte || !(agora > Date.parse(i.disponivelAte)) || !filtro(i)) continue
    const de = i.disponivelDe ?? ''
    const e = eventos.get(i.evento)
    if (!e) {
      eventos.set(i.evento, { id: i.evento, de, ate: i.disponivelAte, itens: [i] })
      continue
    }
    e.itens.push(i)
    if (de && (!e.de || Date.parse(de) < Date.parse(e.de))) e.de = de
    if (Date.parse(i.disponivelAte) > Date.parse(e.ate)) e.ate = i.disponivelAte
  }
  return [...eventos.values()].sort((a, b) => Date.parse(b.ate) - Date.parse(a.ate))
}

/** O evento aberto que acaba antes, com os itens que passam no `filtro`; nulo se não há nenhum. */
export function eventoAberto<T extends Periodo & { evento?: string | null }>(itens: T[], filtro: (i: T) => boolean, agora = Date.now()): { id: string; ate: string; itens: T[] } | null {
  const abertos = itens.filter((i) => i.evento && i.disponivelAte && noPeriodo(i, agora) && filtro(i))
  const [primeiro] = [...abertos].sort((a, b) => Date.parse(a.disponivelAte!) - Date.parse(b.disponivelAte!))
  if (!primeiro) return null
  return { id: primeiro.evento!, ate: primeiro.disponivelAte!, itens: abertos.filter((i) => i.evento === primeiro.evento) }
}

/** Itens que precisam de miniatura agora: os da aba e, só com a linha aberta, os dos eventos anteriores. */
export const itensNaTela = <T>(daAba: T[], anteriores: EventoAnterior<T>[], abertos: boolean): T[] =>
  abertos ? [...daAba, ...anteriores.flatMap((e) => e.itens)] : daAba
