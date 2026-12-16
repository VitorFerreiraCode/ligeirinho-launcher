<script setup lang="ts">
// Um item do teste: PR, contadores, relatos (mensagem, print e log) e a decisão.
import { invoke } from '@tauri-apps/api/core'
import { chamarAdmin, quandoAdmin, useAcaoAdmin, type ItemAdmin, type RelatoTeste } from '~/composables/useAdmin'

const props = defineProps<{ teste: string; item: ItemAdmin; aberto: boolean }>()
defineEmits<{ aprovar: []; reprovar: [] }>()

/** Relatos marcados agora: valem até a lista ser lida de novo. */
const uteis = reactive(new Set<string>())
const { ocupado, erro: erroUtil, agir } = useAcaoAdmin()
const marcarUtil = (relato: string) => agir(async () => {
  await chamarAdmin('admin_relato_util', { teste: props.teste, item: props.item.id, relato })
  uteis.add(relato)
})

const STATUS = {
  em_teste: { rotulo: _t('Em teste'), classe: 'espera' },
  aprovado: { rotulo: _t('Aprovado'), classe: 'bom' },
  reprovado: { rotulo: _t('Reprovado'), classe: 'ruim' },
}
const RELATO = {
  funcionando: { rotulo: _t('Funcionando'), classe: 'bom' },
  com_bug: { rotulo: _t('Com bug'), classe: 'aviso' },
  nao_funciona: { rotulo: _t('Não funciona'), classe: 'ruim' },
}

function sistema(r: RelatoTeste) {
  const s = r.sistema
  if (!s || typeof s === 'string') return s ?? ''
  return [s.so, s.versaoLauncher && `Launcher ${s.versaoLauncher}`, s.versaoMinecraft && `Minecraft ${s.versaoMinecraft}`, s.loader].filter(Boolean).join(' · ')
}

const print = ref<RelatoTeste | null>(null)
/** Prints que não carregaram: sobra o link para o navegador. */
const semMiniatura = reactive(new Set<string>())
const erroLink = ref('')
async function abrirLink(url: string) {
  erroLink.value = ''
  await invoke('conteudo_abrir_link', { url }).catch((e) => (erroLink.value = String(e)))
}
</script>

<template>
  <li class="item">
    <header class="cabeca">
      <div class="nome">
        <h4>{{ item.titulo }}</h4>
        <button v-if="item.pr?.url" type="button" class="link" @click="abrirLink(item.pr.url)">{{ item.pr.numero ? t('PR #{n}', { n: item.pr.numero }) : t('Ver PR') }}<template v-if="item.pr.repo"> · {{ item.pr.repo }}</template></button>
      </div>
      <span class="etiqueta" :class="STATUS[item.status]?.classe">{{ STATUS[item.status] ? t(STATUS[item.status].rotulo) : item.status }}</span>
    </header>
    <p v-if="item.descricao" class="apagado descricao">{{ item.descricao }}</p>

    <dl class="contadores">
      <div :class="{ bom: item.resumo.funcionando }"><dt>{{ t('Funcionando') }}</dt><dd>{{ item.resumo.funcionando }}</dd></div>
      <div :class="{ aviso: item.resumo.comBug }"><dt>{{ t('Com bug') }}</dt><dd>{{ item.resumo.comBug }}</dd></div>
      <div :class="{ ruim: item.resumo.naoFunciona }"><dt>{{ t('Não funciona') }}</dt><dd>{{ item.resumo.naoFunciona }}</dd></div>
    </dl>

    <p v-if="!item.relatos.length" class="apagado">{{ t('Nenhum tester respondeu este item ainda.') }}</p>
    <ul v-else class="relatos">
      <li v-for="(r, i) in item.relatos" :key="`${r.tester}-${i}`">
        <button v-if="r.printUrl && !semMiniatura.has(r.printUrl)" type="button" class="miniatura" :aria-label="t('Ampliar o print de {nome}', { nome: r.tester })" @click="print = r">
          <img :src="r.printUrl" alt="" loading="lazy" referrerpolicy="no-referrer" @error="semMiniatura.add(r.printUrl)">
        </button>
        <div class="corpo">
          <div class="quem">
            <strong>{{ r.tester }}</strong>
            <span class="etiqueta" :class="RELATO[r.status]?.classe">{{ RELATO[r.status] ? t(RELATO[r.status].rotulo) : r.status }}</span>
            <small class="apagado">{{ quandoAdmin(r.em) }}</small>
          </div>
          <p v-if="r.mensagem" class="mensagem">{{ r.mensagem }}</p>
          <small v-if="sistema(r)" class="apagado">{{ sistema(r) }}</small>
          <div v-if="r.logUrl || (r.printUrl && semMiniatura.has(r.printUrl))" class="links">
            <button v-if="r.printUrl && semMiniatura.has(r.printUrl)" type="button" class="link" @click="abrirLink(r.printUrl)">{{ t('Abrir print no navegador') }}</button>
            <button v-if="r.logUrl" type="button" class="link" @click="abrirLink(r.logUrl)">{{ t('Abrir log') }}</button>
          </div>
        </div>
        <span v-if="r.util || (r.id && uteis.has(r.id))" class="etiqueta bom util">{{ t('Útil') }}</span>
        <button v-else-if="r.id" type="button" class="botao-2 util" :disabled="ocupado" :aria-label="t('Marcar como útil o relato de {nome}', { nome: r.tester })" @click="marcarUtil(r.id)">{{ t('Marcar como útil') }}</button>
      </li>
    </ul>
    <p v-if="erroUtil" class="erro" role="alert">{{ erroUtil }}</p>
    <p v-if="erroLink" class="erro" role="alert">{{ erroLink }}</p>

    <footer v-if="aberto && item.status === 'em_teste'" class="decisao">
      <button type="button" class="botao-2 perigo" :aria-label="t('Reprovar item: {titulo}', { titulo: item.titulo })" @click="$emit('reprovar')">{{ t('Reprovar item') }}</button>
      <button type="button" class="botao-2 aprovar" :aria-label="t('Aprovar item: {titulo}', { titulo: item.titulo })" @click="$emit('aprovar')">{{ t('Aprovar item') }}</button>
    </footer>

    <Modal :aberto="!!print" :titulo="t('Print de {nome}', { nome: print?.tester ?? '' })" class="modal-print" largo @fechar="print = null">
      <img v-if="print?.printUrl" class="print" :src="print.printUrl" :alt="t('Print enviado por {nome}', { nome: print.tester })" referrerpolicy="no-referrer">
      <template #botoes>
        <button type="button" class="botao-2" @click="print?.printUrl && abrirLink(print.printUrl)">{{ t('Abrir no navegador') }}</button>
        <button type="button" class="botao" @click="print = null">{{ t('Fechar') }}</button>
      </template>
    </Modal>
  </li>
</template>

<style scoped>
.item { display: flex; flex-direction: column; gap: 14px; padding: 20px; background: var(--fundo); border: 1px solid var(--borda); }
.cabeca { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; }
.nome { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; min-width: 0; overflow-wrap: anywhere; }
h4 { margin: 0; font-size: 16px; font-weight: 700; }
.link { padding: 0; background: none; border: 0; color: var(--lilas-claro); font-size: 13px; text-align: left; text-decoration: underline; text-underline-offset: 3px; overflow-wrap: anywhere; }
.link:hover { color: var(--claro); }
.descricao { white-space: pre-line; overflow-wrap: anywhere; line-height: 1.5; }
.contadores { display: flex; gap: 28px; flex-wrap: wrap; margin: 0; }
.contadores div { display: flex; flex-direction: row-reverse; align-items: baseline; gap: 8px; color: var(--apagado); }
.contadores dt { font-size: 14px; }
.contadores dd { margin: 0; font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 24px; line-height: 1; font-variant-numeric: tabular-nums; }
.contadores .bom { color: #86efac; }
.contadores .aviso { color: #fcd34d; }
.contadores .ruim { color: #fca5a5; }
.etiqueta.aviso { background: rgb(252 211 77 / 0.14); color: #fcd34d; }
.relatos { list-style: none; margin: 0; padding: 0; }
.relatos li { display: flex; gap: 14px; padding: 14px 0; border-top: 1px solid var(--borda); }
.relatos li:last-child { padding-bottom: 0; }
.miniatura { flex: none; width: 128px; height: 72px; padding: 0; background: var(--superficie-2); border: 1px solid var(--borda-forte); overflow: hidden; cursor: zoom-in; }
.miniatura:hover { border-color: var(--lilas); }
.miniatura img { display: block; width: 100%; height: 100%; object-fit: cover; }
.corpo { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px; }
.util { flex: none; align-self: flex-start; }
.quem { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.mensagem { white-space: pre-line; overflow-wrap: anywhere; line-height: 1.5; }
.links { display: flex; gap: 16px; flex-wrap: wrap; }
.decisao { display: flex; justify-content: flex-end; gap: 12px; flex-wrap: wrap; }
.aprovar:hover { border-color: #4ade80; color: #86efac; }
.modal-print.modal-print { width: min(1100px, calc(100vw - 48px)); }
.print { display: block; max-width: 100%; max-height: calc(100vh - 240px); margin: 0 auto; object-fit: contain; }
</style>
