// Período dos itens de evento. Sem Nuxt nem Tauri, para testar direto.

export interface Periodo {
  /** ISO 8601 com fuso; nulo = sem limite. */
  disponivelDe?: string | null
  disponivelAte?: string | null
}

/** Se o item está no período dele. Data ilegível não esconde o item: a API é quem decide. */
export const noPeriodo = (i: Periodo, agora = Date.now()) =>
  !(i.disponivelDe && agora < Date.parse(i.disponivelDe)) && !(i.disponivelAte && agora > Date.parse(i.disponivelAte))
