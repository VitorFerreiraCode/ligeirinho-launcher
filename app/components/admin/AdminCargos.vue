<script setup lang="ts">
// Cargos do Discord: qual cargo do servidor cada tipo de key entrega.
import { chamarAdmin, useAcaoAdmin, useCargaAdmin, type CargoDiscord, type CargosDiscord } from '~/composables/useAdmin'

const TIPOS = [
  { id: 'tester', nome: _t('Tester') },
  { id: 'beta', nome: _t('Premium Beta') },
  { id: 'premium', nome: _t('Premium Vitalício') },
  { id: 'dev', nome: _t('Dev') },
  { id: 'admin', nome: _t('Admin') },
  { id: 'owner', nome: _t('Owner') },
] as const

const escolha = reactive<Record<string, string>>({})
const salvo = ref('')
const aviso = ref('')
const { ocupado, erro, agir } = useAcaoAdmin()

/** Só os tipos com cargo: o que fica de fora perde o cargo na API. */
const montar = () => Object.fromEntries(TIPOS.filter((x) => escolha[x.id]).map((x) => [x.id, escolha[x.id]])) as CargosDiscord

const carga = useCargaAdmin(async () => {
  const [cargos, atuais] = await Promise.all([chamarAdmin<CargoDiscord[]>('admin_cargos'), chamarAdmin<CargosDiscord>('admin_cargos_discord')])
  for (const x of TIPOS) escolha[x.id] = atuais[x.id] ?? ''
  salvo.value = JSON.stringify(montar())
  return cargos
})
onMounted(() => void carga.carregar())

const mudou = computed(() => JSON.stringify(montar()) !== salvo.value)
watch(mudou, (m) => {
  if (m) aviso.value = ''
})

const cargos = computed(() => carga.dados.value ?? [])
// Tester é obrigatório na API: sem a opção "Nenhum".
const opcoes = (id: string) => [
  ...(id === 'tester' ? [] : [{ valor: '', rotulo: t('Nenhum cargo') }]),
  ...cargos.value.map((c) => ({ valor: c.id, rotulo: c.nome })),
]
function cor(id: string) {
  const c = cargos.value.find((x) => x.id === escolha[id])?.cor
  if (typeof c === 'number') return c ? `#${c.toString(16).padStart(6, '0')}` : ''
  return c ?? ''
}

const salvar = () => agir(async () => {
  const novos = montar()
  await chamarAdmin('admin_salvar_cargos_discord', { cargos: novos })
  salvo.value = JSON.stringify(novos)
  aviso.value = t('Cargos salvos.')
})
</script>

<template>
  <section class="cartao bloco">
    <div>
      <h2>{{ t('Cargos do Discord') }}</h2>
      <p class="apagado sub">{{ t('O cargo do servidor que a pessoa recebe ao ativar cada tipo de key.') }}</p>
    </div>
    <AdminEstado
      :carregando="carga.carregando.value" :erro="carga.erro.value" :tem="!!cargos.length"
      :vazio="t('O servidor do Discord não tem cargos para escolher.')" @tentar="carga.carregar"
    >
      <form class="form" @submit.prevent="salvar">
        <div class="grade">
          <div v-for="x in TIPOS" :key="x.id" class="campo-form">
            <span class="nome"><i class="cor" :style="{ background: cor(x.id) || 'var(--borda-forte)' }" aria-hidden="true" />{{ t(x.nome) }}</span>
            <Seletor
              v-model="escolha[x.id]" :rotulo="t('Cargo para {tipo}', { tipo: t(x.nome) })" :opcoes="opcoes(x.id)"
              :vazio="escolha[x.id] ? t('Cargo apagado no Discord') : t('Escolha um cargo')" :desativado="ocupado"
            />
          </div>
        </div>
        <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>
        <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
        <div class="topo">
          <small class="apagado">{{ escolha.tester ? '' : t('O cargo de tester é obrigatório.') }}</small>
          <button type="submit" class="botao" :disabled="ocupado || !mudou || !escolha.tester">{{ ocupado ? t('Salvando…') : t('Salvar cargos') }}</button>
        </div>
      </form>
    </AdminEstado>
  </section>
</template>

<style scoped>
.sub { margin-top: 4px; }
.grade { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 16px; }
.nome { display: flex; align-items: center; gap: 8px; font-weight: 600; }
.cor { width: 10px; height: 10px; border-radius: 50%; flex: none; }
</style>
