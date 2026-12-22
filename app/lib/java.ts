// Java e memória: contas puras (sem Nuxt nem Tauri), para testar direto.

/** Versões do Java com que a instância abre (crates/core/src/javas.rs). Sem `maximo` = qualquer mais nova. */
export interface Faixa { minimo: number; maximo: number | null }

export const aceita = (f: Faixa, maior: number) => maior >= f.minimo && (f.maximo == null || maior <= f.maximo)


/** Opções da memória inicial (-Xms) em MB: 512 MB, 1 GB, 2 GB… até `maxMb`. */
export function opcoesMinima(maxMb: number): number[] {
  const l = [512, 1024, 2048, 3072, 4096, 6144, 8192, 12288, 16384].filter((mb) => mb <= maxMb)
  return l.length ? l : [Math.max(256, Math.min(512, maxMb))]
}

/** Uma opção a mais quando o valor salvo não está na lista (arquivo editado à mão). */
export function comValorAtual(opcoes: number[], atual: number | null | undefined): number[] {
  return atual == null || opcoes.includes(atual) ? opcoes : [...opcoes, atual].sort((a, b) => a - b)
}

/** Caminho longo cortado no meio, para caber na linha: "/usr/lib/…/bin/java". */
export function caminhoCurto(c: string, max = 48): string {
  if (c.length <= max) return c
  const metade = Math.floor((max - 1) / 2)
  return `${c.slice(0, metade)}…${c.slice(c.length - metade)}`
}
