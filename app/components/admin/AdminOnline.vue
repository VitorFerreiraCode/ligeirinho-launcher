<script setup lang="ts">
// Online: quem está com o launcher aberto ou jogando. Atualiza a cada 30 s enquanto a aba está visível.
import { chamarAdmin, quandoAdmin, useCargaAdmin, type Online, type UsuarioOnline } from '~/composables/useAdmin'

const { dados, carregando, erro, carregar } = useCargaAdmin(() => chamarAdmin<Online>('admin_online'))

function atualizar() {
  if (document.visibilityState === 'visible' && !carregando.value) void carregar()
}
let relogio: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  void carregar()
  relogio = setInterval(atualizar, 30_000)
  document.addEventListener('visibilitychange', atualizar)
})
onBeforeUnmount(() => {
  clearInterval(relogio)
  document.removeEventListener('visibilitychange', atualizar)
})

const jogo = (u: UsuarioOnline) => [u.versaoMinecraft, u.loader].filter(Boolean).join(' · ') || '—'
const client = (u: UsuarioOnline) => (typeof u.ligeirinho === 'string' && u.ligeirinho ? u.ligeirinho : u.ligeirinho ? t('Sim') : '—')
</script>

<template>
  <section class="cartao bloco">
    <header class="topo">
      <h2>{{ t('Quem está online') }}</h2>
      <button type="button" class="botao-2" :disabled="carregando" @click="carregar">{{ carregando ? t('Atualizando…') : t('Atualizar') }}</button>
    </header>
    <AdminEstado :carregando="carregando" :erro="erro" :tem="!!dados" :vazio="t('Ninguém online agora.')" @tentar="carregar">
      <template v-if="dados">
        <dl class="contadores">
          <div><dt>{{ t('Launcher aberto') }}</dt><dd>{{ dados.launcherAberto }}</dd></div>
          <div><dt>{{ t('Jogando') }}</dt><dd>{{ dados.jogando }}</dd></div>
        </dl>
        <p v-if="!dados.usuarios.length" class="apagado">{{ t('Ninguém online agora.') }}</p>
        <div v-else class="rolagem">
          <table>
            <thead>
              <tr>
                <th scope="col">{{ t('Jogador') }}</th><th scope="col">{{ t('Estado') }}</th><th scope="col">{{ t('Minecraft') }}</th>
                <th scope="col">{{ t('Ligeirinho') }}</th><th scope="col">{{ t('Servidor') }}</th><th scope="col">{{ t('Desde') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="u in dados.usuarios" :key="u.uuid || u.nome">
                <td><strong>{{ u.nome }}</strong></td>
                <td><span class="etiqueta" :class="u.estado === 'jogando' ? 'bom' : 'espera'">{{ u.estado === 'jogando' ? t('Jogando') : t('No launcher') }}</span></td>
                <td>{{ jogo(u) }}</td>
                <td>{{ client(u) }}</td>
                <td>{{ u.servidor || '—' }}</td>
                <td>{{ quandoAdmin(u.desde) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
    </AdminEstado>
  </section>
</template>

<style scoped>
.contadores { display: flex; gap: 40px; margin: 0; }
.contadores div { display: flex; flex-direction: column-reverse; }
.contadores dt { color: var(--apagado); font-size: 14px; }
.contadores dd { margin: 0; font-family: var(--titulo); font-style: italic; font-weight: 900; font-size: 40px; line-height: 1.1; font-variant-numeric: tabular-nums; }
</style>
