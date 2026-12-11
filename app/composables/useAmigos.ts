// Amigos e presença (API do Ligeirinho, mesmo login dos cosméticos).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { useJogo } from '~/composables/useJogo'

export interface PresencaModpack {
  fonte: 'modrinth' | 'curseforge' | 'ligeirinho' | 'local'
  id: string
  versao: string | null
  nome: string
}
export interface PresencaInstancia {
  nome: string
  icone: string | null
  modpack: PresencaModpack | null
  minecraft: string
  loader: string | null
}
export interface PresencaMundo {
  tipo: 'servidor' | 'singleplayer'
  endereco: string | null
  nome: string | null
  icone: string | null
}
export interface Presenca {
  online: boolean
  jogando: boolean
  instancia: PresencaInstancia | null
  mundo: PresencaMundo | null
  desde: string | null
}
export interface Amigo {
  uuid: string
  nome: string
  online: boolean
  /** Ausente em API antiga: o amigo conta como offline. */
  presenca?: Presenca | null
  status: 'launcher' | 'jogando' | null
  instancia: string | null
  servidor: string | null
  desde: string | null
}
export interface Compativel {
  id: string
  nome: string
  versao: string
  loader: string
  mesmaVersao: boolean
}
export interface EntrarSessao {
  instancias: Compativel[]
  instalar: string | null
}
export interface PedidoAmizade {
  uuid: string
  nome: string
  em: string
}
export interface ListaAmigos {
  amigos: Amigo[]
  recebidos: PedidoAmizade[]
  enviados: PedidoAmizade[]
}

export const useAmigos = () => useState<ListaAmigos | null>('amigos', () => null)
export const useErroAmigos = () => useState('amigos-erro', () => '')

export async function carregarAmigos() {
  if (!noTauri()) return
  const lista = useAmigos()
  const erro = useErroAmigos()
  try {
    const l = await invoke<ListaAmigos>('amigos_listar')
    for (const a of l.amigos) {
      if (a.presenca) {
        a.online = a.presenca.online
        a.status = a.presenca.jogando ? 'jogando' : a.presenca.online ? 'launcher' : null
      }
    }
    l.amigos.sort((a, b) => Number(b.online) - Number(a.online) || a.nome.localeCompare(b.nome))
    lista.value = l
    erro.value = ''
  } catch (e) {
    erro.value = String(e)
  }
}

/** Só o host: a porta nunca aparece na tela. */
export function soHost(endereco: string) {
  const m = /^(.*):(\d+)$/.exec(endereco)
  return m && !m[1]!.includes(':') ? m[1]! : endereco
}

/** O que o amigo está jogando, quando a presença traz instância. */
export function jogandoDe(a: Amigo) {
  const p = a.presenca
  return a.online && p?.jogando && p.instancia ? p : null
}

export function textoAmigo(a: Amigo) {
  if (!a.online) return 'Offline'
  const p = jogandoDe(a)
  if (p?.instancia) {
    const nome = p.instancia.modpack?.nome ?? p.instancia.nome
    const onde = p.mundo?.tipo === 'servidor' ? (p.mundo.nome ?? (p.mundo.endereco ? soHost(p.mundo.endereco) : null)) : p.mundo ? t('Singleplayer') : null
    return onde ? t('Jogando {instancia} · {servidor}', { instancia: nome, servidor: onde }) : t('Jogando {instancia}', { instancia: nome })
  }
  if (a.status === 'jogando') {
    if (a.servidor) return t('Jogando {instancia} · {servidor}', { instancia: a.instancia ?? '', servidor: a.servidor })
    return a.instancia ? t('Jogando {instancia}', { instancia: a.instancia }) : t('Jogando')
  }
  return t('No launcher')
}


/** Instâncias locais que servem para entrar na sessão do amigo (e o projeto a instalar, se não houver). */
export const procurarSessao = (alvo: PresencaInstancia) => invoke<EntrarSessao>('sessao_amigo_procurar', { alvo })

/** Abre a instância já conectando no servidor do amigo; a tela de jogo mostra o progresso. */
export async function entrarNaSessao(instanciaId: string, endereco: string) {
  const estado = useJogo()
  estado.value = { ...estado.value, fase: 'preparando', instancia: instanciaId, etapa: 'versao', feitos: 0, total: 0, mensagem: '', log: [], crash: null }
  try {
    await invoke('sessao_amigo_entrar', { instanciaId, endereco })
  } catch (e) {
    estado.value = { ...estado.value, fase: 'falhou', mensagem: String(e) }
    throw e
  }
}

// Skins dos amigos (cabeça na lista). Cache por sessão; o núcleo também guarda por 6 h.
const skins = reactive(new Map<string, string | null>())
/** URL da skin do jogador, ou null enquanto busca / sem skin. Busca uma vez por UUID. */
export function skinDe(uuid: string): string | null {
  if (!skins.has(uuid)) {
    skins.set(uuid, null)
    if (noTauri()) void invoke<string | null>('skin_de', { uuid }).then((u) => skins.set(uuid, u)).catch(() => {})
  }
  return skins.get(uuid) ?? null
}
