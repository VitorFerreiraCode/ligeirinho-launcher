<script setup lang="ts">
// Modal próprio (nunca alert/confirm do navegador): <dialog> nativo, com foco preso e Esc para fechar.
const props = defineProps<{ aberto: boolean; titulo: string; largo?: boolean }>()
const emit = defineEmits<{ fechar: [] }>()
const caixa = ref<HTMLDialogElement | null>(null)
const id = useId()

function sincronizar() {
  const d = caixa.value
  if (!d) return
  if (props.aberto && !d.open) d.showModal()
  else if (!props.aberto && d.open) d.close()
}
// Telas Lazy já nascem abertas e montam fora do ciclo do Vue: um nextTick no setup roda antes de o
// <dialog> existir e o modal nunca abria. No onMounted ele sempre existe.
onMounted(sincronizar)
watch(() => props.aberto, sincronizar, { flush: 'post' })
</script>

<template>
  <dialog ref="caixa" class="modal" :class="{ largo }" :aria-labelledby="id" @close="emit('fechar')">
    <template v-if="aberto">
      <h2 :id="id" class="titulo">{{ titulo }}</h2>
      <slot />
      <div class="botoes"><slot name="botoes" /></div>
    </template>
  </dialog>
</template>

<style scoped>
.modal { width: min(480px, calc(100vw - 48px)); padding: 28px; background: var(--superficie); color: var(--texto); border: 1px solid var(--borda-forte); }
.modal.largo { width: min(640px, calc(100vw - 48px)); }
.modal::backdrop { background: rgba(11, 9, 18, 0.72); }
h2 { margin: 0 0 12px; font-size: 24px; }
.botoes { display: flex; justify-content: flex-end; gap: 12px; margin-top: 20px; flex-wrap: wrap; }
.modal :deep(p) { margin: 0; line-height: 1.5; word-break: break-word; }
</style>
