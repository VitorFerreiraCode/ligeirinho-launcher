<script setup lang="ts">
// O jogo fechou com erro: o Crash Doctor aponta o culpado (qual mod, o que falta) e o que fazer,
// com atalhos para desativar o mod, abrir a página dele e procurar o que falta. O relatório só vai
// com o clique.
import { abrirLink, alternar } from '~/composables/useConteudo'
import { abrirPastaInstancia, useInstancias } from '~/composables/useInstancias'
import { enviarCrash, fecharCrash, paginaDoMod, useJogo } from '~/composables/useJogo'
import { type ModCulpado, desativavel, requisitosSaoMods, sugestao, titulo } from '~/lib/crashDoctor'

const jogo = useJogo()
const instancias = useInstancias()
const aviso = computed(() => jogo.value.crash)
const diag = computed(() => aviso.value?.crash.diagnostico ?? null)
const versaoJogo = computed(() => instancias.value.find((i) => i.id === aviso.value?.instancia)?.versao ?? '')
const envio = ref<'' | 'enviando' | 'enviado'>('')
const erro = ref('')
/** Arquivos que o jogador desativou por aqui. */
const desativados = ref(new Set<string>())
const ocupado = ref('')
watch(aviso, () => {
  envio.value = ''
  erro.value = ''
  desativados.value = new Set()
})

async function enviar() {
  if (!aviso.value) return
  envio.value = 'enviando'
  erro.value = ''
  try {
    await enviarCrash(aviso.value.instancia, aviso.value.crash)
    envio.value = 'enviado'
  } catch (e) {
    envio.value = ''
    erro.value = String(e)
  }
}
const abrirPasta = () => aviso.value && abrirPastaInstancia(aviso.value.instancia).catch((e) => (erro.value = String(e)))
function verLog() {
  if (!aviso.value) return
  const { instancia, crash } = aviso.value
  fecharCrash()
  void navigateTo({ path: '/logs', query: { instancia, arquivo: crash.arquivo } })
}

async function desativar(c: ModCulpado) {
  if (!aviso.value || !c.arquivo) return
  ocupado.value = c.arquivo
  erro.value = ''
  try {
    await alternar(aviso.value.instancia, 'mod', c.arquivo, false)
    desativados.value = new Set([...desativados.value, c.arquivo])
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = ''
  }
}

async function abrirPagina(c: ModCulpado) {
  if (!aviso.value) return
  erro.value = ''
  try {
    const url = c.arquivo ? await paginaDoMod(aviso.value.instancia, c.arquivo) : `https://modrinth.com/mods?q=${encodeURIComponent(c.id ?? c.nome)}`
    await abrirLink(url)
  } catch (e) {
    erro.value = String(e)
  }
}

/** Procura o mod que falta na tela de conteúdo, já na instância certa. */
function procurar(nome: string) {
  if (!aviso.value) return
  const instancia = aviso.value.instancia
  fecharCrash()
  void navigateTo({ path: '/conteudo', query: { instancia, aba: 'mod', busca: nome } })
}
</script>

<template>
  <Modal :aberto="!!aviso" :titulo="t('O jogo fechou com erro')" largo @fechar="fecharCrash()">
    <section v-if="diag" class="doutor" :class="diag.confianca">
      <p class="selo">{{ diag.confianca === 'alta' ? t('Causa encontrada') : t('Causa provável') }}</p>
      <p class="problema">{{ titulo(diag.problema, t) }}</p>
      <p>{{ sugestao(diag, versaoJogo, t) }}</p>
      <ul v-if="diag.culpados.length" class="culpados">
        <li v-for="c in diag.culpados" :key="c.arquivo ?? c.id ?? c.nome">
          <div class="mod">
            <strong>{{ c.nome }}</strong>
            <span v-if="c.versao" class="apagado"> {{ c.versao }}</span>
            <span v-if="c.arquivo" class="arquivo apagado">{{ c.arquivo }}</span>
            <span v-else-if="c.id" class="arquivo apagado">{{ t('id {id} · não está na pasta de mods', { id: c.id }) }}</span>
          </div>
          <div class="acoes">
            <span v-if="c.arquivo && desativados.has(c.arquivo)" class="ok">{{ t('Desativado') }}</span>
            <button v-else-if="desativavel(c)" type="button" class="botao-2 pequeno" :disabled="ocupado === c.arquivo" @click="desativar(c)">{{ t('Desativar este mod') }}</button>
            <button type="button" class="botao-2 pequeno" @click="abrirPagina(c)">{{ t('Página do mod') }}</button>
          </div>
        </li>
      </ul>
      <p v-if="desativados.size" class="ok pequeno" role="status">{{ t('Pronto. Jogue de novo para ver se resolveu.') }}</p>
      <div v-if="requisitosSaoMods(diag) && diag.requisitos.length" class="faltando">
        <button v-for="r in diag.requisitos" :key="r" type="button" class="botao pequeno" @click="procurar(r)">{{ t('Procurar {mod}', { mod: r }) }}</button>
      </div>
      <details v-if="diag.evidencias.length" class="provas">
        <summary>{{ t('Por que achamos isso') }}</summary>
        <code v-for="(l, i) in diag.evidencias" :key="i">{{ l }}</code>
      </details>
    </section>
    <template v-else>
      <p v-if="aviso?.crash.resumo" class="causa"><code>{{ aviso.crash.resumo }}</code></p>
      <p>{{ t('Mods incompatíveis e pouca memória são as causas mais comuns.') }}</p>
    </template>
    <p><button type="button" class="link" @click="verLog">{{ t('Ver o que aconteceu') }}</button></p>
    <p class="apagado pequeno">{{ t('Ao enviar, vão o log do jogo, o relatório do crash, o seu sistema e as versões. Tokens, UUIDs, IPs e a sua pasta de usuário saem antes; o chat que estiver no log vai junto. Nada é enviado sem o seu clique.') }}</p>
    <p v-if="envio === 'enviado'" class="ok" role="status">{{ t('Enviado. Obrigado por ajudar a corrigir!') }}</p>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="fecharCrash()">{{ t('Fechar') }}</button>
      <button type="button" class="botao-2" @click="abrirPasta">{{ t('Abrir pasta') }}</button>
      <button v-if="envio !== 'enviado'" type="button" class="botao" :disabled="envio === 'enviando'" @click="enviar">{{ envio === 'enviando' ? t('Enviando…') : t('Enviar ao suporte') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
p + p, .doutor + p { margin-top: 12px !important; }
.causa { max-height: 120px; overflow: auto; padding: 10px 12px; background: var(--fundo); border-left: 3px solid #f87171; }
.causa code { font-size: 13px; color: #fecaca; overflow-wrap: anywhere; }
.doutor { display: grid; gap: 8px; padding: 12px 14px; background: var(--fundo); border-left: 3px solid #f87171; }
.doutor.media { border-left-color: #fbbf24; }
.doutor > p { margin: 0 !important; }
.selo { font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; color: #fca5a5; }
.media .selo { color: #fcd34d; }
.problema { font-size: 17px; font-weight: 600; }
.culpados { list-style: none; margin: 4px 0 0; padding: 0; display: grid; gap: 6px; }
.culpados li { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; padding: 8px 10px; background: var(--superficie); }
.mod { min-width: 0; }
.arquivo { display: block; font-size: 12px; overflow-wrap: anywhere; }
.acoes, .faltando { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
.botao.pequeno, .botao-2.pequeno { padding: 6px 10px; font-size: 13px; }
.provas summary { cursor: pointer; font-size: 13px; color: var(--lilas-claro); }
.provas code { display: block; margin-top: 6px; font-size: 12px; color: #fecaca; overflow-wrap: anywhere; white-space: pre-wrap; }
.pequeno { font-size: 13px; }
.ok { color: #86efac; }
.erro { color: #fca5a5; }
.link { padding: 0; background: none; border: 0; color: var(--lilas-claro); text-decoration: underline; }
</style>
