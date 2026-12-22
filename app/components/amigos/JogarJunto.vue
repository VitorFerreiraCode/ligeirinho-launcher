<script setup lang="ts">
// Jogar junto: salas LAN P2P. O anfitrião abre a sala e passa o código; o convidado entra pelo código
// e joga no mundo LAN do anfitrião pela internet (direto ou pelo servidor, sempre criptografado).
import { invoke } from '@tauri-apps/api/core'
import { noTauri } from '~/composables/useNucleo'
import { skinDe, useAmigos } from '~/composables/useAmigos'
import { carregarInstancias, rotuloInstancia, rotuloLoader, useInstancias } from '~/composables/useInstancias'
import {
  abrirSala, atualizarSala, codigoValido, convidarParaSala, entrarNaSala, expulsarDaSala, jogarNaSala, normalizarCodigo, olharSala, portaDaSala, sairDaSala, useSala,
  type InfoConvidado, type OlharSala,
} from '~/composables/useSalas'

const sala = useSala()
const instancias = useInstancias()
const amigos = useAmigos()
const rota = useRoute()

const erro = ref('')
const aviso = ref('')
const ocupado = ref(false)
const escolhida = ref<string | undefined>()
const portaTexto = ref('')
const codigo = ref('')
const olhando = ref<OlharSala | null>(null)
/** Instância do convidado para o "Abrir o jogo". */
const doConvidado = ref<string | undefined>()
const copiado = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

const opcoesInstancia = computed(() => instancias.value.map((i) => ({ valor: i.id, rotulo: rotuloInstancia(i) })))
const opcoesCompativeis = computed(() => (olhando.value?.instancias ?? []).map((i) => ({ valor: i.id, rotulo: `${i.nome} · ${i.versao} ${rotuloLoader(i.loader)}`, detalhe: i.mesmaVersao ? t('mesma versão') : undefined })))
const codigoNormal = computed(() => normalizarCodigo(codigo.value))
const portaManual = computed(() => {
  const n = Number(portaTexto.value)
  return Number.isInteger(n) && n > 0 && n < 65536 ? n : null
})
/** Amigos online que ainda não estão na sala. */
const paraConvidar = computed(() => (amigos.value?.amigos ?? []).filter((a) => a.online && !sala.value?.convidados.some((c) => c.uuid === a.uuid)))
const convidados = computed(() => sala.value?.convidados.filter((c) => sala.value?.anfitriao || c.slot !== 0) ?? [])

function descricaoInstancia(i: { nome: string; minecraft: string; loader: string | null; modpack: { nome: string } | null } | null | undefined) {
  if (!i) return ''
  const base = `Minecraft ${i.minecraft} · ${rotuloLoader(i.loader ?? 'vanilla')}`
  return i.modpack ? `${i.modpack.nome} · ${base}` : base
}

const textoVia = (c: { via: string | null; pingMs: number | null }) =>
  !c.via ? t('Conectando…') : `${c.via === 'direto' ? t('Direto') : t('Pelo servidor')}${c.pingMs !== null ? ` · ${c.pingMs} ms` : ''}`

async function tentar(f: () => Promise<unknown>) {
  erro.value = ''
  aviso.value = ''
  ocupado.value = true
  try {
    await f()
  } catch (e) {
    erro.value = String(e)
  } finally {
    ocupado.value = false
  }
}

const abrir = () => tentar(async () => {
  if (!escolhida.value) throw new Error(t('Escolha a instância do mundo.'))
  await abrirSala(escolhida.value, portaManual.value)
})

const olhar = () => tentar(async () => {
  if (!codigoValido(codigoNormal.value)) throw new Error(t('O código da sala tem 6 letras e números.'))
  olhando.value = await olharSala(codigoNormal.value)
  doConvidado.value = olhando.value.instancias[0]?.id
})

const entrar = () => tentar(async () => {
  await entrarNaSala(codigoNormal.value)
  olhando.value = null
})

const instalar = () => tentar(async () => {
  const projeto = olhando.value?.instalar
  if (!projeto) return
  await invoke('modpack_instalar', { projeto })
  olhando.value = await olharSala(codigoNormal.value)
  doConvidado.value = olhando.value.instancias[0]?.id
})

const jogar = () => tentar(async () => {
  if (!doConvidado.value) throw new Error(t('Escolha a instância para abrir.'))
  await jogarNaSala(doConvidado.value)
})

const sair = () => tentar(sairDaSala)
const aplicarPorta = () => tentar(() => portaDaSala(portaManual.value))
const expulsar = (c: InfoConvidado) => tentar(() => expulsarDaSala(c.slot))
const convidar = (uuid: string, nome: string) => tentar(async () => {
  await convidarParaSala(uuid)
  aviso.value = t('Convite enviado para {nome}.', { nome })
})

async function copiar(texto: string) {
  try {
    await navigator.clipboard.writeText(texto)
    copiado.value = true
    setTimeout(() => (copiado.value = false), 1500)
  } catch {
    erro.value = t('Não deu para copiar. Selecione e copie à mão.')
  }
}

// Instâncias compatíveis para quem já está na sala (veio de um convite ou reabriu a tela).
watch(() => sala.value && !sala.value.anfitriao ? sala.value.codigo : null, async (c) => {
  if (!c || olhando.value?.sala.codigo === c) return
  try {
    olhando.value = await olharSala(c)
    doConvidado.value ??= olhando.value.instancias[0]?.id
  } catch {
    // a lista de instâncias é só ajuda; o estado da sala já aparece
  }
})

onMounted(async () => {
  if (!noTauri()) return
  await carregarInstancias().catch(() => {})
  escolhida.value ??= instancias.value[0]?.id
  await atualizarSala().catch(() => {})
  // Veio de um convite aceito: /amigos?sala=CODIGO
  const doConvite = typeof rota.query.sala === 'string' ? normalizarCodigo(rota.query.sala) : ''
  if (doConvite && !sala.value) {
    codigo.value = doConvite
    await olhar()
  }
  // Só com sala: sem ela, nada a atualizar (abrir e entrar já trazem o estado).
  timer = setInterval(() => {
    if (sala.value) void atualizarSala().catch(() => {})
  }, 1000)
})
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <section class="cartao secao jogar-junto">
    <h2 class="titulo">{{ t('Jogar junto') }}</h2>
    <small class="apagado">{{ t('No jogo, abra o mundo para LAN (Esc → Abrir para LAN). Seus amigos entram pelo código, sem Hamachi nem mod, com conexão criptografada.') }}</small>
    <p v-if="erro" class="erro" role="alert">{{ erro }}</p>
    <p v-if="aviso" class="ok" role="status">{{ aviso }}</p>

    <!-- Sala fechada (pelo anfitrião, pela rede ou expulso) -->
    <div v-if="sala?.fase === 'fechada'" class="bloco">
      <p>{{ sala.aviso || t('A sala fechou.') }}</p>
      <button type="button" class="botao-2 pequeno" @click="sair()">{{ t('OK') }}</button>
    </div>

    <!-- Anfitrião -->
    <template v-else-if="sala?.anfitriao">
      <div class="codigo-linha">
        <span class="apagado">{{ t('Código da sala') }}</span>
        <strong class="codigo" aria-live="polite">{{ sala.codigo }}</strong>
        <button type="button" class="botao-2 pequeno" @click="copiar(sala.codigo)"><AmigosIconeLucide :nome="copiado ? 'check' : 'copiar'" />{{ copiado ? t('Copiado') : t('Copiar') }}</button>
        <span v-if="sala.fase === 'reconectando'" class="apagado" role="status">{{ t('Reconectando ao servidor…') }}</span>
      </div>
      <p class="mundo">
        <AmigosIconeLucide nome="rede" :tamanho="18" />
        <span v-if="sala.portaManual">{{ t('Usando a porta {porta} deste computador.', { porta: sala.portaManual }) }}</span>
        <span v-else-if="sala.mundo">{{ t('Mundo aberto para LAN: {motd} (porta {porta})', { motd: sala.mundo.motd || t('sem nome'), porta: sala.mundo.porta }) }}</span>
        <span v-else class="apagado">{{ t('Esperando você abrir o mundo para LAN no jogo…') }}</span>
      </p>
      <details class="avancado">
        <summary>{{ t('Servidor neste computador? Use a porta dele') }}</summary>
        <form class="linha" @submit.prevent="aplicarPorta()">
          <input v-model="portaTexto" type="text" inputmode="numeric" maxlength="5" :placeholder="t('Porta (ex.: 25565)')" :aria-label="t('Porta do servidor')">
          <button type="submit" class="botao-2 pequeno" :disabled="ocupado">{{ portaManual ? t('Usar porta') : t('Detectar sozinho') }}</button>
        </form>
      </details>

      <h3>{{ t('Na sala ({n} de {vagas})', { n: sala.convidados.length, vagas: sala.vagas }) }}</h3>
      <p v-if="!sala.convidados.length" class="apagado">{{ t('Ninguém ainda. Passe o código ou convide um amigo.') }}</p>
      <ul class="pessoas">
        <li v-for="c in sala.convidados" :key="c.slot">
          <span class="inicial" aria-hidden="true"><CabecaSkin :skin="skinDe(c.uuid)" :tamanho="28" /></span>
          <span class="dados">
            <span class="nome">{{ c.nome }}</span>
            <span class="apagado" :class="{ relay: c.via === 'relay' }">{{ textoVia(c) }}</span>
          </span>
          <span class="espaco" />
          <button type="button" class="botao-2 pequeno destrutivo" :aria-label="t('Tirar {nome} da sala', { nome: c.nome })" @click="expulsar(c)"><AmigosIconeLucide nome="x" />{{ t('Tirar') }}</button>
        </li>
      </ul>

      <template v-if="paraConvidar.length">
        <h3>{{ t('Convidar amigos online') }}</h3>
        <div class="convidar">
          <button v-for="a in paraConvidar" :key="a.uuid" type="button" class="botao-2 pequeno" :disabled="ocupado" @click="convidar(a.uuid, a.nome)"><AmigosIconeLucide nome="convidar" />{{ a.nome }}</button>
        </div>
      </template>
      <div><button type="button" class="botao-2 pequeno destrutivo" :disabled="ocupado" @click="sair()">{{ t('Fechar sala') }}</button></div>
    </template>

    <!-- Convidado -->
    <template v-else-if="sala">
      <p>
        <strong>{{ t('Sala de {nome}', { nome: sala.dono?.nome ?? '' }) }}</strong>
        <span class="apagado"> · {{ descricaoInstancia(sala.instancia) }}</span>
      </p>
      <p class="mundo" role="status">
        <AmigosIconeLucide nome="rede" :tamanho="18" />
        <span v-if="sala.fase === 'reconectando'">{{ t('Reconectando ao servidor…') }}</span>
        <span v-else-if="!sala.via">{{ t('Conectando ao anfitrião…') }}</span>
        <span v-else>{{ t('Conectado') }} · {{ textoVia(sala) }}</span>
      </p>
      <p v-if="sala.aviso && !sala.via" class="apagado">{{ sala.aviso }}</p>
      <div class="linha">
        <Seletor v-if="opcoesCompativeis.length > 1" v-model="doConvidado" :opcoes="opcoesCompativeis" :rotulo="t('Instância')" />
        <button type="button" class="botao" :disabled="ocupado || !sala.endereco || !doConvidado" :title="!doConvidado ? t('Você não tem uma instância compatível.') : undefined" @click="jogar()">
          <AmigosIconeLucide nome="entrar" />{{ t('Abrir o jogo na sala') }}
        </button>
        <button type="button" class="botao-2 pequeno" :disabled="ocupado" @click="sair()">{{ t('Sair da sala') }}</button>
      </div>
      <small v-if="sala.endereco" class="apagado">
        {{ t('Com o jogo já aberto, a sala aparece em Multiplayer, na lista LAN. Ou adicione o servidor {endereco}.', { endereco: sala.endereco }) }}
      </small>
      <template v-if="convidados.length">
        <h3>{{ t('Na sala') }}</h3>
        <p class="apagado">{{ convidados.map((c) => c.nome).join(', ') }}</p>
      </template>
    </template>

    <!-- Sem sala -->
    <div v-else class="colunas">
      <div class="bloco">
        <h3>{{ t('Abrir uma sala') }}</h3>
        <Seletor v-model="escolhida" :opcoes="opcoesInstancia" :rotulo="t('Instância do mundo')" :vazio="t('Escolha a instância')" />
        <details class="avancado">
          <summary>{{ t('Servidor neste computador? Use a porta dele') }}</summary>
          <input v-model="portaTexto" type="text" inputmode="numeric" maxlength="5" :placeholder="t('Porta (ex.: 25565)')" :aria-label="t('Porta do servidor')">
        </details>
        <button type="button" class="botao" :disabled="!noTauri() || ocupado || !escolhida" @click="abrir()">{{ ocupado ? t('Abrindo…') : t('Abrir sala') }}</button>
      </div>
      <div class="bloco">
        <h3>{{ t('Entrar numa sala') }}</h3>
        <form class="linha" @submit.prevent="olhar()">
          <input v-model="codigo" type="text" maxlength="7" :placeholder="t('Código da sala')" :aria-label="t('Código da sala')" autocomplete="off" spellcheck="false" class="campo-codigo" @input="olhando = null">
          <button type="submit" class="botao-2" :disabled="!noTauri() || ocupado || codigoNormal.length < 6">{{ t('Procurar') }}</button>
        </form>
        <div v-if="olhando" class="achada">
          <p>
            <strong>{{ t('Sala de {nome}', { nome: olhando.sala.dono.nome }) }}</strong>
            <span class="apagado"> · {{ descricaoInstancia(olhando.sala.instancia) }} · {{ t('{n} de {vagas} na sala', { n: olhando.sala.convidados, vagas: olhando.sala.vagas }) }}</span>
          </p>
          <Seletor v-if="opcoesCompativeis.length > 1" v-model="doConvidado" :opcoes="opcoesCompativeis" :rotulo="t('Instância')" />
          <p v-else-if="!opcoesCompativeis.length" class="apagado">{{ t('Você não tem uma instância compatível. Dá para entrar e abrir o jogo por conta própria.') }}</p>
          <div class="linha">
            <button v-if="olhando.instalar && !olhando.instancias.length" type="button" class="botao-2 pequeno" :disabled="ocupado" @click="instalar()"><AmigosIconeLucide nome="baixar" />{{ t('Instalar modpack') }}</button>
            <button type="button" class="botao" :disabled="ocupado" @click="entrar()"><AmigosIconeLucide nome="entrar" />{{ ocupado ? t('Entrando…') : t('Entrar') }}</button>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.secao { padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; }
.secao h2 { margin: 0; font-size: 20px; }
h3 { margin: 4px 0 0; font-size: 15px; }
.colunas { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 20px; }
.bloco { display: flex; flex-direction: column; gap: 10px; align-items: flex-start; }
.bloco > :deep(*) { max-width: 100%; }
.linha { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
input { background: var(--fundo); color: var(--texto); border: 1px solid var(--borda-forte); padding: 10px 12px; font: inherit; font-size: 14px; }
.campo-codigo { width: 150px; text-transform: uppercase; letter-spacing: 0.15em; font-weight: 600; }
.codigo-linha { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.codigo { font-size: 28px; letter-spacing: 0.2em; font-family: ui-monospace, monospace; color: var(--lilas); user-select: all; }
.mundo { display: flex; align-items: center; gap: 8px; margin: 0; }
.avancado summary { cursor: pointer; font-size: 13px; color: var(--texto-2, #a8a3b8); }
.avancado[open] summary { margin-bottom: 8px; }
.achada { display: flex; flex-direction: column; gap: 10px; padding: 12px; border: 1px solid var(--borda-forte); width: 100%; }
.achada p { margin: 0; }
.pessoas { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
.pessoas li { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.inicial { width: 28px; height: 28px; flex: none; display: grid; place-items: center; }
.dados { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.dados .apagado { font-size: 13px; }
.relay { color: #fcd34d; }
.nome { font-weight: 600; }
.espaco { flex: 1; }
.convidar { display: flex; gap: 8px; flex-wrap: wrap; }
.pequeno { min-height: 34px; padding: 0 12px; font-size: 13px; }
.destrutivo { color: #fca5a5; border-color: #7f1d1d; }
.erro { color: #fca5a5; margin: 0; }
.ok { color: #86efac; margin: 0; }
</style>
