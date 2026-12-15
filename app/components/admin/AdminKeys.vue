<script setup lang="ts">
// Keys: criar por tipo, lista com filtro e revogar; embaixo, contas e cargos do Discord.
import { chamarAdmin, diaAdmin, quandoAdmin, tipoKey, TIPOS_KEY, useAcaoAdmin, useAdmin, useCargaAdmin, type KeyAdmin, type KeyNova } from '~/composables/useAdmin'

const VALIDADE_BETA = '2027-01-01'
const QUANTIDADE_MAX = 50

const admin = useAdmin()
const owner = computed(() => admin.value?.nivel === 'owner')
const nomeTipo = (tipo: string) => t(tipoKey(tipo)?.nome ?? tipo)

// --- Criar --------------------------------------------------------------------
const criacao = useAcaoAdmin()
const tipo = ref('tester')
const quantidade = ref(1)
const nota = ref('')
const validade = ref('')
const novas = ref<KeyNova[]>([])
const copiada = ref('')
const opcoesCriar = computed(() => TIPOS_KEY.filter((x) => owner.value || !x.soOwner).map((x) => ({ valor: x.tipo, rotulo: t(x.nome), detalhe: t(x.texto) })))
watch(tipo, (v) => (validade.value = v === 'premium_beta' ? VALIDADE_BETA : ''))

const criar = () => criacao.agir(async () => {
  novas.value = await chamarAdmin<KeyNova[]>('admin_criar_keys', {
    // Vale até o fim do dia escolhido.
    pedido: { tipo: tipo.value, quantidade: quantidade.value, nota: nota.value, expiraEm: validade.value ? `${validade.value}T23:59:59Z` : null },
  })
  nota.value = ''
  quantidade.value = 1
  void keys.carregar()
})
const copiar = (texto: string) => criacao.agir(async () => {
  await navigator.clipboard.writeText(texto)
  copiada.value = texto
})
const todas = computed(() => novas.value.map((k) => k.key).join('\n'))
/** Ao fechar, as keys somem da memória: só aparecem uma vez. */
function fecharNovas() {
  novas.value = []
  copiada.value = ''
  criacao.erro.value = ''
}

// --- Lista --------------------------------------------------------------------
const filtro = ref('')
const opcoesFiltro = computed(() => [{ valor: '', rotulo: t('Todos os tipos') }, ...TIPOS_KEY.map((x) => ({ valor: x.tipo as string, rotulo: t(x.nome) }))])
const keys = useCargaAdmin(() => chamarAdmin<KeyAdmin[]>('admin_keys', { tipo: filtro.value }))
onMounted(() => void keys.carregar())
watch(filtro, () => {
  keys.limpar()
  void keys.carregar()
})

const usada = (k: KeyAdmin) => !!(k.resgatadaEm || k.resgatadaPor)
function statusKey(k: KeyAdmin) {
  if (k.revogada) return { classe: 'ruim', rotulo: t('Revogada') }
  if (k.expiraEm && Date.parse(k.expiraEm) < Date.now()) return { classe: '', rotulo: t('Expirada') }
  if (usada(k)) return { classe: 'bom', rotulo: t('Em uso') }
  return { classe: 'espera', rotulo: k.convidado ? t('Enviada') : t('Não usada') }
}
const donoKey = (k: KeyAdmin) => k.resgatadaPor?.nome || k.convidado?.nome || k.nota || t('sem nome')
const podeRevogar = (k: KeyAdmin) => !k.revogada && (owner.value || !tipoKey(k.tipo)?.soOwner)

// --- Revogar ------------------------------------------------------------------
const revogacao = useAcaoAdmin()
const revogando = ref<KeyAdmin | null>(null)
const aviso = ref('')
function pedirRevogar(k: KeyAdmin) {
  aviso.value = ''
  revogacao.erro.value = ''
  revogando.value = k
}
const perda = computed(() => {
  const k = revogando.value
  if (!k) return ''
  if (!usada(k)) return t('Ninguém usou esta key ainda: ela só deixa de funcionar.')
  return t('{nome} perde {perda}.', { nome: donoKey(k), perda: t(tipoKey(k.tipo)?.perde ?? _t('o que esta key liberou')) })
})
const revogar = () => revogacao.agir(async () => {
  const k = revogando.value
  if (!k) return
  await chamarAdmin('admin_revogar_key', { id: k.id })
  aviso.value = t('Key de {nome} revogada.', { nome: donoKey(k) })
  revogando.value = null
  void keys.carregar()
})
</script>

<template>
  <section class="cartao bloco">
    <h2>{{ t('Criar keys') }}</h2>
    <form class="form" @submit.prevent="criar">
      <div class="campos">
        <div class="campo-form tipo"><span>{{ t('Tipo') }}</span><Seletor v-model="tipo" :rotulo="t('Tipo de key')" :opcoes="opcoesCriar" /></div>
        <label class="campo-form curto"><span>{{ t('Quantidade') }}</span><input v-model.number="quantidade" type="number" class="texto" min="1" :max="QUANTIDADE_MAX" step="1" required></label>
        <label v-if="tipo === 'premium_beta'" class="campo-form curto"><span>{{ t('Válida até') }}</span><input v-model="validade" type="date" class="texto" required></label>
        <label class="campo-form nota"><span>{{ t('Nota (opcional)') }}</span><input v-model="nota" class="texto" maxlength="200" autocomplete="off" :placeholder="t('Para quem é')"></label>
      </div>
      <p v-if="criacao.erro.value && !novas.length" class="erro" role="alert">{{ criacao.erro.value }}</p>
      <div class="topo">
        <small class="apagado">{{ t(tipoKey(tipo)?.texto ?? '') }}</small>
        <button type="submit" class="botao" :disabled="criacao.ocupado.value">{{ criacao.ocupado.value ? t('Criando…') : t('Criar keys') }}</button>
      </div>
    </form>
  </section>

  <section class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Keys criadas') }}</h2>
      <Seletor v-model="filtro" :rotulo="t('Filtrar por tipo')" :opcoes="opcoesFiltro" />
    </header>
    <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>
    <AdminEstado
      :carregando="keys.carregando.value" :erro="keys.erro.value" :tem="!!keys.dados.value?.length"
      :vazio="filtro ? t('Nenhuma key deste tipo.') : t('Nenhuma key ainda. Crie a primeira acima.')" @tentar="keys.carregar"
    >
      <div class="rolagem">
        <table>
          <thead>
            <tr>
              <th scope="col">{{ t('Tipo') }}</th><th scope="col">{{ t('Status') }}</th><th scope="col">{{ t('Usada por') }}</th>
              <th scope="col">{{ t('Para') }}</th><th scope="col">{{ t('Criada') }}</th><th scope="col">{{ t('Validade') }}</th>
              <th scope="col"><span class="so-leitor">{{ t('Ações') }}</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="k in keys.dados.value" :key="k.id">
              <td><strong>{{ nomeTipo(k.tipo) }}</strong></td>
              <td><span class="etiqueta" :class="statusKey(k).classe">{{ statusKey(k).rotulo }}</span></td>
              <td>{{ k.resgatadaPor?.nome || '—' }}<small v-if="k.resgatadaEm" class="apagado sub">{{ quandoAdmin(k.resgatadaEm) }}</small></td>
              <td>{{ k.convidado?.nome || (k.nota ? '' : '—') }}<small v-if="k.nota" class="apagado sub">{{ k.nota }}</small></td>
              <td>{{ quandoAdmin(k.criadaEm) }}</td>
              <td>{{ diaAdmin(k.expiraEm) }}</td>
              <td class="fim">
                <button v-if="podeRevogar(k)" type="button" class="botao-2 perigo" :aria-label="t('Revogar a key de {nome}', { nome: donoKey(k) })" @click="pedirRevogar(k)">{{ t('Revogar') }}</button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </AdminEstado>
  </section>

  <AdminContas />
  <AdminCargos />

  <Modal :aberto="!!novas.length" :titulo="novas.length > 1 ? t('{n} keys criadas', { n: novas.length }) : t('Key criada')" largo @fechar="fecharNovas">
    <div class="form">
      <p>{{ t('Copie agora: não aparece de novo depois que você fechar.') }}</p>
      <ul class="novas">
        <li v-for="k in novas" :key="k.id">
          <code class="key">{{ k.key }}</code>
          <button v-if="novas.length > 1" type="button" class="botao-2" :aria-label="t('Copiar a key {key}', { key: k.key })" @click="copiar(k.key)">{{ copiada === k.key ? t('Copiado!') : t('Copiar') }}</button>
        </li>
      </ul>
      <p v-if="criacao.erro.value" class="erro" role="alert">{{ criacao.erro.value }}</p>
    </div>
    <template #botoes>
      <button type="button" class="botao-2" @click="fecharNovas">{{ t('Fechar') }}</button>
      <button type="button" class="botao" @click="copiar(todas)"><span aria-live="polite">{{ copiada === todas ? t('Copiado!') : novas.length > 1 ? t('Copiar todas') : t('Copiar key') }}</span></button>
    </template>
  </Modal>

  <Modal :aberto="!!revogando" :titulo="t('Revogar esta key?')" @fechar="revogando = null">
    <div v-if="revogando" class="form">
      <p>{{ perda }}</p>
      <p class="apagado">{{ t('Key {tipo}. Não dá para desfazer; para voltar, só com uma key nova.', { tipo: nomeTipo(revogando.tipo) }) }}</p>
      <p v-if="revogacao.erro.value" class="erro" role="alert">{{ revogacao.erro.value }}</p>
    </div>
    <template #botoes>
      <button type="button" class="botao-2" @click="revogando = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao-2 perigo" :disabled="revogacao.ocupado.value" @click="revogar">{{ revogacao.ocupado.value ? t('Revogando…') : t('Revogar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.campos { display: flex; gap: 14px; flex-wrap: wrap; align-items: flex-end; }
.tipo { flex: 1 1 220px; }
/* A lista abre para a direita: o seletor fica na ponta esquerda do cartão. */
.tipo :deep(.lista) { right: auto; left: 0; max-width: 460px; }
.curto { flex: 0 0 150px; }
.nota { flex: 2 1 220px; }
.sub { display: block; overflow-wrap: anywhere; }
.novas { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; max-height: 320px; overflow-y: auto; }
.novas li { display: flex; align-items: center; gap: 8px; }
.novas .key { flex: 1; min-width: 0; padding: 10px 14px; }
</style>
