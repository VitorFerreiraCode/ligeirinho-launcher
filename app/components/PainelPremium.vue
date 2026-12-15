<script setup lang="ts">
// Configurações › Premium: mostra o Premium da conta, os computadores e os níveis. Keys são ativadas em Ativar key.
import { textoPremium, useConta } from '~/composables/useConta'
import { haQuanto } from '~/composables/useInstancias'
import { carregarPremium, nivelDe, NIVEIS, usePremium } from '~/composables/usePremium'
import { desconectarComputador, listarComputadores, type Computador } from '~/composables/useSessaoApi'

const premium = usePremium()
const conta = useConta()
const carregando = ref(true)
const erroCarga = ref('')
const erro = ref('')

const atual = computed(() => NIVEIS.find((n) => n.tipo === premium.value?.tipo) ?? null)
/** Premium que veio da conta (pioneiro ou key nova), sem key antiga em uso. */
const daConta = computed(() => (!atual.value && conta.value?.premium.ativo ? conta.value.premium : null))
const computadores = ref<Computador[]>([])
const limite = ref(2)
const desconectando = ref('')

async function carregarComputadores() {
  try {
    const r = await listarComputadores()
    computadores.value = r.dispositivos
    limite.value = r.limite
  } catch {
    computadores.value = []
  }
}

async function desconectar(id: string) {
  desconectando.value = id
  erro.value = ''
  try {
    await desconectarComputador(id)
    await carregarComputadores()
  } catch (e) {
    erro.value = String(e)
  } finally {
    desconectando.value = ''
  }
}

onMounted(async () => {
  try {
    await carregarPremium()
    void carregarComputadores()
  } catch (e) {
    erroCarga.value = String(e)
  } finally {
    carregando.value = false
  }
})
</script>

<template>
  <section class="cartao secao">
    <h2 class="titulo">{{ t('Premium') }}</h2>
    <p v-if="carregando" class="apagado">{{ t('Carregando…') }}</p>
    <p v-else-if="erroCarga" class="erro">{{ erroCarga }}</p>

    <template v-else>
      <div v-if="atual" class="atual">
        <span class="selo">{{ t(atual.nome) }}</span>
        <div class="dados">
          <strong>{{ t(atual.texto) }}</strong>
          <span class="apagado pequeno">
            {{ premium?.key }}<template v-if="premium?.email"> · {{ premium.email }}</template>
            <template v-if="premium?.desde"> · {{ t('ativada {quando}', { quando: haQuanto(premium.desde) }) }}</template>
          </span>
        </div>
      </div>
      <div v-else-if="daConta" class="atual">
        <span class="selo">{{ t('Premium') }}</span>
        <div class="dados"><strong>{{ textoPremium(daConta) }}</strong></div>
      </div>
      <p v-else class="apagado">{{ t('Você ainda não tem Premium. Se tiver uma key, use Ativar key.') }}</p>
      <p class="apagado pequeno">{{ t('A key fica presa à sua conta do Minecraft (o personagem com que você entrou), não a este computador.') }}</p>
      <NuxtLink :to="{ path: '/configuracoes', query: { secao: 'key' } }" class="botao-2 auto">{{ t('Ativar key') }}</NuxtLink>
      <p v-if="erro" class="erro" role="alert">{{ erro }}</p>

      <div>
        <h3>{{ t('Computadores ({n} de {max})', { n: computadores.length, max: limite }) }}</h3>
        <p class="apagado pequeno">{{ t('Sua conta fica em até {max} computadores e só um usa por vez: entrar num desconecta o outro. Para usar um terceiro, desconecte um daqui.', { max: limite }) }}</p>
        <ul class="computadores">
          <li v-for="c in computadores" :key="c.id">
            <strong>{{ c.nome }}</strong>
            <span v-if="c.este" class="chip">{{ t('Este computador') }}</span>
            <span v-else-if="c.vistoEm" class="apagado pequeno">{{ t('usado {quando}', { quando: haQuanto(c.vistoEm) }) }}</span>
            <span class="espaco" />
            <button type="button" class="link perigo" :disabled="desconectando === c.id" @click="desconectar(c.id)">{{ t('Desconectar') }}</button>
          </li>
        </ul>
      </div>

      <div>
        <h3>{{ t('Níveis') }}</h3>
        <p class="apagado pequeno">{{ t('Só dá para trocar por uma key de nível maior; a antiga deixa de valer.') }}</p>
        <ol class="niveis">
          <li v-for="(n, i) in NIVEIS" :key="n.tipo" :class="{ ativo: n.tipo === premium?.tipo, abaixo: i < nivelDe(premium?.tipo ?? null) }">
            <strong>{{ t(n.nome) }}</strong>
            <span class="apagado pequeno">{{ t(n.texto) }}</span>
          </li>
        </ol>
      </div>
    </template>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 22px; }
h3 { margin: 0 0 8px; font-size: 15px; }
p { margin: 0; }
.atual { display: flex; align-items: center; gap: 16px; padding: 16px; background: var(--superficie-2); border-left: 3px solid var(--roxo); }
.selo { padding: 6px 12px; background: var(--roxo); color: #fff; font-weight: 800; font-style: italic; white-space: nowrap; }
.dados { display: flex; flex-direction: column; gap: 2px; }
.auto { align-self: flex-start; }
.erro { color: #fca5a5; }
.computadores { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
.computadores li { display: flex; align-items: center; gap: 10px; padding: 10px 12px; background: var(--superficie-2); }
.espaco { flex: 1; }
.niveis { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
.niveis li { display: flex; gap: 12px; align-items: baseline; padding: 8px 12px; border-left: 3px solid transparent; }
.niveis li strong { min-width: 140px; }
.niveis li.ativo { background: var(--superficie-2); border-left-color: var(--roxo); }
.niveis li.abaixo { opacity: 0.5; }
.link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 14px; cursor: pointer; }
.link:disabled { opacity: 0.5; cursor: default; }
.link.perigo { color: #fca5a5; }
</style>
