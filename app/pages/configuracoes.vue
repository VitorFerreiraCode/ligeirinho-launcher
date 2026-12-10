<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { infoApp, noTauri, type InfoApp } from '~/composables/useNucleo'
import { textoClient, useClient, verificarClient } from '~/composables/useClient'
import type { Config, ConfigTela } from '~/composables/useConfig'
import type { Idioma } from '~/composables/useIdioma'

const idioma = useIdioma()


const info = ref<InfoApp | null>(null)
const tela = ref<ConfigTela | null>(null)
const cfg = ref<Config | null>(null)
const erro = ref('')
const salvo = ref(false)
const limpando = ref(false)
const limpeza = ref('')
async function limparCache() {
  limpando.value = true
  try {
    const b = await invoke<number>('cache_limpar')
    limpeza.value = b ? t('{mb} MB liberados.', { mb: (b / 1024 / 1024).toFixed(1) }) : t('Nada para limpar: tudo no cache ainda é usado por alguma instância.')
  } catch (e) {
    limpeza.value = String(e)
  } finally {
    limpando.value = false
  }
}
const client = useClient()

/** Estágio pela versão (decisão 0007 do client): 0.0.N pré-alpha, -alpha.N, -beta.N, -rc.N, sem sufixo estável. */
function estagio(v: string): string {
  if (v.startsWith('0.0.')) return t('pré-alpha')
  if (v.includes('-alpha')) return 'alpha'
  if (v.includes('-beta')) return 'beta'
  if (v.includes('-rc')) return 'release candidate'
  return t('estável')
}

const RESOLUCOES: [number, number][] = [[854, 480], [1280, 720], [1600, 900], [1920, 1080], [2560, 1440]]

onMounted(async () => {
  if (!noTauri()) return
  try {
    info.value = await infoApp()
    tela.value = await invoke<ConfigTela>('config_ler')
    cfg.value = { ...tela.value.config }
  } catch (e) {
    erro.value = String(e)
  }
})

const automatica = computed({
  get: () => cfg.value?.memoriaMb == null,
  set: (v: boolean) => {
    if (!cfg.value || !tela.value) return
    cfg.value.memoriaMb = v ? null : tela.value.memoriaAutomaticaMb
  },
})
const tetoMemoria = computed(() => (tela.value ? Math.max(1024, tela.value.memoriaTotalMb - 1024) : 8192))
const resolucao = computed({
  get: () => (cfg.value ? `${cfg.value.largura}x${cfg.value.altura}` : ''),
  set: (v: string) => {
    if (!cfg.value) return
    const [l, a] = v.split('x').map(Number)
    cfg.value.largura = l!
    cfg.value.altura = a!
  },
})

let temporizador: ReturnType<typeof setTimeout> | undefined
watch(
  cfg,
  (c, antes) => {
    if (!c || !antes) return
    clearTimeout(temporizador)
    temporizador = setTimeout(async () => {
      try {
        await invoke('config_gravar', { config: c })
        salvo.value = true
        setTimeout(() => (salvo.value = false), 1500)
      } catch (e) {
        erro.value = String(e)
      }
    }, 400)
  },
  { deep: true },
)
const gb = (mb: number) => `${(mb / 1024).toLocaleString(localidade(), { minimumFractionDigits: 1, maximumFractionDigits: 1 })} GB`
</script>

<template>
  <Cabecalho :titulo="t('Configurações')" :sub="t('Valem para todas as instâncias. Salvas na hora.')" />
  <p v-if="!noTauri()" class="apagado">{{ t('Abra pelo app (pnpm app:dev) para mudar as configurações.') }}</p>
  <p v-if="erro" class="erro" role="alert">{{ erro }}</p>

  <!-- Fora do v-if: dá para trocar o idioma mesmo no navegador, sem o núcleo. -->
  <section class="cartao secao">
    <div class="campo">
      <div class="rotulo-campo">
        <span>Idioma · Language</span>
        <small class="apagado">{{ t('O launcher inteiro muda na hora. O jogo segue o idioma escolhido dentro dele.') }}</small>
      </div>
      <select :value="idioma" aria-label="Idioma · Language" @change="trocarIdioma(($event.target as HTMLSelectElement).value as Idioma)">
        <option value="pt">Português (Brasil)</option>
        <option value="en">English</option>
      </select>
    </div>
  </section>

  <template v-if="cfg && tela">
    <section class="cartao secao">
      <div class="linha-titulo">
        <h2 class="titulo">{{ t('Jogo') }}</h2>
        <span v-if="salvo" class="salvo" aria-live="polite">{{ t('Salvo') }}</span>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Memória do jogo') }}</span>
          <small class="apagado">{{ t('O PC tem {total}. No automático, a memória cresce com o número de mods.', { total: gb(tela.memoriaTotalMb) }) }}</small>
        </div>
        <label class="marcar"><input v-model="automatica" type="checkbox"> {{ t('Automático') }}</label>
      </div>
      <div v-if="!automatica" class="deslizar">
        <input v-model.number="cfg.memoriaMb" type="range" min="1024" :max="tetoMemoria" step="512" :aria-label="t('Memória do jogo')">
        <strong>{{ gb(cfg.memoriaMb ?? 0) }}</strong>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Resolução da janela') }}</span>
          <small class="apagado">{{ t('Tamanho da janela quando o jogo abre.') }}</small>
        </div>
        <select v-model="resolucao" :disabled="cfg.telaCheia">
          <option v-for="[l, a] in RESOLUCOES" :key="`${l}x${a}`" :value="`${l}x${a}`">{{ l }} × {{ a }}</option>
          <option v-if="!RESOLUCOES.some(([l, a]) => l === cfg!.largura && a === cfg!.altura)" :value="resolucao">{{ cfg.largura }} × {{ cfg.altura }}</option>
        </select>
      </div>
      <div class="campo">
        <div class="rotulo-campo"><span>{{ t('Tela cheia') }}</span><small class="apagado">{{ t('Abre o jogo em tela cheia.') }}</small></div>
        <label class="marcar"><input v-model="cfg.telaCheia" type="checkbox"> {{ t('Ligada') }}</label>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Quando o jogo abrir') }}</span>
          <small class="apagado">{{ t('O launcher volta sozinho quando o jogo fechar.') }}</small>
        </div>
        <select v-model="cfg.aoJogar">
          <option value="manter">{{ t('Deixar o launcher aberto') }}</option>
          <option value="minimizar">{{ t('Minimizar o launcher') }}</option>
          <option value="esconder">{{ t('Esconder o launcher') }}</option>
        </select>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Placa de vídeo dedicada') }}</span>
          <small class="apagado">{{ t('Em notebooks com duas placas, abre o jogo na mais forte. Sem efeito com uma placa só.') }}</small>
        </div>
        <label class="marcar"><input v-model="cfg.gpuDedicada" type="checkbox"> {{ t('Ligado') }}</label>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Fechar para a bandeja') }}</span>
          <small class="apagado">{{ t('Fechar a janela deixa o Ligeirinho perto do relógio, com Jogar e Sair no menu. Desligado, fechar a janela fecha o launcher.') }}</small>
        </div>
        <label class="marcar"><input v-model="cfg.bandeja" type="checkbox"> {{ t('Ligado') }}</label>
      </div>

      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Backup automático dos mundos') }}</span>
          <small class="apagado">{{ t('Antes de abrir o jogo, guarda os mundos que mudaram (um por dia, ficam os 10 últimos). Veja em Mundos.') }}</small>
        </div>
        <label class="marcar"><input v-model="cfg.backupAutomatico" type="checkbox"> {{ t('Ligado') }}</label>
      </div>

      <details class="avancado">
        <summary>{{ t('Avançado') }}</summary>
        <label class="rotulo-campo" for="jvm">
          <span>{{ t('Argumentos do Java') }}</span>
          <small class="apagado">{{ t('Separados por espaço, por exemplo') }} <code>-XX:+UseG1GC</code>. {{ t('Memória (-Xmx/-Xms), classpath e agentes são ignorados.') }}</small>
        </label>
        <input id="jvm" v-model="cfg.jvmExtra" type="text" class="texto" spellcheck="false" placeholder="-XX:+UseG1GC">
      </details>
    </section>

    <section class="cartao secao">
      <h2 class="titulo">{{ t('Discord e amigos') }}</h2>
      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Mostrar no Discord') }}</span>
          <small class="apagado">{{ t('O seu perfil no Discord mostra que você está no Ligeirinho, a instância e há quanto tempo. Só funciona com o Discord aberto.') }}</small>
        </div>
        <label class="marcar"><input v-model="cfg.discord" type="checkbox"> {{ t('Ligado') }}</label>
      </div>
      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Mostrar o servidor') }}</span>
          <small class="apagado">{{ t('Mostra o endereço do servidor em que você está no Discord e para os seus amigos. Desligado, aparece só "Jogando".') }}</small>
        </div>
        <label class="marcar"><input v-model="cfg.mostrarServidor" type="checkbox"> {{ t('Ligado') }}</label>
      </div>
    </section>

    <section class="cartao secao">
      <h2 class="titulo">{{ t('Privacidade') }}</h2>
      <p class="apagado">{{ t('O que sai do seu PC, relatórios de crash, amigos online e os seus dados na nuvem (LGPD).') }}</p>
      <NuxtLink to="/privacidade">{{ t('Abrir Privacidade') }}</NuxtLink>
    </section>

    <section class="cartao secao">
      <h2 class="titulo">Downloads</h2>
      <div class="campo">
        <div class="rotulo-campo">
          <span>{{ t('Cache compartilhado') }}</span>
          <small class="apagado">{{ t('Um mod baixado para uma instância é reaproveitado pelas outras, sem baixar de novo nem ocupar espaço. Downloads que caem continuam de onde pararam.') }}</small>
        </div>
        <button type="button" class="botao-2" :disabled="limpando" @click="limparCache">{{ limpando ? t('Limpando…') : t('Limpar o que não é usado') }}</button>
      </div>
      <p v-if="limpeza" class="apagado" role="status">{{ limpeza }}</p>
    </section>

    <section class="cartao secao">
      <h2 class="titulo">Ligeirinho Client</h2>
      <p class="apagado">{{ t('O client da instância PvP clássico é baixado e atualizado sozinho, e é obrigatório nela. Os arquivos são conferidos antes de entrar.') }}</p>
      <div class="campo">
        <span>{{ textoClient(client) }}</span>
        <button type="button" class="botao-2" :disabled="client?.fase === 'baixando' || client?.fase === 'verificando'" @click="verificarClient()">{{ t('Procurar atualização') }}</button>
      </div>
    </section>
  </template>

  <section class="cartao secao">
    <h2 class="titulo">{{ t('Sobre') }}</h2>
    <dl v-if="info">
      <dt>{{ t('Versão') }}</dt><dd>{{ info.versao }} ({{ estagio(info.versao) }})</dd>
      <dt>{{ t('Sistema') }}</dt><dd>{{ info.sistema }}</dd>
      <dt>{{ t('Memória do PC') }}</dt><dd>{{ (info.memoriaTotalMb / 1024).toFixed(1) }} GB</dd>
      <dt>{{ t('Pasta de dados') }}</dt><dd><code>{{ info.pastaDados }}</code></dd>
    </dl>
    <p>{{ t('Software livre sob a licença GPL-3.0') }} · <a href="https://github.com/VitorFerreiraCode/ligeirinho-launcher" target="_blank" rel="noopener">{{ t('código-fonte no GitHub') }}</a></p>
    <p class="apagado aviso">{{ t('NÃO É UM PRODUTO OFICIAL DO MINECRAFT. NÃO É APROVADO PELA MOJANG OU PELA MICROSOFT NEM ASSOCIADO A ELAS.') }}</p>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 18px; max-width: 760px; }
h2 { margin: 0; font-size: 20px; font-weight: 800; }
.linha-titulo { display: flex; align-items: center; justify-content: space-between; }
.salvo { font-size: 13px; color: #4ade80; }
.campo { display: flex; align-items: center; justify-content: space-between; gap: 24px; }
.rotulo-campo { display: flex; flex-direction: column; gap: 2px; }
.rotulo-campo small { font-size: 13px; }
.marcar { display: flex; align-items: center; gap: 8px; white-space: nowrap; cursor: pointer; }
.marcar input { accent-color: var(--roxo); width: 16px; height: 16px; }
.deslizar { display: flex; align-items: center; gap: 16px; margin-top: -8px; }
.deslizar input { flex: 1; accent-color: var(--roxo); }
select, .texto {
  background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 9px 12px; font: inherit; font-size: 14px; min-width: 220px;
}
select:disabled { opacity: 0.5; }
.texto { width: 100%; font-family: ui-monospace, monospace; margin-top: 8px; }
.avancado summary { cursor: pointer; color: var(--lilas-claro); font-weight: 600; margin-bottom: 12px; }
.erro { color: #fca5a5; margin: 0; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 8px 24px; margin: 0; }
dt { color: var(--apagado); }
dd { margin: 0; }
code { font-size: 13px; color: var(--lilas-claro); }
p { margin: 0; }
.aviso { font-size: 12px; letter-spacing: 0.5px; }
</style>
