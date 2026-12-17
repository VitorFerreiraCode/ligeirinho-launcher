<script setup lang="ts">
// Aviso discreto de que o servidor do Ligeirinho não responde e a tela mostra os dados salvos.
// Enquanto isso, tenta de novo a cada minuto; quando volta, recarrega a conta, os testes e os cosméticos.
import { invoke } from '@tauri-apps/api/core'
import { entrarConta } from '~/composables/useConta'
import { carregarCosmeticos } from '~/composables/useCosmeticos'
import { noTauri } from '~/composables/useNucleo'
import { carregarTester } from '~/composables/useTester'

const TENTAR_DE_NOVO = 60_000

const offline = ref(false)
let ultimaTentativa = 0
let relogio: ReturnType<typeof setInterval> | undefined

async function conferir() {
  const antes = offline.value
  offline.value = await invoke<boolean>('sem_conexao_estado').catch(() => false)
  if (offline.value && !antes) ultimaTentativa = Date.now()
  if (offline.value && Date.now() - ultimaTentativa >= TENTAR_DE_NOVO) {
    ultimaTentativa = Date.now()
    void entrarConta()
  }
  if (antes && !offline.value) {
    await entrarConta()
    void carregarTester().catch(() => {})
    void carregarCosmeticos()
  }
}

onMounted(() => {
  if (noTauri()) relogio = setInterval(() => void conferir(), 5000)
})
onBeforeUnmount(() => clearInterval(relogio))
</script>

<template>
  <p v-if="offline" class="aviso-offline apagado" role="status">
    <Icone nome="semRede" :tamanho="16" />{{ t('Sem conexão com o Ligeirinho: mostrando os dados salvos.') }}
  </p>
</template>

<style scoped>
.aviso-offline { display: flex; align-items: center; gap: 8px; margin: 0; padding: 8px 12px; background: var(--superficie); border: 1px solid var(--borda); font-size: 13px; }
</style>
