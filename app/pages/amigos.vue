<script setup lang="ts">
// Amigos: quem usa o Ligeirinho, online ou não, e o que está jogando.
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { carregarAmigos, textoAmigo, useAmigos, useErroAmigos, type Amigo } from '~/composables/useAmigos'

const lista = useAmigos()
const erro = useErroAmigos()
const nick = ref('')
const enviando = ref(false)
const aviso = ref('')
const remover = ref<Amigo | null>(null)
const noApp = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

const online = computed(() => lista.value?.amigos.filter((a) => a.online).length ?? 0)

async function pedir() {
  enviando.value = true
  aviso.value = ''
  try {
    await invoke('amigos_pedir', { nome: nick.value })
    aviso.value = t('Pedido enviado para {nick}.', { nick: nick.value.trim() })
    nick.value = ''
    await carregarAmigos()
  } catch (e) {
    erro.value = String(e)
  } finally {
    enviando.value = false
  }
}

async function acao(f: () => Promise<unknown>) {
  try {
    await f()
    await carregarAmigos()
  } catch (e) {
    erro.value = String(e)
  }
}

const responder = (uuid: string, aceitar: boolean) => acao(() => invoke('amigos_responder', { uuid, aceitar }))
const cancelar = (uuid: string) => acao(() => invoke('amigos_remover', { uuid }))
function confirmarRemocao() {
  const a = remover.value
  remover.value = null
  if (a) void cancelar(a.uuid)
}

onMounted(() => {
  noApp.value = noTauri()
  void carregarAmigos()
  timer = setInterval(() => void carregarAmigos(), 30_000)
})
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <Cabecalho :titulo="t('Amigos')" :sub="lista ? t('{online} online de {total}', { online, total: lista.amigos.length }) : t('Adicione quem também joga com o Ligeirinho.')" />

  <p v-if="!noApp" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para ver os amigos.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
  <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('Adicionar amigo') }}</h2>
    <form class="adicionar" @submit.prevent="pedir()">
      <input v-model="nick" type="text" :placeholder="t('Nick do Minecraft')" maxlength="16" :aria-label="t('Nick do Minecraft do amigo')" autocomplete="off" spellcheck="false">
      <button type="submit" class="botao" :disabled="!noApp || enviando || nick.trim().length < 3">{{ enviando ? t('Enviando…') : t('Mandar pedido') }}</button>
    </form>
    <small class="apagado">{{ t('Seu amigo precisa ter entrado no Ligeirinho ao menos uma vez.') }}</small>
  </section>

  <section v-if="lista?.recebidos.length" class="cartao secao">
    <h2 class="titulo">{{ t('Pedidos recebidos') }}</h2>
    <ul class="pessoas">
      <li v-for="p in lista.recebidos" :key="p.uuid">
        <span class="inicial" aria-hidden="true">{{ p.nome[0] }}</span>
        <span class="nome">{{ p.nome }}</span>
        <span class="espaco" />
        <button type="button" class="botao" @click="responder(p.uuid, true)">{{ t('Aceitar') }}</button>
        <button type="button" class="botao-2" @click="responder(p.uuid, false)">{{ t('Recusar') }}</button>
      </li>
    </ul>
  </section>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('Seus amigos') }}</h2>
    <p v-if="lista && !lista.amigos.length" class="apagado">{{ t('Ainda nenhum. Mande um pedido pelo nick acima.') }}</p>
    <ul class="pessoas">
      <li v-for="a in lista?.amigos ?? []" :key="a.uuid" :class="{ off: !a.online }">
        <span class="inicial" aria-hidden="true">{{ a.nome[0] }}<i class="bolinha" :class="a.online ? (a.status === 'jogando' ? 'jogando' : 'on') : ''" /></span>
        <span class="dados">
          <span class="nome">{{ a.nome }}</span>
          <span class="apagado">{{ textoAmigo(a) }}</span>
        </span>
        <span class="espaco" />
        <button type="button" class="link perigo" @click="remover = a">{{ t('Remover') }}</button>
      </li>
    </ul>
  </section>

  <section v-if="lista?.enviados.length" class="cartao secao">
    <h2 class="titulo">{{ t('Pedidos enviados') }}</h2>
    <ul class="pessoas">
      <li v-for="p in lista.enviados" :key="p.uuid">
        <span class="inicial" aria-hidden="true">{{ p.nome[0] }}</span>
        <span class="nome">{{ p.nome }}</span>
        <span class="espaco" />
        <button type="button" class="link" @click="cancelar(p.uuid)">{{ t('Cancelar') }}</button>
      </li>
    </ul>
  </section>

  <Modal :aberto="!!remover" :titulo="t('Remover amigo?')" @fechar="remover = null">
    <p v-if="remover">{{ t('{nome} sai da sua lista e você some da lista dele.', { nome: remover.nome }) }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="remover = null">{{ t('Cancelar') }}</button>
      <button type="button" class="botao" @click="confirmarRemocao()">{{ t('Remover') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.secao { padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; }
.secao h2 { margin: 0; font-size: 20px; }
.adicionar { display: flex; gap: 10px; flex-wrap: wrap; }
.adicionar input { flex: 1; min-width: 200px; background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 10px 12px; font: inherit; font-size: 14px; }
.pessoas { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
.pessoas li { display: flex; align-items: center; gap: 12px; }
.pessoas li.off { opacity: 0.6; }
.inicial { position: relative; width: 34px; height: 34px; flex: none; display: grid; place-items: center; background: var(--superficie-2); border: 1px solid var(--borda-forte); font-weight: 700; text-transform: uppercase; color: var(--lilas-claro); }
.bolinha { position: absolute; right: -4px; bottom: -4px; width: 11px; height: 11px; border-radius: 50%; background: #5b5670; border: 2px solid var(--superficie); }
.bolinha.on { background: #4ade80; }
.bolinha.jogando { background: var(--roxo, #7c3aed); }
.dados { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.dados .apagado { font-size: 13px; word-break: break-word; }
.nome { font-weight: 600; }
.espaco { flex: 1; }
.link { background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; padding: 0; font-size: 14px; }
.perigo { color: #fca5a5; }
.erro { color: #fca5a5; margin: 0; }
.ok { color: #86efac; margin: 0; }
</style>
