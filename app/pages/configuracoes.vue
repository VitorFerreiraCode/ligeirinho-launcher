<script setup lang="ts">
import { infoApp, type InfoApp } from '~/composables/useNucleo'
const info = ref<InfoApp | null>(null)
const erro = ref('')
onMounted(async () => {
  try { info.value = await infoApp() } catch (e) { erro.value = String(e) }
})
</script>

<template>
  <Cabecalho titulo="Configurações" sub="Valem para todas as instâncias, a menos que uma instância mude algo." />
  <section class="cartao secao">
    <h2 class="titulo">Sobre</h2>
    <dl v-if="info">
      <dt>Versão</dt><dd>{{ info.versao }}</dd>
      <dt>Sistema</dt><dd>{{ info.sistema }}</dd>
      <dt>Memória do PC</dt><dd>{{ (info.memoriaTotalMb / 1024).toFixed(1) }} GB</dd>
      <dt>Pasta de dados</dt><dd><code>{{ info.pastaDados }}</code></dd>
    </dl>
    <p v-else-if="erro" class="apagado">Não foi possível falar com o núcleo: {{ erro }}</p>
    <p v-else class="apagado">Abra pelo app (pnpm app:dev) para ver os dados do núcleo.</p>
    <p>Software livre sob a licença GPL-3.0 · <a href="https://github.com/VitorFerreiraCode/ligeirinho-launcher" target="_blank" rel="noopener">código-fonte no GitHub</a></p>
    <p class="apagado aviso">NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</p>
  </section>
</template>

<style scoped>
.secao { padding: 28px; display: flex; flex-direction: column; gap: 16px; max-width: 760px; }
h2 { margin: 0; font-size: 20px; font-weight: 800; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 8px 24px; margin: 0; }
dt { color: var(--apagado); }
dd { margin: 0; }
code { font-size: 13px; color: var(--lilas-claro); }
p { margin: 0; }
.aviso { font-size: 12px; letter-spacing: 0.5px; }
</style>
