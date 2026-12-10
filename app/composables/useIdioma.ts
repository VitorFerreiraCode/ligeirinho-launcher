// Idioma da interface: português (padrão) ou inglês.
//
// Estilo gettext: a chave é o próprio texto em português, então o código continua legível e o
// que faltar traduzir aparece em português em vez de quebrar. Partes que mudam vão como
// `{nome}` no texto e o valor no segundo argumento ({ n: 3 }). Dicionários em app/i18n/en/*.ts (um por tela,
// juntados aqui). `pnpm i18n` lista o que falta (scripts/i18n-faltando.mjs).

export type Idioma = 'pt' | 'en'

const CHAVE = 'ligeirinho.idioma'

const arquivos = import.meta.glob<{ default: Record<string, string> }>('../i18n/en/*.ts', { eager: true })
const EN: Record<string, string> = Object.assign({}, ...Object.values(arquivos).map((m) => m.default))

function inicial(): Idioma {
  if (typeof localStorage !== 'undefined') {
    const salvo = localStorage.getItem(CHAVE)
    if (salvo === 'pt' || salvo === 'en') return salvo
  }
  // Primeira vez: o idioma do sistema (qualquer português fica em português).
  return typeof navigator !== 'undefined' && !navigator.language.toLowerCase().startsWith('pt') ? 'en' : 'pt'
}

export const useIdioma = () => useState<Idioma>('idioma', inicial)

export function trocarIdioma(i: Idioma) {
  useIdioma().value = i
  localStorage.setItem(CHAVE, i)
  document.documentElement.lang = i === 'en' ? 'en' : 'pt-BR'
}

/** Texto no idioma escolhido. Sem tradução, fica o português. */
export function t(pt: string, vars?: Record<string, string | number>): string {
  const texto = useIdioma().value === 'en' ? (EN[pt] ?? pt) : pt
  return vars ? texto.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : texto
}

/**
 * Marca um texto para tradução sem traduzir agora (listas fixas, rótulos guardados em dados).
 * Na hora de mostrar, passe por `t()`. O verificador acha os dois.
 */
export const _t = (pt: string) => pt

/** Para datas e números: 'pt-BR' ou 'en-US'. */
export const localidade = () => (useIdioma().value === 'en' ? 'en-US' : 'pt-BR')
