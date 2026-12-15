<script setup lang="ts">
// Testes (só para testers): versões abertas para teste, instalação e veredito (Aprovada ou Bugada).
import { invoke } from '@tauri-apps/api/core'
import { instalarAtualizacao, useAtualizacao, type Atualizacao } from '~/composables/useClient'
import { carregarInstancias, haQuanto, rotuloInstancia, useInstancias } from '~/composables/useInstancias'
import { noTauri } from '~/composables/useNucleo'
import { carregarTester, enviarVeredito, instalarModDeTeste, listarTestes, useTester, type StatusVeredito, type Teste } from '~/composables/useTester'

const tester = useTester()
const instancias = useInstancias()
const atualizacao = useAtualizacao()

const testes = ref<Teste[]>([])
const carregando = ref(true)
const erro = ref('')

/** Instância escolhida por teste de mod. */
const escolhida = reactive<Record<string, string>>({})
/** Mensagens por teste (ok ou erro de uma ação). */
const avisoOk = reactive<Record<string, string>>({})
const avisoErro = reactive<Record<string, string>>({})
const ocupado = ref('')

async function carregar() {
  carregando.value = true
  erro.value = ''
  try {
    testes.value = await listarTestes()
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

onMounted(async () => {
  if (!noTauri()) {
    carregando.value = false
    return
  }
  await carregarTester().catch(() => {})
  if (!tester.value) return navigateTo('/configuracoes?secao=tester', { replace: true })
  void carregarInstancias().catch(() => {})
  await carregar()
})

// Acesso removido enquanto a tela está aberta: volta para Configurações.
watch(tester, (v) => {
  if (!v && noTauri()) void navigateTo('/configuracoes?secao=tester', { replace: true })
})

function limparAvisos(id: string) {
  avisoOk[id] = ''
  avisoErro[id] = ''
}

async function instalarMod(teste: Teste) {
  const inst = escolhida[teste.id]
  const manifesto = teste.downloads.manifestoUrl
  if (!inst || !manifesto) return
  limparAvisos(teste.id)
  ocupado.value = teste.id
  try {
    await instalarModDeTeste(inst, manifesto)
    await carregarInstancias().catch(() => {})
    avisoOk[teste.id] = t('Versão de teste {versao} instalada. Abra a instância e jogue!', { versao: teste.versao })
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    ocupado.value = ''
  }
}

async function atualizarLauncher(teste: Teste) {
  limparAvisos(teste.id)
  ocupado.value = teste.id
  try {
    const achada = await invoke<Atualizacao | null>('atualizacao_verificar')
    if (!achada) {
      avisoErro[teste.id] = t('Nenhuma versão de teste nova para instalar: você já está nela ou ela ainda não foi publicada.')
      return
    }
    atualizacao.value.disponivel = achada
    await instalarAtualizacao()
    if (atualizacao.value.erro) avisoErro[teste.id] = atualizacao.value.erro
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    ocupado.value = ''
  }
}

// --- Veredito ---------------------------------------------------------------
const dialogo = ref<HTMLDialogElement | null>(null)
const reportando = ref<Teste | null>(null)
const mensagem = ref('')
const erroBug = ref('')
const enviandoBug = ref(false)

async function aprovar(teste: Teste) {
  limparAvisos(teste.id)
  ocupado.value = teste.id
  try {
    await enviarVeredito(teste.id, 'aprovada', '')
    marcar(teste, 'aprovada', '')
    avisoOk[teste.id] = t('Obrigado! Versão marcada como aprovada.')
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    ocupado.value = ''
  }
}

function abrirBug(teste: Teste) {
  limparAvisos(teste.id)
  reportando.value = teste
  mensagem.value = teste.meuVeredito?.status === 'bugada' ? teste.meuVeredito.mensagem : ''
  erroBug.value = ''
  dialogo.value?.showModal()
}

function fecharBug() {
  dialogo.value?.close()
  reportando.value = null
}

async function enviarBug() {
  const teste = reportando.value
  if (!teste) return
  if (!mensagem.value.trim()) {
    erroBug.value = t('Conte o que deu errado para reportar o bug.')
    return
  }
  enviandoBug.value = true
  erroBug.value = ''
  try {
    await enviarVeredito(teste.id, 'bugada', mensagem.value)
    marcar(teste, 'bugada', mensagem.value.trim())
    avisoOk[teste.id] = t('Bug reportado. Valeu por ajudar!')
    fecharBug()
  } catch (e) {
    erroBug.value = String(e)
  } finally {
    enviandoBug.value = false
  }
}

function marcar(teste: Teste, status: StatusVeredito, msg: string) {
  teste.meuVeredito = { status, mensagem: msg, em: new Date().toISOString() }
}

const opcoesInstancia = computed(() => instancias.value.map((i) => ({ valor: i.id, rotulo: rotuloInstancia(i) })))
</script>

<template>
  <Cabecalho :titulo="t('Testes')" :sub="t('Versões novas para você testar antes de todo mundo. Depois de testar, diga se está aprovada ou bugada.')" />
  <p v-if="!noTauri()" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os testes.') }}</p>

  <div v-else-if="carregando" class="estado" role="status" aria-live="polite">
    <span class="girando" aria-hidden="true" />{{ t('Carregando os testes…') }}
  </div>

  <div v-else-if="erro" class="cartao estado erro-caixa" role="alert">
    <p>{{ t('Não deu para carregar os testes: {erro}', { erro }) }}</p>
    <button type="button" class="botao-2" @click="carregar">{{ t('Tentar de novo') }}</button>
  </div>

  <div v-else-if="!testes.length" class="cartao estado vazio">
    <Icone nome="testes" :tamanho="32" />
    <p>{{ t('Nenhum teste aberto agora. Você recebe uma DM no Discord quando sair um novo.') }}</p>
  </div>

  <ul v-else class="lista">
    <li v-for="teste in testes" :key="teste.id" class="cartao teste">
      <header class="topo">
        <span class="produto" :class="teste.produto">{{ teste.produto === 'mod' ? t('Mod') : t('Launcher') }}</span>
        <h2>{{ teste.titulo || teste.versao }}</h2>
        <code class="versao">{{ teste.versao }}</code>
        <span v-if="teste.criadoEm" class="apagado pequeno quando">{{ t('aberto {quando}', { quando: haQuanto(teste.criadoEm) }) }}</span>
      </header>

      <div v-if="teste.notas" class="bloco">
        <h3>{{ t('O que mudou') }}</h3>
        <p class="texto-longo">{{ teste.notas }}</p>
      </div>
      <div v-if="teste.instrucoes" class="bloco">
        <h3>{{ t('Como testar') }}</h3>
        <p class="texto-longo">{{ teste.instrucoes }}</p>
      </div>

      <div class="instalar">
        <template v-if="teste.produto === 'mod'">
          <template v-if="teste.downloads.manifestoUrl">
            <Seletor v-model="escolhida[teste.id]" :rotulo="t('Instância')" :vazio="t('Escolha a instância')" :opcoes="opcoesInstancia" />
            <button type="button" class="botao" :disabled="!escolhida[teste.id] || ocupado === teste.id" @click="instalarMod(teste)">
              {{ ocupado === teste.id ? t('Instalando…') : t('Instalar versão de teste') }}
            </button>
          </template>
          <p v-else class="apagado pequeno">{{ t('Este teste ainda não tem arquivo para instalar.') }}</p>
        </template>
        <button v-else type="button" class="botao" :disabled="ocupado === teste.id || atualizacao.baixando" @click="atualizarLauncher(teste)">
          {{ atualizacao.baixando ? t('Atualizando…') : t('Atualizar para a versão de teste') }}
        </button>
      </div>

      <p v-if="avisoOk[teste.id]" class="ok" role="status">{{ avisoOk[teste.id] }}</p>
      <p v-if="avisoErro[teste.id]" class="erro" role="alert">{{ avisoErro[teste.id] }}</p>

      <footer class="veredito">
        <div v-if="teste.meuVeredito" class="meu" :class="teste.meuVeredito.status">
          <strong>{{ teste.meuVeredito.status === 'aprovada' ? t('Você aprovou esta versão') : t('Você reportou um bug') }}</strong>
          <span v-if="teste.meuVeredito.em" class="apagado pequeno"> · {{ haQuanto(teste.meuVeredito.em) }}</span>
          <p v-if="teste.meuVeredito.mensagem" class="texto-longo pequeno">{{ teste.meuVeredito.mensagem }}</p>
        </div>
        <p v-else class="apagado pequeno">{{ t('Ainda sem o seu veredito.') }}</p>
        <div class="acoes">
          <button type="button" class="botao-2 aprovar" :disabled="ocupado === teste.id || teste.meuVeredito?.status === 'aprovada'" @click="aprovar(teste)">
            {{ t('Aprovar versão') }}
          </button>
          <button type="button" class="botao-2 bug" :disabled="ocupado === teste.id" @click="abrirBug(teste)">
            {{ teste.meuVeredito?.status === 'bugada' ? t('Editar bug') : t('Reportar bug') }}
          </button>
        </div>
        <small v-if="teste.meuVeredito" class="apagado">{{ t('Pode mudar o veredito quando quiser; vale o último.') }}</small>
      </footer>
    </li>
  </ul>

  <dialog ref="dialogo" class="cartao dialogo" aria-labelledby="titulo-bug" @close="reportando = null" @cancel="reportando = null">
    <form class="form-bug" @submit.prevent="enviarBug">
      <h2 id="titulo-bug">{{ t('Reportar bug') }}</h2>
      <p v-if="reportando" class="apagado pequeno">{{ reportando.titulo || reportando.versao }} · {{ reportando.versao }}</p>
      <label class="campo-form">
        <span>{{ t('O que deu errado?') }}</span>
        <textarea
          v-model="mensagem" rows="6" maxlength="2000" required class="texto"
          :placeholder="t('O que você fez, o que esperava e o que aconteceu.')" :aria-invalid="!!erroBug"
        />
        <small class="apagado contador">{{ mensagem.length }}/2000</small>
      </label>
      <p v-if="erroBug" class="erro" role="alert">{{ erroBug }}</p>
      <div class="acoes fim">
        <button type="button" class="botao-2" @click="fecharBug">{{ t('Cancelar') }}</button>
        <button type="submit" class="botao" :disabled="enviandoBug || !mensagem.trim()">{{ enviandoBug ? t('Enviando…') : t('Enviar bug') }}</button>
      </div>
    </form>
  </dialog>
</template>

<style scoped>
p { margin: 0; }
.pequeno { font-size: 13px; }
.estado { display: flex; align-items: center; gap: 12px; padding: 24px; max-width: 760px; }
.vazio { flex-direction: column; text-align: center; color: var(--apagado); padding: 48px 24px; }
.erro-caixa { justify-content: space-between; color: #fca5a5; }
.girando { width: 18px; height: 18px; border: 2px solid var(--borda-forte); border-top-color: var(--roxo); border-radius: 50%; animation: gira 0.8s linear infinite; }
@keyframes gira { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .girando { animation: none; } }
.lista { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 16px; max-width: 760px; }
.teste { padding: 24px; display: flex; flex-direction: column; gap: 16px; }
.topo { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.topo h2 { margin: 0; font-size: 18px; font-weight: 800; }
.produto { padding: 3px 10px; font-size: 12px; font-weight: 800; text-transform: uppercase; letter-spacing: 0.5px; background: var(--superficie-2); color: var(--lilas-claro); }
.produto.launcher { background: var(--roxo); color: #fff; }
.versao { font-size: 13px; color: var(--lilas-claro); }
.quando { margin-left: auto; }
.bloco h3 { margin: 0 0 4px; font-size: 14px; color: var(--apagado); font-weight: 600; }
.texto-longo { white-space: pre-line; overflow-wrap: anywhere; }
.instalar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.veredito { display: flex; flex-direction: column; gap: 10px; padding-top: 16px; border-top: 1px solid var(--borda); }
.meu { padding: 10px 12px; background: var(--superficie-2); border-left: 3px solid var(--borda-forte); }
.meu.aprovada { border-left-color: #4ade80; }
.meu.bugada { border-left-color: #f87171; }
.meu p { margin-top: 4px; }
.acoes { display: flex; gap: 12px; flex-wrap: wrap; }
.acoes.fim { justify-content: flex-end; }
.aprovar:not(:disabled):hover { border-color: #4ade80; color: #86efac; }
.bug:not(:disabled):hover { border-color: #f87171; color: #fca5a5; }
.ok { color: #4ade80; }
.erro { color: #fca5a5; }
.dialogo { width: min(520px, calc(100vw - 32px)); padding: 24px; color: var(--texto); border: 1px solid var(--borda-forte); }
.dialogo::backdrop { background: rgba(0, 0, 0, 0.6); }
.form-bug { display: flex; flex-direction: column; gap: 14px; }
.form-bug h2 { margin: 0; font-size: 18px; }
.campo-form { display: flex; flex-direction: column; gap: 6px; }
.texto { width: 100%; padding: 10px 12px; background: var(--superficie-2); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; resize: vertical; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.contador { align-self: flex-end; }
</style>
