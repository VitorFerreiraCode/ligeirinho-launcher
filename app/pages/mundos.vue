<script setup lang="ts">
// Mundos de todas as instâncias (filtro opcional) e os backups deles (automáticos antes de jogar, e manuais).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias, haQuanto, nomeInstancia, rotuloInstancia, useInstancias } from '~/composables/useInstancias'
import { useJogo } from '~/composables/useJogo'

interface Mundo {
  pasta: string
  nome: string
  icone: string | null
  instancia: string
  tamanho: number
  modificado: string | null
  backups: number
  ultimoBackup: string | null
}
interface Backup {
  arquivo: string
  data: string
  motivo: 'manual' | 'automatico' | 'antes-de-restaurar'
  tamanho: number
}

const instancias = useInstancias()
const jogo = useJogo()
const TODAS = 'todas'
const rota = useRoute()
const instancia = ref(typeof rota.query.instancia === 'string' ? rota.query.instancia : TODAS)
const filtro = computed(() => [{ valor: TODAS, rotulo: t('Todas as instâncias') }, ...instancias.value.map((i) => ({ valor: i.id, rotulo: rotuloInstancia(i) }))])
const instanciaDe = (id: string) => instancias.value.find((i) => i.id === id)
/** Chave de um mundo: a mesma pasta pode existir em duas instâncias. */
const chave = (m: { instancia: string; pasta: string }) => `${m.instancia}/${m.pasta}`
const mundos = ref<Mundo[]>([])
const carregando = ref(false)
const erro = ref('')
const aviso = ref('')
const aberto = ref<string | null>(null)
const backups = ref<Backup[]>([])
const trabalhando = ref<string | null>(null)
const confirmar = ref<{ tipo: 'restaurar' | 'apagar'; mundo: Mundo; backup: Backup } | null>(null)
const noApp = ref(false)

const MOTIVOS: Record<Backup['motivo'], string> = {
  manual: _t('Manual'),
  automatico: _t('Automático'),
  'antes-de-restaurar': _t('Antes de restaurar'),
}

async function carregar() {
  if (!noApp.value) return
  carregando.value = true
  erro.value = ''
  try {
    mundos.value = instancia.value === TODAS ? await invoke<Mundo[]>('backup_mundos_todos') : await invoke<Mundo[]>('backup_mundos', { instancia: instancia.value })
    const ainda = mundos.value.find((m) => chave(m) === aberto.value)
    if (ainda) await abrir(ainda, true)
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

async function abrir(m: Mundo, manter = false) {
  if (aberto.value === chave(m) && !manter) {
    aberto.value = null
    return
  }
  aberto.value = chave(m)
  backups.value = await invoke<Backup[]>('backup_listar', { instancia: m.instancia, mundo: m.pasta }).catch(() => [])
}

async function fazerBackup(m: Mundo) {
  trabalhando.value = chave(m)
  erro.value = ''
  try {
    await invoke('backup_criar', { instancia: m.instancia, mundo: m.pasta })
    aviso.value = t('Backup de "{mundo}" feito.', { mundo: m.nome })
    await carregar()
  } catch (e) {
    erro.value = String(e)
  } finally {
    trabalhando.value = null
  }
}

async function executar() {
  const c = confirmar.value
  if (!c) return
  confirmar.value = null
  trabalhando.value = chave(c.mundo)
  erro.value = ''
  try {
    if (c.tipo === 'restaurar') {
      await invoke('backup_restaurar', { instancia: c.mundo.instancia, mundo: c.mundo.pasta, arquivo: c.backup.arquivo })
      aviso.value = t('"{mundo}" voltou para {data}. O mundo de antes ficou guardado num backup.', { mundo: c.mundo.nome, data: data(c.backup.data) })
    } else {
      await invoke('backup_apagar', { instancia: c.mundo.instancia, mundo: c.mundo.pasta, arquivo: c.backup.arquivo })
    }
    await carregar()
  } catch (e) {
    erro.value = String(e)
  } finally {
    trabalhando.value = null
  }
}

const data = (iso: string | null) => (iso ? new Date(iso).toLocaleString(localidade(), { dateStyle: 'short', timeStyle: 'short' }) : t('nunca'))
const tamanho = (b: number) => (b > 1024 * 1024 * 1024 ? `${(b / 1024 ** 3).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1024 / 1024))} MB`)

watch(instancia, () => {
  aberto.value = null
  aviso.value = ''
  void carregar()
})
onMounted(async () => {
  noApp.value = noTauri()
  await carregarInstancias().catch(() => {})
  await carregar()
})
</script>

<template>
  <Cabecalho :titulo="t('Mundos')" :sub="t('Todos os mundos, o jogado por último primeiro. Backup automático antes de jogar.')" />

  <div class="topo">
    <label class="escolher">
      <span class="apagado">{{ t('Instância') }}</span>
      <Seletor v-model="instancia" :opcoes="filtro" />
    </label>
    <button v-if="instancia !== TODAS" type="button" class="botao-2" :disabled="!noApp" @click="invoke('backup_abrir_pasta', { instancia })">{{ t('Abrir pasta dos backups') }}</button>
  </div>

  <p v-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os mundos.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

  <section v-if="noApp && !carregando && !mundos.length" class="cartao vazio">
    <h2 class="titulo">{{ t('Nenhum mundo ainda') }}</h2>
    <p class="apagado">{{ t('Crie um mundo em Um jogador e ele aparece aqui, com backup automático.') }}</p>
  </section>

  <section v-for="(m, n) in mundos" :key="chave(m)" class="cartao mundo">
    <div class="linha">
      <img v-if="m.icone" class="foto" :src="m.icone" alt="" width="72" height="72">
      <div v-else class="foto sem-foto" :title="t('A foto aparece depois de sair do mundo pelo menu do jogo.')">
        <IconeInstancia :icone="instanciaDe(m.instancia)?.icone ?? 'bloco:grama'" :dados="instanciaDe(m.instancia)?.iconeDados" :tamanho="40" />
      </div>
      <div class="info">
        <div class="nome-linha">
          <h2 class="nome">{{ m.nome }}</h2>
          <span v-if="n === 0 && m.modificado" class="chip destaque">{{ t('Jogado por último') }}</span>
        </div>
        <span class="instancia">
          {{ instanciaDe(m.instancia) ? nomeInstancia(instanciaDe(m.instancia)!) : m.instancia }}
          <span class="apagado">· {{ instanciaDe(m.instancia)?.versao }}</span>
        </span>
        <span class="apagado">{{ tamanho(m.tamanho) }} · {{ m.modificado ? haQuanto(m.modificado) : t('nunca') }} · {{ t('último backup: {data}', { data: data(m.ultimoBackup) }) }}</span>
      </div>
      <div class="acoes">
        <button type="button" class="botao-2" :disabled="trabalhando === chave(m)" @click="fazerBackup(m)">
          {{ trabalhando === chave(m) ? t('Fazendo backup…') : t('Fazer backup') }}
        </button>
        <button type="button" class="botao-2" :aria-expanded="aberto === chave(m)" @click="abrir(m)">
          {{ t('Backups ({n})', { n: m.backups }) }}
        </button>
      </div>
    </div>
    <ul v-if="aberto === chave(m)" class="backups">
      <li v-if="!backups.length" class="apagado">{{ t('Nenhum backup deste mundo ainda.') }}</li>
      <li v-for="b in backups" :key="b.arquivo">
        <span>{{ data(b.data) }}</span>
        <span class="etiqueta" :class="b.motivo">{{ t(MOTIVOS[b.motivo]) }}</span>
        <span class="apagado">{{ tamanho(b.tamanho) }}</span>
        <span class="espaco" />
        <button type="button" class="link" :disabled="jogo.fase === 'rodando'" @click="confirmar = { tipo: 'restaurar', mundo: m, backup: b }">{{ t('Restaurar') }}</button>
        <button type="button" class="link perigo" @click="confirmar = { tipo: 'apagar', mundo: m, backup: b }">{{ t('Apagar') }}</button>
      </li>
    </ul>
  </section>

  <Modal :aberto="!!confirmar" :titulo="confirmar?.tipo === 'restaurar' ? t('Restaurar o mundo?') : t('Apagar o backup?')" @fechar="confirmar = null">
    <p v-if="confirmar?.tipo === 'restaurar'">
      {{ t('"{mundo}" volta a ficar como estava em {data}. O mundo de agora não se perde: ele vira um backup "Antes de restaurar".', { mundo: confirmar.mundo.nome, data: data(confirmar.backup.data) }) }}
    </p>
    <p v-else-if="confirmar">{{ t('O backup de {data} de "{mundo}" será apagado. O mundo não muda.', { mundo: confirmar.mundo.nome, data: data(confirmar.backup.data) }) }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="confirmar = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" @click="executar()">{{ confirmar?.tipo === 'restaurar' ? t('Restaurar') : t('Apagar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.topo { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.escolher { display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
.vazio, .mundo { padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; }
.vazio h2 { margin: 0; font-size: 20px; }
.linha { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.info { display: flex; flex-direction: column; gap: 4px; min-width: 0; flex: 1; }
.foto { width: 72px; height: 72px; flex: none; image-rendering: pixelated; object-fit: cover; border: 1px solid var(--borda); }
.sem-foto { display: grid; place-items: center; background: var(--superficie-2); }
.nome-linha { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.instancia { font-size: 14px; }
.chip { font-size: 12px; padding: 2px 8px; background: #221d2e; color: var(--lilas-claro); }
.chip.destaque { background: rgba(124, 58, 237, 0.25); }
.nome { margin: 0; font-size: 17px; font-weight: 700; word-break: break-word; }
.info span { font-size: 13px; }
.acoes { display: flex; gap: 8px; }
.backups { list-style: none; margin: 0; padding: 12px 0 0; border-top: 1px solid var(--borda); display: flex; flex-direction: column; gap: 8px; }
.backups li { display: flex; align-items: center; gap: 12px; font-size: 14px; }
.espaco { flex: 1; }
.etiqueta { font-size: 12px; padding: 2px 8px; background: var(--superficie-2); border: 1px solid var(--borda); }
.etiqueta.manual { color: var(--lilas-claro); border-color: rgba(167, 139, 250, 0.4); }
.etiqueta.antes-de-restaurar { color: #fcd34d; border-color: rgba(252, 211, 77, 0.35); }
.link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 14px; }
.link:disabled { opacity: 0.4; cursor: default; }
.perigo { color: #fca5a5; }
.erro { color: #fca5a5; margin: 0; }
.ok { color: #86efac; margin: 0; }
</style>
