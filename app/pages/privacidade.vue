<script setup lang="ts">
// Privacidade (LGPD): o que sai do PC, para onde, e como ver ou apagar os dados da nuvem.
import { invoke } from '@tauri-apps/api/core'
import { gravarConfig, lerConfig, type Config } from '~/composables/useConfig'
import { noTauri } from '~/composables/useNucleo'

const cfg = ref<Config | null>(null)
const noApp = ref(false)
const erro = ref('')
const dados = ref('')
const vendoDados = ref(false)
const apagando = ref(false)
const confirmarApagar = ref(false)
const aviso = ref('')

onMounted(async () => {
  noApp.value = noTauri()
  if (!noApp.value) return
  try {
    cfg.value = (await lerConfig()).config
  } catch (e) {
    erro.value = String(e)
  }
})

async function salvar() {
  if (!cfg.value) return
  try {
    cfg.value = await gravarConfig(cfg.value)
  } catch (e) {
    erro.value = String(e)
  }
}

async function verDados() {
  erro.value = ''
  try {
    dados.value = await invoke<string>('privacidade_meus_dados')
    vendoDados.value = true
  } catch (e) {
    erro.value = String(e)
  }
}

function baixarDados() {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(new Blob([dados.value], { type: 'application/json' }))
  a.download = 'meus-dados-ligeirinho.json'
  a.click()
  URL.revokeObjectURL(a.href)
}

async function apagar() {
  confirmarApagar.value = false
  apagando.value = true
  erro.value = ''
  try {
    await invoke('privacidade_apagar')
    if (cfg.value) cfg.value.online = false
    aviso.value = t('Seus dados da nuvem foram apagados. Amigos e presença ficaram desligados; ligue de novo quando quiser (isso cria a conta na nuvem outra vez).')
  } catch (e) {
    erro.value = String(e)
  } finally {
    apagando.value = false
  }
}

const SERVICOS = [
  [_t('Microsoft, Xbox e Mojang'), _t('Login da sua conta e conferência de que ela tem o Minecraft. A senha é digitada só no site da Microsoft; os tokens ficam cifrados no seu PC.')],
  [_t('Mojang (arquivos do jogo)'), _t('Download do jogo, das bibliotecas, dos sons e do Java.')],
  [_t('Nuvem do Ligeirinho'), _t('Seu nick e UUID do Minecraft, a lista de amigos e o que você está jogando (instância e, se deixar, o servidor), para os amigos verem. A presença some 90 segundos depois de você sair.')],
  ['Modrinth', _t('Busca e download de mods, shaders e modpacks. Só o que você pesquisa.')],
  [_t('Fabric e Forge'), _t('Download do loader de cada versão.')],
  ['GitHub', _t('Conferir e baixar atualizações do launcher.')],
  [_t('Discord (no seu PC)'), _t('Se ligado, o Discord aberto no seu computador mostra o que você joga. Nada passa por servidores nossos.')],
  ['mclo.gs', _t('Só quando você clica em "Gerar link" num log, depois de confirmar. Token, pasta pessoal e IPs saem antes.')],
  [_t('Relatórios de crash'), _t('Só se você ligar abaixo, ou clicar em "Enviar relatório". Vai sem nick e sem UUID: versões, sistema, a causa e o fim do log (já limpo). Ficam 90 dias.')],
] as const
</script>

<template>
  <Cabecalho :titulo="t('Privacidade')" :sub="t('O que sai do seu PC, para onde, e como apagar.')" />

  <p v-if="erro" class="cartao nota erro" role="alert">{{ erro }}</p>
  <p v-if="aviso" class="cartao nota ok" role="status">{{ aviso }}</p>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('O que o Ligeirinho manda e para quem') }}</h2>
    <dl class="servicos">
      <template v-for="[quem, oque] in SERVICOS" :key="quem">
        <dt>{{ t(quem) }}</dt>
        <dd class="apagado">{{ t(oque) }}</dd>
      </template>
    </dl>
    <p class="apagado">{{ t('Alguns serviços podem processar dados fora do Brasil: Render e Neon, Microsoft/Mojang, GitHub, Modrinth e mclo.gs. Ao usar esses recursos, seus dados podem passar por transferência internacional.') }}</p>
    <p class="apagado">{{ t('Nada é vendido nem usado para anúncio. Mundos, prints, configurações e mods ficam só no seu PC.') }}</p>
  </section>

  <section v-if="cfg" class="cartao secao">
    <h2 class="titulo">{{ t('Escolhas') }}</h2>
    <label class="marcar"><input v-model="cfg.online" type="checkbox" @change="salvar"> {{ t('Amigos e presença online') }}</label>
    <p class="apagado dica">{{ t('Desligado, o launcher para de mandar a presença e de carregar os amigos. O download do Ligeirinho Client continua (ele só baixa arquivos, sem dados seus).') }}</p>
    <label class="marcar"><input v-model="cfg.mostrarServidor" type="checkbox" @change="salvar"> {{ t('Mostrar o servidor atual aos amigos e no Discord') }}</label>
    <p class="apagado dica">{{ t('Desligado por padrão. Quando ligado, o nome do servidor pode aparecer na sua presença.') }}</p>
    <label class="marcar"><input v-model="cfg.relatorioCrash" type="checkbox" @change="salvar"> {{ t('Enviar relatório anônimo quando o jogo fechar com erro') }}</label>
    <p class="apagado dica">{{ t('Ajuda a achar e corrigir os erros mais comuns. Desligado por padrão.') }}</p>
    <p v-if="cfg.escolhaPrivacidade" class="apagado dica">{{ t('Última escolha registrada em {data}; política {versao}.', { data: cfg.escolhaPrivacidade.data, versao: cfg.escolhaPrivacidade.versaoPolitica }) }}</p>
  </section>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('Seus direitos (LGPD)') }}</h2>
    <p class="apagado">{{ t('Você pode ver e apagar tudo o que a nuvem do Ligeirinho guarda sobre a sua conta. Precisa estar com a conta Microsoft ativa.') }}</p>
    <div class="acoes">
      <button type="button" class="botao-2" :disabled="!noApp" @click="verDados">{{ t('Ver meus dados') }}</button>
      <button type="button" class="botao-2 perigo" :disabled="!noApp || apagando" @click="confirmarApagar = true">{{ apagando ? t('Apagando…') : t('Apagar meus dados da nuvem') }}</button>
    </div>
  </section>

  <Modal :aberto="vendoDados" :titulo="t('Seus dados na nuvem')" largo @fechar="vendoDados = false">
    <pre class="json">{{ dados }}</pre>
    <template #botoes>
      <button type="button" class="botao-2" @click="baixarDados">{{ t('Baixar (.json)') }}</button>
      <button type="button" class="botao" @click="vendoDados = false">{{ t('Fechar') }}</button>
    </template>
  </Modal>

  <Modal :aberto="confirmarApagar" :titulo="t('Apagar seus dados da nuvem?')" @fechar="confirmarApagar = false">
    <p>{{ t('A conta na nuvem do Ligeirinho some, com a lista de amigos, os pedidos e a presença. Não dá para desfazer.') }}</p>
    <p class="apagado">{{ t('O que está no seu PC (instâncias, mundos, cosméticos equipados) continua.') }}</p>
    <template #botoes>
      <button type="button" class="botao-2" @click="confirmarApagar = false">{{ t('Cancelar') }}</button>
      <button type="button" class="botao perigo" @click="apagar">{{ t('Apagar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.secao { padding: 24px; display: flex; flex-direction: column; gap: 12px; }
.secao h2 { margin: 0 0 4px; font-size: 22px; }
.secao p { margin: 0; line-height: 1.5; }
.servicos { display: grid; grid-template-columns: 220px 1fr; gap: 10px 20px; margin: 0; }
.servicos dt { font-weight: 600; }
.servicos dd { margin: 0; line-height: 1.5; font-size: 14px; }
.marcar { display: flex; gap: 10px; align-items: center; font-weight: 600; }
.marcar input { accent-color: var(--roxo); }
.dica { font-size: 14px; margin: -6px 0 6px 28px !important; }
.acoes { display: flex; gap: 12px; flex-wrap: wrap; }
.perigo { border-color: #7f1d1d; color: #fca5a5; }
.nota { padding: 14px 20px; margin: 0; }
.nota.erro { color: #fca5a5; }
.nota.ok { color: #86efac; }
.json { max-height: 50vh; overflow: auto; background: var(--fundo); padding: 12px; font-size: 12px; margin: 0; }
</style>
