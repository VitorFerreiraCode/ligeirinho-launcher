<script setup lang="ts">
// Testes (só para testers): versões abertas, download e checklist com relato por item.
import { invoke } from '@tauri-apps/api/core'
import { instalarAtualizacao, useAtualizacao, type Atualizacao } from '~/composables/useClient'
import { carregarInstancias, haQuanto, rotuloInstancia, useInstancias } from '~/composables/useInstancias'
import { infoApp, noTauri } from '~/composables/useNucleo'
import { carregarTester, enviarRelato, instalarModDeTeste, instanciasComModDeTeste, listarTestes, testeAberto as aberto, useTester, useTestes, voltarModOficial, type ItemDoTeste, type RascunhoItem, type RespostaItem, type Teste } from '~/composables/useTester'
import { apagarRascunhos, chaveDoTeste, guardarComLog, guardarItem, guardarPrint, lerRascunhos, rascunhoVazio } from '~/lib/rascunhos'

const tester = useTester()
const instancias = useInstancias()
const atualizacao = useAtualizacao()

const testes = useTestes()
const carregando = ref(true)
const erro = ref('')
const versaoAtual = ref('')

/** Instância escolhida por teste de mod. */
const escolhida = reactive<Record<string, string>>({})
/** Instâncias com a versão de teste, por teste de mod. Sem a chave: não deu para conferir. */
const instaladoEm = reactive<Record<string, string[]>>({})
/** Respostas em andamento, por teste e por item. Ficam salvas no computador até enviar. */
const rascunhos = reactive<Record<string, Record<string, RascunhoItem>>>({})
/** Itens com o rascunho já gravado. */
const salvos = reactive<Record<string, Record<string, boolean>>>({})
const errosItem = reactive<Record<string, Record<string, string>>>({})
/** "Anexar o log do jogo", por teste. Começa marcado. */
const comLog = reactive<Record<string, boolean>>({})
/** Mensagens por teste (ok ou erro de uma ação). */
const avisoOk = reactive<Record<string, string>>({})
const avisoErro = reactive<Record<string, string>>({})
const ocupado = ref('')
const enviando = ref('')
/** Agradecimento quando o teste inteiro sai da lista. */
const concluido = ref('')

async function mudarRascunho(teste: Teste, item: ItemDoTeste, novo: RascunhoItem) {
  const antes = rascunhos[teste.id]![item.id]!
  rascunhos[teste.id]![item.id] = novo
  const chave = chaveDoTeste(teste)
  salvos[teste.id]![item.id] = guardarItem(chave, item.id, novo) && !rascunhoVazio(novo)
  if (novo.print !== antes.print && !(await guardarPrint(chave, item.id, novo.print))) salvos[teste.id]![item.id] = false
}

function mudarLog(teste: Teste, anexar: boolean) {
  comLog[teste.id] = anexar
  guardarComLog(chaveDoTeste(teste), anexar)
}

async function carregar() {
  carregando.value = true
  erro.value = ''
  try {
    const lista = await listarTestes()
    for (const teste of lista) {
      const salvo = await lerRascunhos(chaveDoTeste(teste))
      rascunhos[teste.id] = Object.fromEntries(teste.itens.map((i) => [i.id, salvo.itens[i.id] ?? { status: null, mensagem: '', print: null, nomePrint: '' }]))
      salvos[teste.id] = Object.fromEntries(teste.itens.map((i) => [i.id, i.id in salvo.itens]))
      errosItem[teste.id] = {}
      comLog[teste.id] = salvo.comLog
    }
    testes.value = lista
    await Promise.all(lista.map(conferirInstalado))
  } catch (e) {
    erro.value = String(e)
  } finally {
    carregando.value = false
  }
}

/** Vê em quais instâncias a versão de teste está mesmo instalada. */
async function conferirInstalado(teste: Teste) {
  const manifesto = teste.downloads.manifestoUrl
  if (teste.produto !== 'mod' || !manifesto) return
  try {
    instaladoEm[teste.id] = await instanciasComModDeTeste(manifesto)
    escolhida[teste.id] ||= instaladoEm[teste.id]![0] ?? ''
  } catch {
    delete instaladoEm[teste.id]
  }
}

/** O relato só vale para quem está com a versão de teste: no mod instalado e no launcher aberto. */
const faltaInstalar = (teste: Teste) =>
  teste.produto === 'mod' ? instaladoEm[teste.id]?.length === 0 : !!versaoAtual.value && !jaInstalada(teste)

const nomeInstancia = (id: string) => {
  const i = instancias.value.find((x) => x.id === id)
  return i ? rotuloInstancia(i) : id
}

const SEM_ACESSO = '/configuracoes?secao=key'

onMounted(async () => {
  if (!noTauri()) {
    carregando.value = false
    return
  }
  await carregarTester(false).catch(() => {})
  if (!tester.value) return navigateTo(SEM_ACESSO, { replace: true })
  void carregarInstancias().catch(() => {})
  void infoApp().then((i) => (versaoAtual.value = i.versao)).catch(() => {})
  await carregar()
})

// Acesso removido enquanto a tela está aberta: volta para Configurações.
watch(tester, (v) => {
  if (!v && noTauri()) void navigateTo(SEM_ACESSO, { replace: true })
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
    await conferirInstalado(teste)
    avisoOk[teste.id] = t('Versão de teste {versao} instalada. Abra a instância e jogue!', { versao: teste.versao })
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    ocupado.value = ''
  }
}

async function voltarOficial(teste: Teste, inst: string) {
  limparAvisos(teste.id)
  ocupado.value = teste.id
  try {
    await voltarModOficial(inst)
    avisoOk[teste.id] = t('A versão oficial voltou para {instancia}.', { instancia: nomeInstancia(inst) })
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    await conferirInstalado(teste)
    ocupado.value = ''
  }
}

const semV = (v: string) => v.replace(/^v/, '')
const jaInstalada = (teste: Teste) => teste.produto === 'launcher' && semV(teste.versao) === versaoAtual.value

async function atualizarLauncher(teste: Teste) {
  limparAvisos(teste.id)
  ocupado.value = teste.id
  try {
    const achada = await invoke<Atualizacao | null>('atualizacao_verificar')
    if (!achada) {
      avisoErro[teste.id] = t('O canal de testes não tem versão mais nova que a sua. Se precisar desta, baixe o instalador.')
      return
    }
    if (semV(achada.versao) !== semV(teste.versao)) {
      avisoErro[teste.id] = t('O canal de testes está na versão {versao}. Para testar esta, baixe o instalador.', { versao: achada.versao })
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

// --- Relato -----------------------------------------------------------------
/** Os itens marcados. */
function respostas(teste: Teste): RespostaItem[] {
  return teste.itens.flatMap((i) => {
    const r = rascunhos[teste.id]?.[i.id]
    if (!r?.status) return []
    const funciona = r.status === 'funcionando'
    return [{ itemId: i.id, status: r.status, mensagem: funciona ? '' : r.mensagem.trim(), print: funciona ? null : r.print }]
  })
}

async function enviar(teste: Teste) {
  limparAvisos(teste.id)
  concluido.value = ''
  if (faltaInstalar(teste)) return
  const itens = respostas(teste)
  errosItem[teste.id] = Object.fromEntries(
    itens.filter((r) => r.status !== 'funcionando' && !r.mensagem).map((r) => [r.itemId, t('Preencha este campo para enviar.')]),
  )
  if (Object.keys(errosItem[teste.id]!).length) {
    await nextTick()
    document.querySelector<HTMLTextAreaElement>(`#teste-${teste.id} [data-invalido]`)?.focus()
    return
  }
  enviando.value = teste.id
  try {
    await enviarRelato(teste.id, itens, escolhida[teste.id] ?? null, comLog[teste.id] ?? true)
    // O que foi enviado sai da lista deste tester, com o rascunho.
    const enviados = itens.map((r) => r.itemId)
    void apagarRascunhos(chaveDoTeste(teste), enviados)
    teste.itens = teste.itens.filter((i) => !enviados.includes(i.id))
    const obrigado = t('Respostas enviadas. Valeu por ajudar!')
    if (teste.itens.length) avisoOk[teste.id] = obrigado
    else {
      testes.value = testes.value.filter((outro) => outro.id !== teste.id)
      concluido.value = obrigado
    }
    // Só renova a lista salva para o modo offline; a tela já está certa.
    void listarTestes().catch(() => {})
  } catch (e) {
    avisoErro[teste.id] = String(e)
  } finally {
    enviando.value = ''
  }
}

const opcoesInstancia = computed(() => instancias.value.map((i) => ({ valor: i.id, rotulo: rotuloInstancia(i) })))
</script>

<template>
  <Cabecalho :titulo="t('Testes')" :sub="t('Versões novas para você testar antes de todo mundo. Teste cada item e conte como foi.')" />
  <p v-if="concluido" class="ok concluido" role="status">{{ concluido }}</p>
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
    <p>{{ t('Nenhum teste aberto agora. O aviso sai no Discord quando tiver um novo.') }}</p>
  </div>

  <ul v-else class="lista">
    <li v-for="teste in testes" :id="`teste-${teste.id}`" :key="teste.id" class="cartao teste">
      <header class="topo">
        <span class="produto" :class="teste.produto">{{ teste.produto === 'mod' ? t('Mod') : t('Launcher') }}</span>
        <h2>{{ teste.titulo || teste.versao }}</h2>
        <code class="versao">{{ teste.versao }}</code>
        <span v-if="teste.criadoEm" class="apagado pequeno quando">{{ t('aberto {quando}', { quando: haQuanto(teste.criadoEm) }) }}</span>
      </header>

      <div v-if="aberto(teste)" class="instalar">
        <template v-if="teste.produto === 'mod'">
          <template v-if="teste.downloads.manifestoUrl">
            <Seletor v-model="escolhida[teste.id]" :rotulo="t('Instância')" :vazio="t('Escolha a instância')" :opcoes="opcoesInstancia" />
            <button type="button" class="botao" :disabled="!escolhida[teste.id] || ocupado === teste.id" @click="instalarMod(teste)">
              {{ ocupado === teste.id ? t('Instalando…') : t('Instalar versão de teste') }}
            </button>
          </template>
          <p v-else class="apagado pequeno">{{ t('Este teste ainda não tem arquivo para instalar.') }}</p>
          <p v-for="id in instaladoEm[teste.id] ?? []" :key="id" class="ok instalada">
            {{ t('Instalada em {instancia}.', { instancia: nomeInstancia(id) }) }}
            <button type="button" class="botao-2" :disabled="ocupado === teste.id" @click="voltarOficial(teste, id)">{{ t('Voltar à oficial') }}</button>
          </p>
        </template>
        <template v-else>
          <p v-if="jaInstalada(teste)" class="ok">{{ t('Você já está nesta versão.') }}</p>
          <button v-else type="button" class="botao" :disabled="ocupado === teste.id || atualizacao.baixando" @click="atualizarLauncher(teste)">
            {{ atualizacao.baixando ? t('Atualizando…') : t('Atualizar para esta versão') }}
          </button>
          <a v-if="teste.downloads.releaseUrl" :href="teste.downloads.releaseUrl" target="_blank" rel="noopener">{{ t('Baixar o instalador') }}</a>
        </template>
      </div>
      <p v-else class="apagado pequeno">{{ t('Este teste já foi encerrado.') }}</p>

      <form v-if="teste.itens.length" class="checklist" novalidate @submit.prevent="enviar(teste)">
        <div class="cabeca-checklist">
          <h3>{{ t('O que testar') }}</h3>
          <span class="apagado pequeno">{{ t('{n} de {total} respondidos', { n: respostas(teste).length, total: teste.itens.length }) }}</span>
        </div>
        <ItemChecklist
          v-for="item in teste.itens" :key="item.id" :model-value="rascunhos[teste.id]![item.id]!" :teste="teste.id" :item="item"
          :salvo="salvos[teste.id]?.[item.id]" @update:model-value="mudarRascunho(teste, item, $event)"
          :desativado="!aberto(teste) || enviando === teste.id" :erro="errosItem[teste.id]?.[item.id]"
        />
        <template v-if="aberto(teste)">
          <label class="anexar-log">
            <input type="checkbox" :checked="comLog[teste.id]" :disabled="enviando === teste.id" @change="mudarLog(teste, ($event.target as HTMLInputElement).checked)">
            <span>
              {{ t('Anexar o log do jogo (opcional)') }}
              <small class="apagado">{{ t('O log do último jogo ajuda a achar o problema. Vai sem tokens, IPs nem a sua pasta de usuário.') }}</small>
            </span>
          </label>
          <p class="apagado pequeno">{{ t('Vão junto o seu sistema e as versões do launcher e do Minecraft.') }}</p>
          <p v-if="faltaInstalar(teste)" class="erro" role="status">{{ t('Você ainda não está com esta versão de teste. Instale acima, teste e depois envie.') }}</p>
          <div class="enviar">
            <button type="submit" class="botao" :disabled="enviando === teste.id || !respostas(teste).length || faltaInstalar(teste)">
              {{ enviando === teste.id ? t('Enviando…') : t('Enviar respostas') }}
            </button>
            <small class="apagado">{{ t('O item enviado sai da sua lista. Confira antes de enviar.') }}</small>
          </div>
        </template>
      </form>
      <p v-else class="apagado pequeno">{{ t('Este teste ainda não tem itens para conferir.') }}</p>

      <p v-if="avisoOk[teste.id]" class="ok" role="status">{{ avisoOk[teste.id] }}</p>
      <p v-if="avisoErro[teste.id]" class="erro" role="alert">{{ avisoErro[teste.id] }}</p>
    </li>
  </ul>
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
.instalar { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
.instalar a { color: var(--lilas-claro); font-size: 14px; }
.instalada { flex-basis: 100%; display: flex; align-items: center; gap: 12px; font-size: 14px; }
.anexar-log { display: flex; align-items: flex-start; gap: 10px; margin-top: 4px; cursor: pointer; }
.anexar-log input { flex: none; width: 18px; height: 18px; margin: 2px 0 0; accent-color: var(--roxo); }
.anexar-log small { display: block; margin-top: 2px; font-size: 13px; }
.checklist { display: flex; flex-direction: column; gap: 16px; padding-top: 16px; border-top: 1px solid var(--borda); }
.cabeca-checklist { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
.cabeca-checklist h3 { margin: 0; font-size: 15px; }
.enviar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.ok { color: #4ade80; }
.concluido { margin-bottom: 16px; }
.erro { color: #fca5a5; }
</style>
