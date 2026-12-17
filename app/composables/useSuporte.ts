import { invoke } from '@tauri-apps/api/core'

export interface Bug {
  titulo: string
  descricao: string
  onde: 'launcher' | 'jogo'
  /** Imagem em data URL. */
  print: string | null
  enviarLog: boolean
}

/** Janela "Relatar um bug" aberta ou não. */
export const useRelatarBug = () => useState('relatar-bug', () => false)

export const relatarBug = (bug: Bug) => invoke<void>('bug_relatar', { bug })

export const PRINT_TIPOS = ['image/png', 'image/jpeg', 'image/webp']
const PRINT_MAX = 8 * 1024 * 1024

/** Lê a imagem escolhida como data URL. O erro já vem pronto para a tela. */
export async function lerPrint(f: File): Promise<string> {
  if (!PRINT_TIPOS.includes(f.type)) throw t('O print precisa ser uma imagem PNG, JPG ou WebP.')
  if (f.size > PRINT_MAX) throw t('O print passou de 8 MB.')
  return new Promise((ok, falhou) => {
    const leitor = new FileReader()
    leitor.onload = () => ok(String(leitor.result))
    leitor.onerror = () => falhou(t('Não deu para ler a imagem.'))
    leitor.readAsDataURL(f)
  })
}
