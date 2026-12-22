// Jogar junto: o código da sala e o convite que leva ele (sem Nuxt, para testar).

/** Código no formato da API: maiúsculas, sem espaços nem hífen. */
export const normalizarCodigo = (c: string) => c.toUpperCase().replace(/[\s-]/g, '')

/** 6 letras e números, sem I, L, O, 0 e 1 (que se confundem ao ditar). */
export const codigoValido = (c: string) => /^[ABCDEFGHJKMNPQRSTUVWXYZ23456789]{6}$/.test(c)

/** Código da sala num convite (o servidor do convite é `sala-<código>.ligeirinho.invalid`). */
export function salaDoConvite(servidor: string): string | null {
  const m = /^sala-([a-z0-9]{6})\.ligeirinho\.invalid$/i.exec(servidor)
  const c = m ? m[1]!.toUpperCase() : null
  return c && codigoValido(c) ? c : null
}
