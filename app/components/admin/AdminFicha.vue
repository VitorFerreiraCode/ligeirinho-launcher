<script setup lang="ts">
// Ficha do jogador: dados da conta, keys, computadores e suspensão.
import { SELOS } from '~/composables/useConta'
import { chamarAdmin, diaAdmin, premiumAdmin, quandoAdmin, tipoKey, useAcaoAdmin, useCargaAdmin, type ContaAdmin, type FichaConta } from '~/composables/useAdmin'

const props = defineProps<{ conta: ContaAdmin | null }>()
defineEmits<{ fechar: [] }>()

const carga = useCargaAdmin(() => chamarAdmin<FichaConta>('admin_conta', { uuid: props.conta!.uuid }))
const ficha = computed(() => carga.dados.value)
const { ocupado, erro, agir } = useAcaoAdmin()
const aviso = ref('')
const suspendendo = ref(false)
const motivo = ref('')
const prazo = ref('')
/** Computador esperando a confirmação para sair da lista. */
const removendo = ref('')

watch(() => props.conta, (c) => {
  carga.limpar()
  erro.value = ''
  aviso.value = ''
  suspendendo.value = false
  removendo.value = ''
  if (c) void carga.carregar()
})

const nome = computed(() => props.conta?.nome || props.conta?.uuid || '')
const nomeSelo = (s: string) => (SELOS[s] ? t(SELOS[s].nome) : s)
// sv-SE escreve AAAA-MM-DD, o formato do campo de data.
const hoje = () => new Date().toLocaleDateString('sv-SE')
const dados = computed(() => {
  const f = ficha.value
  if (!f) return []
  return [
    { nome: t('Nível'), valor: f.nivel ? nomeSelo(f.nivel) : '—' },
    { nome: t('Premium'), valor: premiumAdmin(f.premium) },
    { nome: t('Discord'), valor: f.discordId || t('Não vinculado') },
    { nome: t('Primeira entrada'), valor: quandoAdmin(f.primeiroLoginEm) },
    { nome: t('Último acesso'), valor: quandoAdmin(f.ultimoAcesso) },
    { nome: t('Bugs relatados'), valor: f.bugs },
    { nome: t('Relatos úteis'), valor: f.relatosUteis },
  ]
})

function pedirSuspensao() {
  motivo.value = ''
  prazo.value = ''
  erro.value = ''
  aviso.value = ''
  suspendendo.value = true
}
/** Faz a ação na conta aberta e recarrega a ficha. */
const mudar = (comando: string, texto: string, extra: Record<string, unknown> = {}) => agir(async () => {
  const c = props.conta
  if (!c) return
  aviso.value = ''
  await chamarAdmin(comando, { uuid: c.uuid, ...extra })
  // Fechou ou trocou de jogador durante o pedido: a ficha aberta agora é outra.
  if (props.conta !== c) return
  aviso.value = texto
  suspendendo.value = false
  removendo.value = ''
  await carga.carregar()
})
// Vale até o fim do dia escolhido.
const suspender = () => mudar('admin_suspender_conta', t('Conta suspensa.'), { motivo: motivo.value, ate: prazo.value ? new Date(`${prazo.value}T23:59:59`).toISOString() : null })
const reativar = () => mudar('admin_reativar_conta', t('Conta reativada.'))
const remover = (id: string) => mudar('admin_remover_dispositivo', t('Computador removido.'), { id })
</script>

<template>
  <Modal :aberto="!!conta" :titulo="nome" largo @fechar="$emit('fechar')">
    <AdminEstado :carregando="carga.carregando.value" :erro="carga.erro.value" :tem="!!ficha" :vazio="t('Conta não encontrada.')" @tentar="carga.carregar">
      <div v-if="ficha" class="ficha">
        <div v-if="ficha.selos.length" class="grupo"><span v-for="s in ficha.selos" :key="s" class="etiqueta espera">{{ nomeSelo(s) }}</span></div>

        <div v-if="ficha.suspensa" class="suspensa">
          <strong>{{ ficha.suspensa.ate ? t('Suspensa até {data}', { data: diaAdmin(ficha.suspensa.ate) }) : t('Suspensa sem prazo') }}</strong>
          <p v-if="ficha.suspensa.motivo">{{ ficha.suspensa.motivo }}</p>
        </div>

        <dl>
          <div v-for="d in dados" :key="d.nome"><dt>{{ d.nome }}</dt><dd>{{ d.valor }}</dd></div>
        </dl>

        <section>
          <h3>{{ t('Keys') }}</h3>
          <p v-if="!ficha.keys.length" class="apagado">{{ t('Nenhuma key ativada.') }}</p>
          <ul v-else>
            <li v-for="(k, i) in ficha.keys" :key="i">
              <div class="info"><strong>{{ t(tipoKey(k.tipo)?.nome ?? k.tipo) }}</strong><small class="apagado">{{ t('Ativada {quando}', { quando: quandoAdmin(k.resgatadaEm) }) }}<template v-if="k.expiraEm"> · {{ t('Até {data}', { data: diaAdmin(k.expiraEm) }) }}</template></small></div>
              <span v-if="k.revogada" class="etiqueta ruim">{{ t('Revogada') }}</span>
            </li>
          </ul>
        </section>

        <section>
          <h3>{{ t('Computadores') }}</h3>
          <p v-if="!ficha.dispositivos.length" class="apagado">{{ t('Nenhum computador na lista.') }}</p>
          <ul v-else>
            <li v-for="d in ficha.dispositivos" :key="d.id">
              <div class="info"><strong>{{ d.nome || t('Computador sem nome') }}</strong><small class="apagado">{{ [d.so, quandoAdmin(d.ultimoUso)].filter(Boolean).join(' · ') }}</small></div>
              <span class="etiqueta" :class="{ bom: d.ativo }">{{ d.ativo ? t('Ativo') : t('Inativo') }}</span>
              <template v-if="removendo === d.id">
                <button type="button" class="botao-2" @click="removendo = ''">{{ t('Cancelar') }}</button>
                <button type="button" class="botao-2 perigo" :disabled="ocupado" @click="remover(d.id)">{{ ocupado ? t('Removendo…') : t('Confirmar') }}</button>
              </template>
              <button v-else type="button" class="botao-2 perigo" :disabled="ocupado" :aria-label="t('Remover o computador {nome}', { nome: d.nome || d.id })" @click="removendo = d.id">{{ t('Remover') }}</button>
            </li>
          </ul>
        </section>

        <form v-if="suspendendo" id="form-suspender" class="form" @submit.prevent="suspender">
          <h3>{{ t('Suspender conta') }}</h3>
          <label class="campo-form"><span>{{ t('Motivo') }}</span><textarea v-model="motivo" rows="3" class="texto" maxlength="1000" required :placeholder="t('O jogador vê este motivo.')" /></label>
          <label class="campo-form"><span>{{ t('Até (vazio = sem prazo)') }}</span><input v-model="prazo" type="date" class="texto" :min="hoje()"></label>
        </form>
      </div>
    </AdminEstado>
    <p v-if="aviso" class="ok retorno" role="status">{{ aviso }}</p>
    <p v-if="erro" class="erro retorno" role="alert">{{ erro }}</p>

    <template #botoes>
      <template v-if="suspendendo">
        <button type="button" class="botao-2" @click="suspendendo = false">{{ t('Cancelar') }}</button>
        <button type="submit" form="form-suspender" class="botao-2 perigo" :disabled="ocupado || !motivo.trim()">{{ ocupado ? t('Suspendendo…') : t('Suspender conta') }}</button>
      </template>
      <template v-else>
        <button v-if="ficha?.suspensa" type="button" class="botao-2" :disabled="ocupado" @click="reativar">{{ t('Reativar conta') }}</button>
        <button v-else-if="ficha" type="button" class="botao-2 perigo" :disabled="ocupado" @click="pedirSuspensao">{{ t('Suspender') }}</button>
        <button type="button" class="botao" @click="$emit('fechar')">{{ t('Fechar') }}</button>
      </template>
    </template>
  </Modal>
</template>

<style scoped>
.ficha { display: flex; flex-direction: column; gap: 20px; }
.grupo { display: flex; gap: 6px; flex-wrap: wrap; }
.suspensa { padding: 12px 16px; background: var(--superficie-2); border-left: 3px solid #f87171; overflow-wrap: anywhere; }
.suspensa strong { color: #fca5a5; }
dl { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 14px; margin: 0; }
dt { color: var(--apagado); font-size: 13px; }
dd { margin: 2px 0 0; font-weight: 600; overflow-wrap: anywhere; }
h3 { margin: 0 0 8px; font-size: 16px; }
ul { list-style: none; margin: 0; padding: 0; }
li { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--borda); }
.info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
textarea { resize: vertical; }
.retorno { margin-top: 16px; }
</style>
