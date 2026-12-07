// Carrega as contas ao abrir o app, sem segurar a primeira tela.
import { carregarContas } from '~/composables/useContas'

export default defineNuxtPlugin(() => {
  void carregarContas()
})
