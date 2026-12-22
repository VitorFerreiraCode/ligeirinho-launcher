// Crash Doctor na tela: título e sugestão do diagnóstico que o núcleo mandou (crash/doutor.rs).
// Sem Nuxt nem Tauri, para testar direto: quem chama passa o `t` do idioma.

export type Problema =
  | 'modComErro' | 'mixin' | 'dependenciaFaltando' | 'versaoDeMod' | 'versaoDoJogo' | 'incompativeis'
  | 'duplicado' | 'loaderErrado' | 'memoriaPouca' | 'memoriaDemais' | 'javaErrado' | 'driverDeVideo'

export interface ModCulpado {
  nome: string
  id: string | null
  /** Jar em mods/ (com .disabled se já estiver desligado); null quando não achou o arquivo. */
  arquivo: string | null
  versao: string | null
  ativo: boolean
}

export interface Diagnostico {
  problema: Problema
  confianca: 'alta' | 'media'
  culpados: ModCulpado[]
  requisitos: string[]
  java: number | null
  evidencias: string[]
  sugestao: string
}

type T = (pt: string, vars?: Record<string, string | number>) => string

/** O mod do launcher: não dá para desativar pela tela. */
export const MOD_LIGEIRINHO = 'ligeirinho.jar'

export function titulo(p: Problema, t: T): string {
  switch (p) {
    case 'modComErro': return t('Um mod deu erro')
    case 'mixin': return t('Um mod não combina com o jogo')
    case 'dependenciaFaltando': return t('Falta um mod que outro precisa')
    case 'versaoDeMod': return t('Versões de mods que não combinam')
    case 'versaoDoJogo': return t('Mod de outra versão do Minecraft')
    case 'incompativeis': return t('Mods que não funcionam juntos')
    case 'duplicado': return t('Mod instalado duas vezes')
    case 'loaderErrado': return t('Mod de outro loader')
    case 'memoriaPouca': return t('Faltou memória')
    case 'memoriaDemais': return t('Memória demais para o PC')
    case 'javaErrado': return t('Java errado')
    case 'driverDeVideo': return t('Problema no driver de vídeo')
  }
}

/** "a", "a e b", "a, b e c". */
export function lista(nomes: string[], t: T): string {
  if (nomes.length <= 1) return nomes[0] ?? ''
  return t('{inicio} e {ultimo}', { inicio: nomes.slice(0, -1).join(', '), ultimo: nomes[nomes.length - 1]! })
}

/** O que fazer, no idioma da tela (a mesma lógica da `sugestao` do núcleo). */
export function sugestao(d: Diagnostico, versaoJogo: string, t: T): string {
  const nomes = d.culpados.map((c) => c.nome)
  const varios = nomes.length > 1
  const mods = nomes.length ? lista(nomes, t) : t('o mod')
  const mod = nomes[0] ?? t('o mod')
  const faltando = lista(d.requisitos, t)
  switch (d.problema) {
    case 'modComErro': return t('Desative {mod} e tente de novo. Se o jogo abrir, atualize {mod} ou avise o autor.', { mod })
    case 'mixin': return t('{mod} não combina com esta versão do jogo ou com outro mod. Atualize {mod} ou desative e tente de novo.', { mod })
    case 'dependenciaFaltando': return varios
      ? t('Instale {faltando}, que {mods} precisam.', { faltando, mods })
      : t('Instale {faltando}, que {mods} precisa.', { faltando, mods })
    case 'versaoDeMod': return t('Atualize {mods}: precisa de outra versão de {faltando}.', { mods, faltando })
    case 'versaoDoJogo': return varios
      ? t('{mods} são de outra versão do Minecraft. Troque por uma versão para {versao} ou desative.', { mods, versao: versaoJogo })
      : t('{mods} é de outra versão do Minecraft. Troque por uma versão para {versao} ou desative.', { mods, versao: versaoJogo })
    case 'incompativeis': return t('{mods} não funcionam juntos. Remova um dos dois.', { mods })
    case 'duplicado': return t('{mod} está instalado mais de uma vez. Remova um dos arquivos.', { mod })
    case 'loaderErrado': return varios
      ? t('{mods} são de outro loader ou de outra versão do jogo. Desative e instale a versão certa.', { mods })
      : t('{mods} é de outro loader ou de outra versão do jogo. Desative e instale a versão certa.', { mods })
    case 'memoriaPouca': return t('O jogo ficou sem memória. Aumente a memória da instância.')
    case 'memoriaDemais': return t('O Java não conseguiu reservar a memória pedida. Diminua a memória da instância ou feche outros programas.')
    case 'javaErrado':
      if (d.java && nomes.length) return t('{mod} precisa do Java {java}: deve ser de outra versão do jogo. Troque ou desative.', { mod, java: d.java })
      if (d.java) return t('Este jogo precisa do Java {java}. Escolha o Java {java} nas configurações da instância.', { java: d.java })
      return t('A versão do Java não serve para este jogo. Use o Java automático da instância.')
    case 'driverDeVideo': return faltando
      ? t('O driver de vídeo ({fabricante}) falhou. Atualize o driver da placa de vídeo.', { fabricante: faltando })
      : t('O driver de vídeo falhou. Atualize o driver da placa de vídeo.')
  }
}

/** Dá para desligar pela tela: o jar foi achado, está ligado e não é o do launcher. */
export const desativavel = (c: ModCulpado) => !!c.arquivo && c.ativo && c.arquivo !== MOD_LIGEIRINHO

/** Os requisitos são mods para procurar e instalar (e não versão do jogo nem fabricante). */
export const requisitosSaoMods = (d: Diagnostico) => d.problema === 'dependenciaFaltando'
