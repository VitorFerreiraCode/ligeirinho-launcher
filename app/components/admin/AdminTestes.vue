<script setup lang="ts">
// Testes: chamar testers e a lista de versões; no detalhe, decidir cada item, avisar, encerrar e publicar.
import { invoke } from '@tauri-apps/api/core'
import { chamarAdmin, quandoAdmin, useAdmin, useCargaAdmin, type ItemAdmin, type TesteAdmin } from '~/composables/useAdmin'

const admin = useAdmin()

const lista = useCargaAdmin(() => chamarAdmin<TesteAdmin[]>('admin_testes'))
onMounted(() => void lista.carregar())

const escolhido = ref('')
const detalhe = useCargaAdmin(() => chamarAdmin<TesteAdmin>('admin_teste', { id: escolhido.value }))
const teste = computed(() => detalhe.dados.value)

const STATUS: Record<string, string> = {
  aberto: _t('Aberto'), aprovado: _t('Aprovado'), publicado: _t('Publicado'), reprovado: _t('Reprovado'), encerrado: _t('Encerrado'),
}
const rotuloStatus = (s: string) => (STATUS[s] ? t(STATUS[s]) : s)
const classeStatus = (s: string) => (s === 'aprovado' || s === 'publicado' ? 'bom' : s === 'reprovado' ? 'ruim' : s === 'aberto' ? 'espera' : '')
const produto = (p: string) => (p === 'mod' ? t('Mod') : p === 'launcher' ? t('Launcher') : p)
const emAndamento = computed(() => !!teste.value && ['aberto', 'aprovado'].includes(teste.value.status))
const decididos = (x: TesteAdmin) => x.itens.filter((i) => i.status !== 'em_teste').length
const faltam = computed(() => (teste.value ? teste.value.itens.length - decididos(teste.value) : 0))
const podePublicar = computed(() => emAndamento.value && !!admin.value && admin.value.nivel !== 'dev')

const acompanhar = ref('')
const aviso = ref('')
const erroLink = ref('')

function abrir(id: string) {
  detalhe.limpar()
  acompanhar.value = ''
  aviso.value = ''
  erroLink.value = ''
  escolhido.value = id
  void detalhe.carregar()
}
function voltar() {
  escolhido.value = ''
  detalhe.limpar()
  void lista.carregar()
}

// --- Decidir itens, avisar, encerrar e publicar -----------------------------------
type Dialogo = 'aprovar' | 'reprovar' | 'avisar' | 'encerrar' | 'publicar'
const dialogo = ref<'' | Dialogo>('')
const item = ref<ItemAdmin | null>(null)
const motivo = ref('')
/** A API respondeu que o teste já foi avisado: o diálogo oferece mandar de novo. */
const jaAvisado = ref(false)
const versao = ref('')
const ocupado = ref(false)
const erroAcao = ref('')
const versaoConfere = computed(() => !!teste.value && versao.value.trim() === teste.value.versao)

function pedir(qual: Dialogo, alvo: ItemAdmin | null = null) {
  item.value = alvo
  motivo.value = ''
  versao.value = ''
  jaAvisado.value = false
  erroAcao.value = ''
  aviso.value = ''
  dialogo.value = qual
}

async function agir(acao: (alvo: TesteAdmin) => Promise<void>) {
  const alvo = teste.value
  if (!alvo || ocupado.value) return
  ocupado.value = true
  erroAcao.value = ''
  try {
    await acao(alvo)
    dialogo.value = ''
    void detalhe.carregar()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    ocupado.value = false
  }
}

const aprovarItem = () => agir(async (alvo) => {
  const i = item.value
  if (!i) return
  await chamarAdmin('admin_aprovar_item', { teste: alvo.id, item: i.id })
  aviso.value = t('"{titulo}" aprovado.', { titulo: i.titulo })
})

const reprovarItem = () => agir(async (alvo) => {
  const i = item.value
  if (!i) return
  await chamarAdmin('admin_reprovar_item', { teste: alvo.id, item: i.id, motivo: motivo.value })
  aviso.value = t('"{titulo}" reprovado.', { titulo: i.titulo })
})

const avisar = () => agir(async (alvo) => {
  const r = await chamarAdmin<{ jaAvisado: string | null }>('admin_avisar_teste', { id: alvo.id, forcar: jaAvisado.value })
  if (r.jaAvisado) {
    jaAvisado.value = true
    void detalhe.carregar()
    throw r.jaAvisado // mantém o diálogo aberto com a mensagem da API
  }
  aviso.value = t('Aviso a caminho do canal de testes.')
})

const encerrar = () => agir(async (alvo) => {
  await chamarAdmin('admin_encerrar_teste', { id: alvo.id })
  aviso.value = t('Teste encerrado.')
})

const publicar = () => agir(async (alvo) => {
  if (!versaoConfere.value || faltam.value) return
  const r = await chamarAdmin<{ acompanharUrl: string | null }>('admin_publicar_teste', { id: alvo.id, versao: versao.value })
  acompanhar.value = r.acompanharUrl ?? ''
  aviso.value = t('Publicação da {versao} iniciada.', { versao: alvo.versao })
})

async function abrirLink() {
  erroLink.value = ''
  await invoke('conteudo_abrir_link', { url: acompanhar.value }).catch((e) => (erroLink.value = String(e)))
}
</script>

<template>
  <AdminTesters v-if="!escolhido" />
  <section v-if="!escolhido" class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Versões em teste') }}</h2>
      <button type="button" class="botao-2" :disabled="lista.carregando.value" @click="lista.carregar">{{ lista.carregando.value ? t('Atualizando…') : t('Atualizar') }}</button>
    </header>
    <AdminEstado
      :carregando="lista.carregando.value" :erro="lista.erro.value" :tem="!!lista.dados.value?.length"
      :vazio="t('Nenhum teste criado ainda.')" @tentar="lista.carregar"
    >
      <ul class="testes">
        <li v-for="x in lista.dados.value" :key="x.id">
          <button type="button" class="teste" @click="abrir(x.id)">
            <span class="nome"><strong>{{ x.titulo || x.versao }}</strong><small class="apagado">{{ produto(x.produto) }} {{ x.versao }} · {{ quandoAdmin(x.criadoEm) }}</small></span>
            <span v-if="x.itens.length" class="conta">{{ t('{a} de {b} itens decididos', { a: decididos(x), b: x.itens.length }) }}</span>
            <span class="etiqueta" :class="{ espera: !x.avisadoEm }">{{ x.avisadoEm ? t('Avisado no canal') : t('Aviso pendente') }}</span>
            <span class="etiqueta" :class="classeStatus(x.status)">{{ rotuloStatus(x.status) }}</span>
          </button>
        </li>
      </ul>
    </AdminEstado>
  </section>

  <section v-else class="cartao bloco">
    <button type="button" class="botao-2 voltar" @click="voltar">{{ t('Voltar para a lista') }}</button>
    <AdminEstado
      :carregando="detalhe.carregando.value" :erro="detalhe.erro.value" :tem="!!teste"
      :vazio="t('Teste não encontrado.')" @tentar="detalhe.carregar"
    >
      <template v-if="teste">
        <header class="topo">
          <div>
            <h2>{{ teste.titulo || teste.versao }}</h2>
            <small class="apagado">{{ produto(teste.produto) }} <code>{{ teste.versao }}</code> · {{ quandoAdmin(teste.criadoEm) }}</small>
          </div>
          <span class="etiqueta" :class="classeStatus(teste.status)">{{ rotuloStatus(teste.status) }}</span>
        </header>

        <div v-if="aviso" class="resultado" role="status">
          <p class="ok">{{ aviso }}</p>
          <template v-if="acompanhar">
            <code>{{ acompanhar }}</code>
            <button type="button" class="botao-2" @click="abrirLink">{{ t('Acompanhar publicação') }}</button>
          </template>
        </div>
        <p v-if="erroLink" class="erro" role="alert">{{ erroLink }}</p>

        <div class="canal">
          <p :class="{ apagado: teste.avisadoEm }">{{ teste.avisadoEm ? t('Avisado no canal de testes {quando}.', { quando: quandoAdmin(teste.avisadoEm) }) : t('Este teste ainda não foi avisado no canal.') }}</p>
          <button v-if="emAndamento" type="button" class="botao-2" @click="pedir('avisar')">{{ t('Avisar no canal') }}</button>
        </div>

        <h3>{{ t('Itens') }}<span v-if="teste.itens.length" class="apagado">{{ t('{a} de {b} decididos', { a: decididos(teste), b: teste.itens.length }) }}</span></h3>
        <p v-if="!teste.itens.length" class="apagado">{{ t('Este teste não tem itens para decidir.') }}</p>
        <ul v-else class="itens">
          <AdminItem v-for="i in teste.itens" :key="i.id" :teste="teste.id" :item="i" :aberto="emAndamento" @aprovar="pedir('aprovar', i)" @reprovar="pedir('reprovar', i)" />
        </ul>

        <!-- Testes de antes dos itens: o veredito era da versão inteira. -->
        <h3 v-if="teste.vereditos.length">{{ t('Vereditos') }}<span class="apagado">{{ t('{a} aprovadas, {b} bugadas', { a: teste.aprovadas, b: teste.bugadas }) }}</span></h3>
        <ul v-if="teste.vereditos.length" class="vereditos">
          <li v-for="(v, i) in teste.vereditos" :key="`${v.tester}-${i}`">
            <div class="cabeca-veredito">
              <strong>{{ v.tester }}</strong>
              <span class="etiqueta" :class="v.status === 'aprovada' ? 'bom' : 'ruim'">{{ v.status === 'aprovada' ? t('Aprovada') : t('Bugada') }}</span>
              <small class="apagado">{{ quandoAdmin(v.em) }}</small>
            </div>
            <p v-if="v.mensagem" class="mensagem">{{ v.mensagem }}</p>
          </li>
        </ul>

        <footer v-if="emAndamento" class="acoes">
          <small v-if="podePublicar && faltam" id="falta-decidir" class="apagado falta">{{ faltam === 1 ? t('Falta decidir 1 item para publicar.') : t('Faltam decidir {n} itens para publicar.', { n: faltam }) }}</small>
          <button type="button" class="botao-2 perigo" @click="pedir('encerrar')">{{ t('Encerrar teste') }}</button>
          <button v-if="podePublicar" type="button" class="botao" :disabled="!!faltam" :aria-describedby="faltam ? 'falta-decidir' : undefined" @click="pedir('publicar')">{{ t('Publicar versão estável') }}</button>
        </footer>
      </template>
    </AdminEstado>
  </section>

  <Modal :aberto="dialogo === 'aprovar'" :titulo="t('Aprovar este item?')" @fechar="dialogo = ''">
    <div v-if="item" class="form">
      <p><strong>{{ item.titulo }}</strong></p>
      <p>{{ item.pr?.numero ? t('O PR #{n} entra no código principal. Não dá para desfazer por aqui.', { n: item.pr.numero }) : t('A mudança entra no código principal. Não dá para desfazer por aqui.') }}</p>
      <p v-if="item.resumo.comBug + item.resumo.naoFunciona" class="atencao">{{ t('Atenção: {a} com bug e {b} não funciona.', { a: item.resumo.comBug, b: item.resumo.naoFunciona }) }}</p>
      <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    </div>
    <template #botoes>
      <button type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="ocupado" @click="aprovarItem">{{ ocupado ? t('Aprovando…') : erroAcao ? t('Tentar de novo') : t('Aprovar item') }}</button>
    </template>
  </Modal>

  <Modal :aberto="dialogo === 'reprovar'" :titulo="t('Reprovar este item?')" @fechar="dialogo = ''">
    <form v-if="item" id="form-reprovar" class="form" @submit.prevent="reprovarItem">
      <p><strong>{{ item.titulo }}</strong></p>
      <label class="campo-form"><span>{{ t('Motivo') }}</span><textarea v-model="motivo" rows="4" class="texto" maxlength="1000" required :placeholder="t('O que precisa mudar antes de entrar?')" /></label>
      <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button type="submit" form="form-reprovar" class="botao-2 perigo" :disabled="ocupado || !motivo.trim()">{{ ocupado ? t('Reprovando…') : t('Reprovar item') }}</button>
    </template>
  </Modal>

  <Modal :aberto="dialogo === 'avisar'" :titulo="t('Avisar no canal')" @fechar="dialogo = ''">
    <p v-if="!jaAvisado">{{ t('Mandar o aviso deste teste no canal de testes?') }}</p>
    <p v-if="erroAcao" :class="jaAvisado ? 'atencao' : 'erro'" role="alert">{{ erroAcao }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" :disabled="ocupado" @click="avisar">{{ ocupado ? t('Avisando…') : jaAvisado ? t('Avisar de novo') : t('Avisar no canal') }}</button>
    </template>
  </Modal>

  <Modal :aberto="dialogo === 'encerrar'" :titulo="t('Encerrar teste?')" @fechar="dialogo = ''">
    <p>{{ t('Os testers deixam de ver a versão {versao}. Nada é publicado.', { versao: teste?.versao ?? '' }) }}</p>
    <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button type="button" class="botao-2 perigo" :disabled="ocupado" @click="encerrar">{{ ocupado ? t('Encerrando…') : t('Encerrar teste') }}</button>
    </template>
  </Modal>

  <Modal :aberto="dialogo === 'publicar'" :titulo="t('Publicar versão estável')" @fechar="dialogo = ''">
    <form id="form-publicar" class="form" @submit.prevent="publicar">
      <p>{{ t('A versão vai para todos os jogadores. Para confirmar, digite {versao}.', { versao: teste?.versao ?? '' }) }}</p>
      <p v-if="teste?.bugadas" class="atencao">{{ t('Atenção: {n} testers marcaram esta versão como bugada.', { n: teste.bugadas }) }}</p>
      <label class="campo-form"><span>{{ t('Versão') }}</span><input v-model="versao" class="texto" autocomplete="off" spellcheck="false"></label>
      <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
    </form>
    <template #botoes>
      <button type="button" class="botao-2" @click="dialogo = ''">{{ t('Cancelar') }}</button>
      <button type="submit" form="form-publicar" class="botao" :disabled="ocupado || !versaoConfere">{{ ocupado ? t('Publicando…') : t('Publicar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.testes, .vereditos { list-style: none; margin: 0; padding: 0; }
.testes li + li, .vereditos li + li { border-top: 1px solid var(--borda); }
.teste { width: 100%; display: flex; align-items: center; gap: 20px; padding: 14px 8px; background: none; border: 0; color: var(--texto); text-align: left; }
.teste:hover { background: var(--superficie-2); }
.nome { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
.conta { font-size: 14px; color: var(--apagado); white-space: nowrap; font-variant-numeric: tabular-nums; }
.itens { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 14px; }
.falta { margin-right: auto; align-self: center; }
textarea { resize: vertical; }
.voltar { align-self: flex-start; }
.canal { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
h3 { margin: 0; font-size: 16px; }
h3 span { font-weight: 400; font-size: 14px; margin-left: 8px; }
.vereditos li { padding: 14px 0; }
.cabeca-veredito { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.mensagem { margin-top: 6px; white-space: pre-line; overflow-wrap: anywhere; line-height: 1.5; }
.resultado { display: flex; flex-direction: column; align-items: flex-start; gap: 10px; padding: 14px 16px; background: var(--superficie-2); border-left: 3px solid #4ade80; }
code { color: var(--lilas-claro); font-size: 13px; overflow-wrap: anywhere; }
.acoes { display: flex; justify-content: flex-end; gap: 12px; flex-wrap: wrap; padding-top: 16px; border-top: 1px solid var(--borda); }
</style>
