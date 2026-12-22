// Java e memória por instância e os Javas do computador (crates/core/src/javas.rs e instancias.rs).
import { invoke } from '@tauri-apps/api/core'
import type { Faixa } from '~/lib/java'

/** Um Java achado no computador ou escolhido pelo jogador. */
export interface JavaEncontrado {
  caminho: string
  maior: number
  versao: string
  fornecedor: string | null
  /** `JAVA_HOME`, `PATH`, `sistema`, `ligeirinho` ou `escolhido`. */
  origem: string
}

/** O Java que vai abrir a instância. */
export type EscolhaJava =
  | { tipo: 'automatico'; maior: number; recusado: { caminho: string; maior: number | null } | null }
  | { tipo: 'proprio'; caminho: string; maior: number; versao: string; de: 'instancia' | 'global' }

/** Memória, Java e argumentos só da instância (`jvm-ligeirinho.json`). */
export interface AjustesJvm {
  memoriaMb: number | null
  memoriaMinMb: number | null
  java: string | null
  jvmExtra: string
}

export interface InfoJvm {
  ajustes: AjustesJvm
  memoriaTotalMb: number
  recomendadaMb: number
  memoriaGlobalMb: number | null
  memoriaMinGlobalMb: number | null
  javaPedido: number
  faixa: Faixa
  escolha: EscolhaJava
  fonteAutomatica: 'mojang' | 'adoptium'
}

/** Javas do computador (o núcleo guarda a lista por 5 minutos; `forcar` procura de novo). */
export const detectarJavas = (forcar = false) => invoke<JavaEncontrado[]>('java_detectar', { forcar })
/** Confere um caminho digitado: devolve o Java ou rejeita com o motivo. */
export const inspecionarJava = (caminho: string) => invoke<JavaEncontrado>('java_inspecionar', { caminho })
export const lerJvm = (id: string) => invoke<InfoJvm>('instancias_jvm', { id })
export const gravarJvm = (id: string, ajustes: AjustesJvm) => invoke<InfoJvm>('instancias_jvm_gravar', { id, ajustes })

/** "Java 8", "Java 8 a 16", "Java 17 ou mais novo". */
export function textoFaixa(f: Faixa): string {
  if (f.maximo === f.minimo) return t('Java {n}', { n: f.minimo })
  if (f.maximo == null) return t('Java {n} ou mais novo', { n: f.minimo })
  return t('Java {de} a {ate}', { de: f.minimo, ate: f.maximo })
}

/** De onde veio o Java, para a lista. */
export function textoOrigem(origem: string): string {
  if (origem === 'ligeirinho') return t('baixado pelo Ligeirinho')
  if (origem === 'JAVA_HOME' || origem === 'PATH') return origem
  return t('instalado no computador')
}

/** "Automático: Java 21 da Mojang" ou o Java escolhido. */
export function textoEscolha(i: InfoJvm): string {
  const e = i.escolha
  if (e.tipo === 'proprio') {
    return e.de === 'instancia'
      ? t('Java {n} escolhido para esta instância', { n: e.maior })
      : t('Java {n} escolhido nas Configurações', { n: e.maior })
  }
  return i.fonteAutomatica === 'adoptium'
    ? t('Automático: Java {n} do Adoptium', { n: e.maior })
    : t('Automático: Java {n} da Mojang', { n: e.maior })
}

/** Por que o Java escolhido não vai ser usado (null = vai). */
export function textoRecusa(i: InfoJvm): string | null {
  const e = i.escolha
  if (e.tipo !== 'automatico' || !e.recusado) return null
  return e.recusado.maior == null
    ? t('O Java escolhido ({caminho}) não foi encontrado. O jogo abre com o automático.', { caminho: e.recusado.caminho })
    : t('O Java escolhido é o Java {n}, mas esta instância precisa de {faixa}. O jogo abre com o automático.', { n: e.recusado.maior, faixa: textoFaixa(i.faixa) })
}
