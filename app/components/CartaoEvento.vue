<script setup lang="ts">
// Evento aberto no Início: o que dá para ganhar, até quando e o que a pessoa já tem.
import { desenharMiniatura, equipadosDe, nomeEvento, useCosmeticos } from '~/composables/useCosmeticos'
import { localidade } from '~/composables/useIdioma'
import { eventoAberto } from '~/lib/periodo'

const props = defineProps<{ comConta: boolean }>()
const estado = useCosmeticos()
const equipados = computed(() => equipadosDe(estado.value))
const meus = computed(() => new Set(estado.value.eu?.itens ?? []))
/** Só o que é de todo jogador, ou o que a pessoa já tem: item trancado não é presente. */
const evento = computed(() => eventoAberto(estado.value.itens, (i) => !i.requer || meus.value.has(i.id)))
const tenho = computed(() => evento.value?.itens.filter((i) => meus.value.has(i.id)).length ?? 0)
const data = computed(() => (evento.value ? new Date(evento.value.ate).toLocaleDateString(localidade(), { day: '2-digit', month: '2-digit' }) : ''))
const texto = computed(() => {
  const total = evento.value?.itens.length ?? 0
  if (!props.comConta) return t('Entre com a sua conta até {data} e ganhe os itens do evento. Eles ficam com você para sempre.', { data: data.value })
  if (total && tenho.value === total) return t('Os {n} itens do evento já são seus, para sempre. Escolha o que usar.', { n: total })
  return t('Os itens do evento vão até {data}. Quem entra nesse período fica com eles para sempre.', { data: data.value })
})

const tentadas = new Set<string>()
watch(evento, (e) => {
  for (const i of e?.itens ?? []) {
    if (estado.value.miniaturas[i.id] || tentadas.has(i.id)) continue
    tentadas.add(i.id)
    // Sem miniatura, fica só o quadro com o nome no título.
    desenharMiniatura(i).catch(() => {})
  }
}, { immediate: true })
</script>

<template>
  <section v-if="evento" class="cartao evento">
    <div class="texto">
      <h2 class="titulo">{{ t(nomeEvento(evento.id)) }}</h2>
      <p class="apagado">{{ texto }}</p>
      <NuxtLink :to="comConta ? '/cosmeticos' : '/contas'" class="botao-2 ir">
        <Icone :nome="comConta ? 'cosmeticos' : 'contas'" :tamanho="16" />{{ comConta ? t('Ver cosméticos') : t('Entrar') }}
      </NuxtLink>
    </div>
    <ul>
      <li v-for="i in evento.itens" :key="i.id" :class="{ equipado: equipados[i.tipo] === i.id }" :title="i.nome">
        <img v-if="estado.miniaturas[i.id]" :src="estado.miniaturas[i.id]" :alt="i.nome" width="64" height="64">
        <span v-else class="so-nome">{{ i.nome }}</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.evento { display: flex; align-items: center; gap: 24px; flex-wrap: wrap; padding: 24px; }
.texto { flex: 1; min-width: 260px; }
.texto h2 { margin: 0 0 8px; font-size: 20px; font-weight: 800; }
.texto p { margin: 0; line-height: 1.5; font-size: 14px; }
.ir { display: inline-flex; align-items: center; gap: 8px; min-height: 36px; margin-top: 14px; padding: 0 14px; font-size: 14px; text-decoration: none; }
ul { display: flex; flex-wrap: wrap; flex: 1 1 260px; justify-content: flex-end; gap: 8px; margin: 0; padding: 0; list-style: none; }
li { display: grid; place-items: center; flex: none; width: 76px; height: 76px; background: var(--superficie-2); border: 1px solid var(--borda); }
li.equipado { border-color: var(--lilas); }
li img { object-fit: contain; }
.so-nome { padding: 4px; font-size: 11px; line-height: 1.3; text-align: center; color: var(--apagado); overflow-wrap: anywhere; }
@media (max-width: 1100px) { ul { justify-content: flex-start; } }
</style>
