<script setup lang="ts">
// Visualizador de logs: sessão atual, logs/ e crash-reports/ de cada instância, com filtro,
// copiar e link no mclo.gs (só depois de confirmar; token, pasta pessoal e IPs saem antes).
import { invoke } from '@tauri-apps/api/core'
import { useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'
import { carregarInstancias, nomeInstancia, useInstancias } from '~/composables/useInstancias'

interface ArquivoLog {
  caminho: string
  tipo: 'log' | 'crash'
  tamanho: number
  modificado: string | null
}

const SESSAO = '__sessao__'
const rota = useRoute()
const jogo = useJogo()
const lista = useInstancias()
const instancia = ref(typeof rota.query.instancia === 'string' ? rota.query.instancia : (jogo.value.instancia ?? 'pvp-classico'))
const arquivos = ref<ArquivoLog[]>([])
const aberto = ref<string>(jogo.value.log.length ? SESSAO : '')
const texto = ref('')
const carregando = ref(false)
const erro = ref('')
const filtro = ref('')
const soProblemas = ref(false)
const noApp = ref(false)
const copiado = ref(false)
const confirmando = ref(false)
const publicando = ref(false)
const link = ref('')

const conteudo = computed(() => (aberto.value === SESSAO ? jogo.value.log.join('\n') : texto.value))

/** Nível pela linha: `[.../ERROR]`, `[.../WARN]`, exceções e o cabeçalho do crash. */
function nivel(l: string): '' | 'erro' | 'aviso' {
  if (/\/(ERROR|FATAL)\]|^\s*(Caused by|Exception|at [\w.$]+\()|Exception:|---- Minecraft Crash Report|^\s*Error:/.test(l)) return 'erro'
  if (/\/WARN\]/.test(l)) return 'aviso'
  return ''
}

const linhas = computed(() => {
  const f = filtro.value.trim().toLowerCase()
  const todas = conteudo.value.split('\n').map((t, n) => ({ n: n + 1, t, nivel: nivel(t) }))
  return todas.filter((l) => (!soProblemas.value || l.nivel) && (!f || l.t.toLowerCase().includes(f)))
})
const problemas = computed(() => conteudo.value.split('\n').filter((l) => nivel(l) === 'erro').length)

async function carregarArquivos() {
  if (!noApp.value) return
  erro.value = ''
  try {
    arquivos.value = await invoke<ArquivoLog[]>('logs_listar', { instancia: instancia.value })
    // ?arquivo= vem do aviso de crash do Início.
    const pedido = typeof rota.query.arquivo === 'string' ? rota.query.arquivo : ''
    if (pedido && arquivos.value.some((a) => a.caminho === pedido)) await abrir(pedido)
    else if (aberto.value !== SESSAO || !jogo.value.log.length) await abrir(arquivos.value[0]?.caminho ?? '')
  } catch (e) {
    erro.value = String(e)
  }
}

async function abrir(caminho: string) {
  aberto.value = caminho
  link.value = ''
  texto.value = ''
  if (!caminho || caminho === SESSAO) return
  carregando.value = true
  try {
    texto.value = await invoke<string>('logs_ler', { instancia: instancia.value, arquivo: caminho })
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

async function copiar() {
  await navigator.clipboard.writeText(linhas.value.map((l) => l.t).join('\n'))
  copiado.value = true
  setTimeout(() => (copiado.value = false), 1500)
}

async function publicar() {
  confirmando.value = false
  publicando.value = true
  erro.value = ''
  try {
    link.value = await invoke<string>('logs_publicar', { texto: conteudo.value })
  } catch (e) {
    erro.value = String(e)
  } finally {
    publicando.value = false
  }
}

const tamanho = (b: number) => (b > 1024 * 1024 ? `${(b / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`)
const quando = (iso: string | null) => (iso ? new Date(iso).toLocaleString(localidade(), { dateStyle: 'short', timeStyle: 'short' }) : '')
const nomeArquivo = (c: string) => c.split('/').pop() ?? c

watch(instancia, () => {
  if (aberto.value === SESSAO && jogo.value.instancia !== instancia.value) aberto.value = ''
  void carregarArquivos()
})
onMounted(async () => {
  noApp.value = noTauri()
  await carregarInstancias().catch(() => {})
  await carregarArquivos()
})
</script>

<template>
  <Cabecalho :titulo="t('Logs')" :sub="t('O que o jogo escreveu: útil quando algo dá errado.')">
    <select v-model="instancia" :aria-label="t('Instância')" class="seletor">
      <option v-for="i in lista" :key="i.id" :value="i.id">{{ nomeInstancia(i) }} · {{ i.versao }}</option>
    </select>
  </Cabecalho>

  <div class="grade">
    <nav class="cartao arquivos" :aria-label="t('Arquivos de log')">
      <button v-if="jogo.log.length && jogo.instancia === instancia" type="button" class="arquivo" :class="{ ativo: aberto === SESSAO }" @click="abrir(SESSAO)">
        <span class="nome">{{ t('Sessão atual') }}</span>
        <span class="apagado meta">{{ t('{n} linhas · ao vivo', { n: jogo.log.length }) }}</span>
      </button>
      <button v-for="a in arquivos" :key="a.caminho" type="button" class="arquivo" :class="{ ativo: aberto === a.caminho, crash: a.tipo === 'crash' }" @click="abrir(a.caminho)">
        <span class="nome">{{ a.tipo === 'crash' ? t('Crash · {arquivo}', { arquivo: nomeArquivo(a.caminho) }) : nomeArquivo(a.caminho) }}</span>
        <span class="apagado meta">{{ quando(a.modificado) }} · {{ tamanho(a.tamanho) }}</span>
      </button>
      <p v-if="!arquivos.length && !(jogo.log.length && jogo.instancia === instancia)" class="apagado vazio">
        {{ noApp ? t('Nenhum log ainda. Eles aparecem depois de jogar esta instância.') : t('Abra pelo app para ver os logs.') }}
      </p>
    </nav>

    <section class="cartao visor">
      <div class="barra">
        <input v-model="filtro" type="search" :placeholder="t('Filtrar linhas')" :aria-label="t('Filtrar linhas')">
        <label class="marcar"><input v-model="soProblemas" type="checkbox"> {{ t('Só erros e avisos') }}</label>
        <span v-if="problemas" class="contagem">{{ problemas === 1 ? t('1 erro') : t('{n} erros', { n: problemas }) }}</span>
        <span class="espaco" />
        <button type="button" class="botao-2" :disabled="!conteudo" @click="copiar">{{ copiado ? t('Copiado') : t('Copiar') }}</button>
        <button type="button" class="botao-2" :disabled="!conteudo || publicando || !noApp" @click="confirmando = true">{{ publicando ? t('Enviando…') : t('Gerar link') }}</button>
      </div>
      <p v-if="link" class="link" role="status">{{ t('Link pronto:') }} <a :href="link" target="_blank" rel="noopener">{{ link }}</a></p>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
      <div class="texto" role="log" :aria-busy="carregando">
        <p v-if="carregando" class="apagado">{{ t('Carregando…') }}</p>
        <template v-else>
          <div v-for="l in linhas" :key="l.n" class="linha" :class="l.nivel && `nivel-${l.nivel}`"><span class="n">{{ l.n }}</span><span class="t">{{ l.t }}</span></div>
          <p v-if="conteudo && !linhas.length" class="apagado">{{ t('Nenhuma linha com esse filtro.') }}</p>
        </template>
      </div>
    </section>
  </div>

  <Modal :aberto="confirmando" :titulo="t('Gerar link do log?')" @fechar="confirmando = false">
    <p v-html="t('O log vai para o <strong>mclo.gs</strong>, um site público de logs do Minecraft, e qualquer pessoa com o link consegue ler.')" />
    <p class="apagado">{{ t('Antes de enviar, o Ligeirinho tira o token da conta, o caminho da sua pasta pessoal e os endereços IP.') }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="confirmando = false">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" @click="publicar">{{ t('Gerar link') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.seletor { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 9px 12px; font: inherit; font-size: 14px; min-height: 44px; }
.grade { display: grid; grid-template-columns: 260px minmax(0, 1fr); gap: 20px; min-height: 0; }
.arquivos { display: flex; flex-direction: column; padding: 8px; gap: 2px; max-height: calc(100vh - 200px); overflow-y: auto; }
.arquivo { display: flex; flex-direction: column; gap: 2px; text-align: left; padding: 10px 12px; background: none; border: 0; color: var(--texto); font: inherit; cursor: pointer; }
.arquivo:hover { background: #17131f; }
.arquivo.ativo { background: var(--superficie-2); box-shadow: inset 3px 0 0 var(--roxo); }
.arquivo.crash .nome { color: #fca5a5; }
.nome { font-size: 14px; font-weight: 600; word-break: break-all; }
.meta { font-size: 12px; }
.vazio { padding: 12px; font-size: 14px; margin: 0; }
.visor { display: flex; flex-direction: column; min-width: 0; }
.barra { display: flex; align-items: center; gap: 12px; padding: 12px; border-bottom: 1px solid var(--borda); flex-wrap: wrap; }
.barra input[type='search'] { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 8px 12px; font: inherit; font-size: 14px; width: 220px; }
.marcar { display: flex; gap: 8px; align-items: center; font-size: 14px; }
.marcar input { accent-color: var(--roxo); }
.contagem { font-size: 13px; color: #fca5a5; }
.espaco { flex: 1; }
p.link, p.erro { margin: 0; padding: 10px 12px; font-size: 14px; }
p.erro { color: #fca5a5; }
.texto { overflow: auto; max-height: calc(100vh - 260px); padding: 8px 0; font-family: ui-monospace, monospace; font-size: 12px; line-height: 1.5; }
.linha { display: flex; gap: 12px; padding: 0 12px; white-space: pre-wrap; word-break: break-word; }
.linha .n { flex: none; width: 44px; text-align: right; color: #5d5670; user-select: none; }
.linha.nivel-erro { background: rgb(248 113 113 / 0.08); color: #fecaca; }
.linha.nivel-aviso { color: #fde68a; }
.texto > p { padding: 0 12px; }
</style>
