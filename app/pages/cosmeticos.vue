<script setup lang="ts">
import { contaAtiva, useContas } from '~/composables/useContas'
import { atualizarCosmeticos, carregarCosmeticos, desenharMiniatura, equipadosDe, equipar, INSIGNIA_PADRAO, oQueLibera, TIPOS, useCosmeticos, type ItemCatalogo, type TipoCosmetico } from '~/composables/useCosmeticos'
import { noTauri } from '~/composables/useNucleo'

const estado = useCosmeticos()
const contas = useContas()
const ativa = computed(() => contaAtiva(contas.value))
const noApp = ref(false)

const aba = ref<TipoCosmetico>('capa')
/** Item em pré-visualização em cada aba (clicar num card). */
const previa = ref<Partial<Record<TipoCosmetico, string>>>({})
const salvando = ref(false)
const erroAcao = ref('')
const miniaturas = computed(() => estado.value.miniaturas)
/** Itens cujo desenho falhou: não tenta de novo até a tela reler. */
const semMiniatura = ref(new Set<string>())

// Ao abrir a tela e ao voltar do jogo para o launcher: o que foi equipado lá aparece aqui.
const reler = () => {
  if (!noApp.value || salvando.value) return
  if (semMiniatura.value.size) semMiniatura.value = new Set()
  void atualizarCosmeticos()
}

onMounted(() => {
  noApp.value = noTauri()
  reler()
  window.addEventListener('focus', reler)
})
onBeforeUnmount(() => window.removeEventListener('focus', reler))

// Trocar de conta troca os itens e os equipados.
watch(() => ativa.value?.id, (novo, antigo) => {
  if (noApp.value && novo !== antigo) {
    previa.value = {}
    void carregarCosmeticos()
  }
})

const equipados = computed(() => equipadosDe(estado.value))
const meus = computed(() => new Set(estado.value.eu?.itens ?? []))
/** Sem saber o que a pessoa tem (sem login), nada aparece trancado. */
const bloqueado = (i: ItemCatalogo) => !!estado.value.eu && !meus.value.has(i.id) && equipados.value[i.tipo] !== i.id
const daAba = computed(() => estado.value.itens.filter((i) => i.tipo === aba.value))
const porId = computed(() => new Map(estado.value.itens.map((i) => [i.id, i])))
const contagem = (tipo: TipoCosmetico) => estado.value.itens.filter((i) => i.tipo === tipo).length

/** O que aparece no boneco: o equipado de cada tipo, trocado pela prévia quando houver. */
const noBoneco = computed<ItemCatalogo[]>(() =>
  TIPOS.map(({ tipo }) => porId.value.get(previa.value[tipo] ?? equipados.value[tipo] ?? ''))
    .filter((i): i is ItemCatalogo => !!i),
)

const selecionado = computed(() => {
  const id = previa.value[aba.value] ?? equipados.value[aba.value]
  return id ? porId.value.get(id) ?? null : null
})
const selecionadoEquipado = computed(() => !!selecionado.value && equipados.value[aba.value] === selecionado.value.id)
/** A insígnia padrão não sai: escolha outra para trocar. */
const fixo = computed(() => selecionadoEquipado.value && selecionado.value?.id === INSIGNIA_PADRAO)

function escolher(i: ItemCatalogo) {
  erroAcao.value = ''
  previa.value = { ...previa.value, [i.tipo]: i.id }
}

function desfazerPrevia() {
  const { [aba.value]: _, ...resto } = previa.value
  previa.value = resto
}

async function alternar() {
  const item = selecionado.value
  if (!item || salvando.value) return
  salvando.value = true
  erroAcao.value = ''
  try {
    await equipar(item.tipo, selecionadoEquipado.value ? null : item.id)
    if (!selecionadoEquipado.value) desfazerPrevia()
  } catch (e) {
    erroAcao.value = String(e)
  } finally {
    salvando.value = false
  }
}

// Só a aba aberta desenha o que ainda não tem miniatura salva; o núcleo limita os downloads juntos.
const desenhando = new Set<string>()
watch(
  () => daAba.value.filter((i) => !miniaturas.value[i.id] && !semMiniatura.value.has(i.id)),
  (faltam) => {
    for (const i of faltam) {
      if (desenhando.has(i.id)) continue
      desenhando.add(i.id)
      desenharMiniatura(i)
        // Sem miniatura, o card mostra só o nome.
        .catch(() => { semMiniatura.value = new Set([...semMiniatura.value, i.id]) })
        .finally(() => desenhando.delete(i.id))
    }
  },
  { immediate: true },
)

const rotuloPreview = computed(() => {
  const nomes = noBoneco.value.map((i) => i.nome)
  return nomes.length
    ? t('Pré-visualização do jogador com {itens}. Arraste ou use as setas para girar.', { itens: nomes.join(', ') })
    : t('Pré-visualização do jogador. Arraste ou use as setas para girar.')
})
</script>

<template>
  <Cabecalho :titulo="t('Cosméticos')" :sub="t('Clique para pré-visualizar. Você pode equipar um item de cada tipo.')" />

  <div class="tela">
    <section class="palco" :aria-label="t('Pré-visualização')">
      <PreviewJogador :skin="ativa?.skin ?? null" :itens="noBoneco" :foco="aba" :rotulo="rotuloPreview" />
      <p class="dica apagado">{{ t('Arraste para girar') }}</p>
    </section>

    <section class="lado">
      <div class="abas" role="tablist" :aria-label="t('Tipos de cosmético')">
        <button
          v-for="tp in TIPOS" :id="`aba-${tp.tipo}`" :key="tp.tipo" type="button" role="tab" class="aba"
          :aria-selected="aba === tp.tipo" aria-controls="painel-itens" @click="aba = tp.tipo"
        >
          {{ t(tp.rotulo) }}<span v-if="estado.itens.length" class="qtd">{{ contagem(tp.tipo) }}</span>
        </button>
      </div>

      <div id="painel-itens" role="tabpanel" :aria-labelledby="`aba-${aba}`" class="painel">
        <div v-if="!noApp" class="cartao aviso">
          <img src="/mascote-cabeca.svg" alt="" width="56" height="64">
          <div>
            <p class="titulo forte">{{ t('Abra pelo app') }}</p>
            <p class="apagado">{{ t('Os cosméticos vêm do servidor do Ligeirinho. Abra pelo app (pnpm app:dev) para ver e equipar.') }}</p>
          </div>
        </div>

        <div v-else-if="estado.erro && !estado.carregando" class="cartao aviso" role="alert">
          <div>
            <p class="titulo forte">{{ t('Não deu para carregar os cosméticos') }}</p>
            <p class="apagado">{{ estado.erro }}</p>
          </div>
          <button type="button" class="botao-2" @click="carregarCosmeticos()">{{ t('Tentar de novo') }}</button>
        </div>

        <div v-else-if="!estado.itens.length && !estado.carregado" class="grade" aria-busy="true" :aria-label="t('Carregando cosméticos')">
          <div v-for="n in 6" :key="n" class="card esqueleto" aria-hidden="true">
            <div class="miniatura" /><span class="nome">&nbsp;</span><span class="sub">&nbsp;</span>
          </div>
        </div>

        <p v-else-if="!daAba.length" class="cartao vazio apagado">{{ t('Ainda não há itens deste tipo. Novos itens chegam com as atualizações.') }}</p>

        <div v-else class="grade">
          <button
            v-for="i in daAba" :key="i.id" type="button" class="card"
            :class="{ equipado: equipados[i.tipo] === i.id, previa: selecionado?.id === i.id, bloqueado: bloqueado(i) }"
            :aria-pressed="selecionado?.id === i.id" @click="escolher(i)"
          >
            <span class="miniatura" :class="{ esperando: !miniaturas[i.id] && !semMiniatura.has(i.id) }" aria-hidden="true">
              <img v-if="miniaturas[i.id]" :src="miniaturas[i.id]" alt="" :width="i.modelo ? 96 : 64" :height="i.modelo ? 96 : 64">
            </span>
            <span class="nome">{{ i.nome }}</span>
            <span v-if="bloqueado(i)" class="sub trancado" :title="t('Bloqueado')"><Icone nome="cadeado" :tamanho="14" />{{ t(oQueLibera(i)) }}</span>
            <span v-else class="sub" :class="{ lilas: equipados[i.tipo] === i.id }">
              {{ equipados[i.tipo] === i.id ? t('Equipado') : t(TIPOS.find((tp) => tp.tipo === i.tipo)?.singular ?? '') }}
            </span>
          </button>
        </div>
      </div>

      <div v-if="noApp && (estado.carregado || !estado.erro)" class="cartao acao">
        <div class="texto">
          <template v-if="!estado.carregado">
            <span class="forte">{{ t('Carregando cosméticos') }}</span>
            <span class="apagado">{{ t('Clique num item para ver como fica.') }}</span>
          </template>
          <template v-else-if="selecionado">
            <span class="forte">{{ selecionado.nome }}</span>
            <span class="apagado">{{ selecionadoEquipado ? t('Equipado. Seus amigos com o Ligeirinho veem no jogo.') : bloqueado(selecionado) ? t('Bloqueado. Libera com: {requisito}.', { requisito: t(oQueLibera(selecionado)) }) : t('Pré-visualizando. Equipe para usar no jogo.') }}</span>
          </template>
          <template v-else>
            <span class="forte">{{ t('Nada equipado aqui') }}</span>
            <span class="apagado">{{ t('Clique num item para ver como fica.') }}</span>
          </template>
        </div>
        <div class="botoes">
          <button v-if="selecionado && !selecionadoEquipado && previa[aba]" type="button" class="botao-2" @click="desfazerPrevia()">{{ t('Voltar') }}</button>
          <button
            v-if="selecionado && !fixo" type="button" :class="selecionadoEquipado ? 'botao-2' : 'botao'"
            :disabled="salvando || (!selecionadoEquipado && !meus.has(selecionado.id))" @click="alternar()"
          >
            {{ salvando ? t('Salvando…') : selecionadoEquipado ? t('Remover') : t('Equipar') }}
          </button>
        </div>
        <p v-if="erroAcao" class="erro" role="alert">{{ erroAcao }}</p>
      </div>
    </section>
  </div>
</template>

<style scoped>
.tela { display: flex; gap: 24px; flex-wrap: wrap; align-items: stretch; }
.palco {
  position: relative; flex: 1 1 340px; height: 560px; min-width: 0;
  background: radial-gradient(circle at 50% 60%, #2a1a52 0%, var(--superficie) 55%, var(--fundo) 100%);
  border: 1px solid var(--borda);
}
.dica { position: absolute; top: 12px; left: 0; right: 0; margin: 0; text-align: center; font-size: 13px; pointer-events: none; }
.lado { flex: 999 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 16px; }

.abas { display: flex; gap: 4px; border-bottom: 1px solid var(--borda); flex-wrap: wrap; }
.aba {
  display: inline-flex; align-items: center; gap: 8px; min-height: 44px; padding: 0 16px; margin-bottom: -1px;
  background: transparent; color: var(--apagado); border: 0; border-bottom: 2px solid transparent;
  font-family: var(--titulo); font-style: italic; font-weight: 800; font-size: 16px;
}
.aba:hover { color: var(--texto); }
.aba[aria-selected='true'] { color: var(--texto); border-bottom-color: var(--roxo); }
.qtd { font-family: var(--corpo); font-style: normal; font-weight: 600; font-size: 12px; color: var(--apagado); background: var(--superficie-2); padding: 1px 7px; }

.grade { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px; }
.card {
  display: flex; flex-direction: column; padding: 0; text-align: left;
  background: var(--superficie); border: 2px solid var(--borda); color: var(--texto);
}
.card:hover { border-color: var(--borda-forte); }
.card.equipado { background: var(--superficie-2); border-color: var(--roxo); }
.card.previa { border-color: var(--lilas); }
.miniatura { height: 96px; width: 100%; display: flex; align-items: center; justify-content: center; background: var(--fundo); }
.miniatura img { image-rendering: pixelated; }
.nome { padding: 12px 14px 2px; font-weight: 600; font-size: 14px; }
.sub { padding: 0 14px 12px; font-size: 13px; color: var(--apagado); }
.sub.lilas { color: var(--lilas-claro); }
.sub.trancado { display: flex; align-items: center; gap: 6px; }
.sub.trancado svg { flex: none; }
.card.bloqueado .miniatura img { opacity: 0.45; }
.esqueleto { pointer-events: none; }
.miniatura.esperando, .esqueleto .miniatura, .esqueleto .nome, .esqueleto .sub { background: var(--superficie-2); }
.esqueleto .nome { margin: 12px 14px 6px; padding: 0; width: 60%; }
.esqueleto .sub { margin: 0 14px 12px; padding: 0; width: 35%; }
@media (prefers-reduced-motion: no-preference) {
  .esqueleto, .miniatura.esperando { animation: pulsar 1.4s ease-in-out infinite; }
}
@keyframes pulsar { 50% { opacity: 0.55; } }

.aviso { display: flex; align-items: center; gap: 20px; padding: 24px; flex-wrap: wrap; }
.aviso > div { flex: 1; min-width: 220px; }
.aviso p { margin: 0; line-height: 1.5; }
.forte { font-weight: 700; font-size: 16px; }
p.forte { font-size: 20px; margin-bottom: 4px !important; }
.vazio { margin: 0; padding: 24px; }

.acao { display: flex; gap: 16px; align-items: center; padding: 20px; flex-wrap: wrap; }
.acao .texto { flex: 1; min-width: 240px; display: flex; flex-direction: column; gap: 4px; }
.acao .texto .apagado { font-size: 14px; }
.botoes { display: flex; gap: 12px; }
.erro { flex-basis: 100%; margin: 0; color: #fca5a5; }

@media (max-width: 1100px) {
  .grade { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
