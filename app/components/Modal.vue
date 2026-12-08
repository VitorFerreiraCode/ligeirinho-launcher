<script setup lang="ts">
// Modal próprio (nunca alert/confirm do navegador): <dialog> nativo, com foco preso e Esc para fechar.
const props = defineProps<{ aberto: boolean; titulo: string; largo?: boolean }>()
const emit = defineEmits<{ fechar: [] }>()
const caixa = ref<HTMLDialogElement | null>(null)
const id = useId()

watch(
  () => props.aberto,
  async (a) => {
    await nextTick()
    if (a && !caixa.value?.open) caixa.value?.showModal()
    else if (!a && caixa.value?.open) caixa.value.close()
  },
  { immediate: true },
)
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
