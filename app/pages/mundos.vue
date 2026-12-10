<script setup lang="ts">
// Mundos de cada instância e os backups deles (automáticos antes de jogar, e manuais).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias, rotuloInstancia, useInstancias } from '~/composables/useInstancias'
import { useJogo } from '~/composables/useJogo'

interface Mundo {
  pasta: string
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
const instancia = ref('pvp-classico')
const mundos = ref<Mundo[]>([])
const carregando = ref(false)
const erro = ref('')
const aviso = ref('')
const aberto = ref<string | null>(null)
const backups = ref<Backup[]>([])
const trabalhando = ref<string | null>(null)
const confirmar = ref<{ tipo: 'restaurar' | 'apagar'; mundo: string; backup: Backup } | null>(null)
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
    mundos.value = await invoke<Mundo[]>('backup_mundos', { instancia: instancia.value })
    if (aberto.value) await abrir(aberto.value, true)
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

async function abrir(mundo: string, manter = false) {
  if (aberto.value === mundo && !manter) {
    aberto.value = null
    return
  }
  aberto.value = mundo
  backups.value = await invoke<Backup[]>('backup_listar', { instancia: instancia.value, mundo }).catch(() => [])
}

async function fazerBackup(mundo: string) {
  trabalhando.value = mundo
  erro.value = ''
  try {
    await invoke('backup_criar', { instancia: instancia.value, mundo })
    aviso.value = t('Backup de "{mundo}" feito.', { mundo })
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
  trabalhando.value = c.mundo
  erro.value = ''
  try {
    if (c.tipo === 'restaurar') {
      await invoke('backup_restaurar', { instancia: instancia.value, mundo: c.mundo, arquivo: c.backup.arquivo })
      aviso.value = t('"{mundo}" voltou para {data}. O mundo de antes ficou guardado num backup.', { mundo: c.mundo, data: data(c.backup.data) })
    } else {
      await invoke('backup_apagar', { instancia: instancia.value, mundo: c.mundo, arquivo: c.backup.arquivo })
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
  <Cabecalho :titulo="t('Mundos')" :sub="t('Seus mundos de cada instância. Antes de abrir o jogo, o launcher faz um backup dos que mudaram (um por dia).')" />

  <div class="topo">
    <label class="escolher">
      <span class="apagado">{{ t('Instância') }}</span>
      <select v-model="instancia">
        <option v-for="i in instancias" :key="i.id" :value="i.id">{{ rotuloInstancia(i) }}</option>
      </select>
    </label>
    <button type="button" class="botao-2" :disabled="!noApp" @click="invoke('backup_abrir_pasta', { instancia })">{{ t('Abrir pasta dos backups') }}</button>
  </div>

  <p v-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os mundos.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

  <section v-if="noApp && !carregando && !mundos.length" class="cartao vazio">
    <h2 class="titulo">{{ t('Nenhum mundo ainda') }}</h2>
    <p class="apagado">{{ t('Crie um mundo em Um jogador e ele aparece aqui, com backup automático.') }}</p>
  </section>

  <section v-for="m in mundos" :key="m.pasta" class="cartao mundo">
    <div class="linha">
      <div class="info">
        <h2 class="nome">{{ m.pasta }}</h2>
        <span class="apagado">{{ tamanho(m.tamanho) }} · {{ t('jogado em {data}', { data: data(m.modificado) }) }} · {{ t('último backup: {data}', { data: data(m.ultimoBackup) }) }}</span>
      </div>
      <div class="acoes">
        <button type="button" class="botao-2" :disabled="trabalhando === m.pasta" @click="fazerBackup(m.pasta)">
          {{ trabalhando === m.pasta ? t('Fazendo backup…') : t('Fazer backup') }}
        </button>
        <button type="button" class="botao-2" :aria-expanded="aberto === m.pasta" @click="abrir(m.pasta)">
          {{ t('Backups ({n})', { n: m.backups }) }}
        </button>
      </div>
    </div>
    <ul v-if="aberto === m.pasta" class="backups">
      <li v-if="!backups.length" class="apagado">{{ t('Nenhum backup deste mundo ainda.') }}</li>
      <li v-for="b in backups" :key="b.arquivo">
        <span>{{ data(b.data) }}</span>
        <span class="etiqueta" :class="b.motivo">{{ t(MOTIVOS[b.motivo]) }}</span>
        <span class="apagado">{{ tamanho(b.tamanho) }}</span>
        <span class="espaco" />
        <button type="button" class="link" :disabled="jogo.fase === 'rodando'" @click="confirmar = { tipo: 'restaurar', mundo: m.pasta, backup: b }">{{ t('Restaurar') }}</button>
        <button type="button" class="link perigo" @click="confirmar = { tipo: 'apagar', mundo: m.pasta, backup: b }">{{ t('Apagar') }}</button>
      </li>
    </ul>
  </section>

  <Modal :aberto="!!confirmar" :titulo="confirmar?.tipo === 'restaurar' ? t('Restaurar o mundo?') : t('Apagar o backup?')" @fechar="confirmar = null">
    <p v-if="confirmar?.tipo === 'restaurar'">
      {{ t('"{mundo}" volta a ficar como estava em {data}. O mundo de agora não se perde: ele vira um backup "Antes de restaurar".', { mundo: confirmar.mundo, data: data(confirmar.backup.data) }) }}
    </p>
    <p v-else-if="confirmar">{{ t('O backup de {data} de "{mundo}" será apagado. O mundo não muda.', { mundo: confirmar.mundo, data: data(confirmar.backup.data) }) }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="confirmar = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" @click="executar()">{{ confirmar?.tipo === 'restaurar' ? t('Restaurar') : t('Apagar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.topo { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.escolher { display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
select { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 9px 12px; font: inherit; font-size: 14px; min-width: 280px; }
.vazio, .mundo { padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; }
.vazio h2 { margin: 0; font-size: 20px; }
.linha { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.info { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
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
