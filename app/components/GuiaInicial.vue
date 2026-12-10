<script setup lang="ts">
// Primeira execução guiada: boas-vindas → conta → comunidade → do seu jeito → onde jogar.
// Aparece uma vez (config.guiaConcluido); "Pular" também conta como visto.
import { contaAtiva, entrar, useContas } from '~/composables/useContas'
import { gravarConfig, lerConfig, type Config } from '~/composables/useConfig'
import { abrirDiscord } from '~/composables/useDiscord'
import { useJogo } from '~/composables/useJogo'
import { noTauri } from '~/composables/useNucleo'

const cfg = ref<Config | null>(null)
const aberto = ref(false)
const passo = ref(0)
const contas = useContas()
const ativa = computed(() => contaAtiva(contas.value))
const jogo = useJogo()
const onde = ref<'pvp-classico' | 'mais-recente' | 'montar'>('pvp-classico')

const PASSOS = [_t('Boas-vindas'), _t('Conta'), _t('Comunidade'), _t('Do seu jeito'), _t('Onde jogar')] as const
// O passo da comunidade só libera o "Próximo" depois de abrir o convite do Discord.
const entrouNoDiscord = ref(false)

async function entrarNoDiscord() {
  entrouNoDiscord.value = true
  try {
    await abrirDiscord()
  } catch {
    // Não abriu o navegador: o link fica escrito na tela para copiar.
  }
}

// Frases com um pedaço em destaque no meio: o texto traduzido é cortado no marcador.
const textoConta = computed(() => t('Entre com a conta Microsoft que tem o {jogo}. A senha é digitada só no site da Microsoft.').split('{jogo}'))
const textoDica = computed(() => t('Dica: {atalho} leva a qualquer tela ou joga qualquer instância.').split('{atalho}'))

onMounted(async () => {
  if (!noTauri()) return
  try {
    const t = await lerConfig()
    cfg.value = t.config
    aberto.value = !t.config.guiaConcluido
  } catch {
    // Sem config: não insiste com o guia.
  }
})

async function concluir() {
  aberto.value = false
  if (!cfg.value) return
  try {
    cfg.value = await gravarConfig({ ...cfg.value, guiaConcluido: true })
  } catch {
    // Não gravou: o guia volta na próxima abertura, sem travar nada agora.
  }
}

async function terminar() {
  await concluir()
  // Montar: cria uma instância nova e vai direto escolher os mods.
  if (onde.value === 'montar') return navigateTo({ path: '/instancias', query: { criar: '1' } })
  // As prontas viram a instância marcada no Início.
  if (!jogo.value.instancia) jogo.value.instancia = onde.value
  await navigateTo('/')
}

async function modpackPronto() {
  await concluir()
  await navigateTo({ path: '/conteudo', query: { aba: 'modpack' } })
}
</script>

<template>
  <Modal :aberto="aberto" :titulo="t('Primeiros passos')" largo @fechar="concluir">
    <ol class="trilha" :aria-label="t('Passos')">
      <li v-for="(p, n) in PASSOS" :key="p" :class="{ feito: n < passo, atual: n === passo }" :aria-current="n === passo ? 'step' : undefined">{{ t(p) }}</li>
    </ol>

    <div v-if="passo === 0" class="passo">
      <img src="/mascote.svg" alt="" width="120" height="129" class="gato">
      <p><strong>{{ t('Bem-vindo ao Ligeirinho!') }}</strong> {{ t('Ele instala o jogo, o loader e o Java sozinho, e traz o Ligeirinho Client no PvP clássico.') }}</p>
      <p class="apagado">{{ t('Em cinco passos rápidos você deixa tudo pronto. Dá para mudar qualquer coisa depois em Configurações.') }}</p>
      <p class="aviso apagado">NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</p>
    </div>

    <div v-else-if="passo === 1" class="passo">
      <p>{{ textoConta[0] }}<strong>Minecraft: Java Edition</strong>{{ textoConta[1] }}</p>
      <p v-if="ativa" class="ok">{{ t('Conta pronta:') }} <strong>{{ ativa.nome }}</strong>.</p>
      <template v-else>
        <div class="linha">
          <button type="button" class="botao" :disabled="contas.login !== 'parado'" @click="entrar('navegador')">
            {{ contas.login === 'navegador' ? t('Esperando o navegador…') : t('Entrar com a Microsoft') }}
          </button>
        </div>
        <p v-if="contas.erro" class="erro" role="alert">{{ contas.erro }}</p>
      </template>
      <p class="apagado">{{ t('Depois de entrar uma vez, dá para jogar sem internet nos mundos locais.') }}</p>
    </div>

    <div v-else-if="passo === 2" class="passo">
      <p><strong>{{ t('Entre no servidor do Ligeirinho no Discord.') }}</strong> {{ t('É lá que saem as novidades e as atualizações, e onde você tira dúvidas, reporta bugs e acha gente para jogar.') }}</p>
      <div class="linha">
        <button type="button" class="botao" @click="entrarNoDiscord">
          <Icone nome="comunidade" />{{ entrouNoDiscord ? t('Abrir o convite de novo') : t('Entrar no servidor do Discord') }}
        </button>
      </div>
      <p v-if="entrouNoDiscord" class="ok">{{ t('Convite aberto. Aceite no Discord e volte aqui para continuar.') }}</p>
      <p class="apagado">{{ t('Se o convite não abrir, entre por') }} <code>discord.gg/S6rpXw4njK</code></p>
    </div>

    <div v-else-if="passo === 3 && cfg" class="passo">
      <label class="marcar"><input v-model="cfg.bandeja" type="checkbox"> {{ t('Fechar a janela deixa o Ligeirinho na bandeja') }}</label>
      <label class="marcar"><input v-model="cfg.backupAutomatico" type="checkbox"> {{ t('Backup automático dos mundos antes de jogar') }}</label>
      <label class="marcar"><input v-model="cfg.discord" type="checkbox"> {{ t('Mostrar no Discord que estou jogando') }}</label>
      <label class="campo-linha">
        {{ t('Quando o jogo abrir') }}
        <Seletor v-model="cfg.aoJogar" :opcoes="[{ valor: 'manter', rotulo: t('Deixar o launcher aberto') }, { valor: 'minimizar', rotulo: t('Minimizar o launcher') }, { valor: 'esconder', rotulo: t('Esconder o launcher'), detalhe: t('mais leve: libera memória para o jogo') }]" />
      </label>
    </div>

    <div v-else-if="passo === 4" class="passo">
      <p>{{ t('Onde você quer começar?') }}</p>
      <div class="opcoes" role="radiogroup" :aria-label="t('Instância')">
        <button type="button" role="radio" :aria-checked="onde === 'pvp-classico'" class="opcao" :class="{ ativa: onde === 'pvp-classico' }" @click="onde = 'pvp-classico'">
          <IconeInstancia icone="bloco:obsidiana" :tamanho="40" />
          <span><strong>{{ t('PvP clássico') }}</strong><small class="apagado">{{ t('1.8.9 com o Ligeirinho Client: HUD, módulos e cosméticos.') }}</small></span>
        </button>
        <button type="button" role="radio" :aria-checked="onde === 'mais-recente'" class="opcao" :class="{ ativa: onde === 'mais-recente' }" @click="onde = 'mais-recente'">
          <IconeInstancia icone="bloco:ametista" :tamanho="40" />
          <span><strong>{{ t('Mais recente') }}</strong><small class="apagado">{{ t('A versão nova do jogo, com o Boost de desempenho.') }}</small></span>
        </button>
        <button type="button" role="radio" :aria-checked="onde === 'montar'" class="opcao" :class="{ ativa: onde === 'montar' }" @click="onde = 'montar'">
          <IconeInstancia icone="bloco:tabuas" :tamanho="40" />
          <span><strong>{{ t('Montar o meu modpack') }}</strong><small class="apagado">{{ t('Escolha a versão e o loader e adicione os mods que quiser do Modrinth.') }}</small></span>
        </button>
      </div>
      <p class="apagado">{{ t('Prefere um pronto?') }} <button type="button" class="link" @click="modpackPronto">{{ t('Instalar um modpack do Modrinth') }}</button></p>
      <p class="apagado">{{ textoDica[0] }}<kbd>Ctrl</kbd> <kbd>K</kbd>{{ textoDica[1] }}</p>
    </div>

    <template #botoes>
      <button type="button" class="botao-2 pular" @click="concluir">{{ t('Pular') }}</button>
      <button v-if="passo > 0" type="button" class="botao-2" @click="passo--">{{ t('Voltar') }}</button>
      <button v-if="passo < PASSOS.length - 1" type="button" class="botao" :disabled="passo === 2 && !entrouNoDiscord" @click="passo++">{{ passo === 1 && !ativa ? t('Depois') : t('Próximo') }}</button>
      <button v-else type="button" class="botao" @click="terminar">{{ t('Começar') }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.trilha { display: flex; gap: 8px; list-style: none; margin: 0 0 20px; padding: 0; counter-reset: p; }
.trilha li { flex: 1; font-size: 12px; color: var(--apagado); border-top: 3px solid var(--borda); padding-top: 6px; }
.trilha li.feito { border-color: var(--lilas); }
.trilha li.atual { border-color: var(--roxo); color: var(--texto); font-weight: 600; }
.passo { display: flex; flex-direction: column; gap: 12px; min-height: 180px; }
.gato { align-self: center; }
.aviso { font-size: 11px; letter-spacing: 0.3px; }
.linha { display: flex; gap: 12px; }
.linha .botao { display: inline-flex; align-items: center; gap: 8px; }
.ok { color: #86efac; }
.erro { color: #fca5a5; }
.marcar { display: flex; gap: 10px; align-items: center; }
.campo-linha { display: flex; flex-direction: column; gap: 6px; }
.marcar input { accent-color: var(--roxo); }
.opcoes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.opcao { flex-direction: column; align-items: flex-start; }
.link { background: none; border: 0; padding: 0; color: var(--lilas-claro); text-decoration: underline; font-size: inherit; }
.opcao { display: flex; gap: 12px; align-items: center; text-align: left; padding: 14px; background: var(--menu); border: 2px solid var(--borda); color: var(--texto); font: inherit; cursor: pointer; }
.opcao.ativa { border-color: var(--roxo); background: var(--superficie-2); }
.opcao span { display: flex; flex-direction: column; gap: 4px; }
.opcao small { font-size: 12px; line-height: 1.4; }
.pular { margin-right: auto; }
kbd { font: inherit; font-size: 11px; padding: 1px 5px; border: 1px solid var(--borda-forte); }
</style>
