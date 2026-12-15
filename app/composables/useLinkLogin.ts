// Link do login que espera o navegador (Discord e Microsoft). O núcleo manda pelo evento
// `login-link`, e manda de novo com a falha se o navegador não abrir.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type OrigemLogin = 'discord' | 'microsoft'

interface LinkLogin {
  origem: OrigemLogin
  url: string
  falha: string | null
}

export const useLinkLogin = () => useState<Partial<Record<OrigemLogin, LinkLogin>>>('link-login', () => ({}))

/** Roda o login guardando o link dele enquanto espera. */
export async function comLinkLogin<T>(origem: OrigemLogin, login: () => Promise<T>): Promise<T> {
  const links = useLinkLogin()
  const parar = await listen<LinkLogin>('login-link', ({ payload }) => {
    if (payload.origem === origem) links.value[origem] = payload
  })
  try {
    return await login()
  } finally {
    parar()
    links.value[origem] = undefined
  }
}

export const abrirLinkLogin = (origem: OrigemLogin) => invoke<void>('login_link_abrir', { origem })
