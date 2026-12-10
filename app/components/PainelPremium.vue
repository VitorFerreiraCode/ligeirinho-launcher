<script setup lang="ts">
// Configurações › Premium: mostra a key em uso, ativa uma nova (com e-mail) e explica os níveis.
import { haQuanto } from '~/composables/useInstancias'
import { ativarPremium, carregarPremium, mascaraKey, nivelDe, NIVEIS, usePremium } from '~/composables/usePremium'
import { desconectarComputador, listarComputadores, type Computador } from '~/composables/useSessaoApi'

const premium = usePremium()
const carregando = ref(true)
const erroCarga = ref('')
const key = ref('')
const email = ref('')
const enviando = ref(false)
const erro = ref('')
const ativada = ref(false)

const atual = computed(() => NIVEIS.find((n) => n.tipo === premium.value?.tipo) ?? null)
const melhorPossivel = computed(() => nivelDe(premium.value?.tipo ?? null) < NIVEIS.length - 1)
const keyCompleta = computed(() => key.value.length === 24)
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
    email.value = premium.value?.email ?? ''
    void carregarComputadores()
  } catch (e) {
    erroCarga.value = String(e)
  } finally {
    carregando.value = false
  }
})

async function ativar() {
  enviando.value = true
  erro.value = ''
  ativada.value = false
  try {
    await ativarPremium(key.value, email.value)
    key.value = ''
    ativada.value = true
  } catch (e) {
    erro.value = String(e)
  } finally {
    enviando.value = false
  }
}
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
      <p v-else class="apagado">{{ t('Você ainda não tem Premium. O Premium sempre vem de uma key: cole a sua abaixo.') }}</p>
      <p class="apagado pequeno">{{ t('A key fica presa à sua conta do Minecraft (o personagem com que você entrou), não a este computador.') }}</p>

      <form v-if="melhorPossivel" class="form" @submit.prevent="ativar">
        <h3>{{ atual ? t('Trocar por uma key melhor') : t('Ativar uma key') }}</h3>
        <label class="campo-form">
          <span>{{ t('Key') }}</span>
          <input
            class="texto mono" :value="key" placeholder="LIGE-XXXX-XXXX-XXXX-XXXX" autocomplete="off" spellcheck="false"
            @input="key = mascaraKey(($event.target as HTMLInputElement).value)"
          >
        </label>
        <label class="campo-form">
          <span>{{ t('E-mail (opcional)') }}</span>
          <input v-model="email" class="texto" type="email" placeholder="voce@exemplo.com" autocomplete="email">
          <small class="apagado">{{ t('Só para a gente falar com você se precisar de ajuda com a key.') }}</small>
        </label>
        <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
        <p v-if="ativada" class="ok" role="status">{{ t('Key ativada. Bom jogo!') }}</p>
        <button type="submit" class="botao" :disabled="enviando || !keyCompleta">
          {{ enviando ? t('Ativando…') : t('Ativar') }}
        </button>
      </form>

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
.form { display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
.campo-form { display: flex; flex-direction: column; gap: 6px; width: 100%; max-width: 420px; }
.texto { width: 100%; padding: 10px 12px; background: var(--superficie-2); border: 1px solid var(--borda-forte); color: var(--texto); font: inherit; }
.texto:focus { outline: 2px solid var(--roxo); outline-offset: -1px; }
.mono { font-family: ui-monospace, monospace; letter-spacing: 1px; }
.erro { color: #fca5a5; }
.ok { color: #4ade80; }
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
