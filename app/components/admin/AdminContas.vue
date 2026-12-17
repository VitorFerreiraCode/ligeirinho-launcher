<script setup lang="ts">
// Busca de contas Minecraft que já entraram no launcher, com cargos, selos e Premium. Clicar no nome abre a ficha.
import { chamarAdmin, premiumAdmin, quandoAdmin, useBuscaAdmin, type ContaAdmin } from '~/composables/useAdmin'

const busca = ref('')
const buscando = computed(() => !!busca.value.trim())
const contas = useBuscaAdmin([busca], () => buscando.value, () => chamarAdmin<ContaAdmin[]>('admin_contas', { busca: busca.value }))

const NOMES: Record<string, string> = {
  owner: _t('Owner'), admin: _t('Admin'), dev: _t('Dev'), tester: _t('Tester'), beta: _t('Beta'), premium: _t('Premium'),
}
const nome = (id: string) => (NOMES[id] ? t(NOMES[id]) : id)
/** Conta com a ficha aberta. */
const aberta = ref<ContaAdmin | null>(null)
</script>

<template>
  <section class="cartao bloco">
    <h2><label for="busca-contas">{{ t('Contas') }}</label></h2>
    <input id="busca-contas" v-model="busca" type="search" class="texto" maxlength="100" autocomplete="off" spellcheck="false" :placeholder="t('Nome no Minecraft')">
    <p v-if="!buscando" class="apagado">{{ t('Digite um nome para ver os cargos, os selos e o Premium da conta.') }}</p>
    <AdminEstado
      v-else :carregando="contas.carregando.value" :erro="contas.erro.value" :tem="!!contas.dados.value?.length"
      :vazio="t('Nenhuma conta com esse nome entrou no launcher.')" @tentar="contas.carregar"
    >
      <div class="rolagem">
        <table>
          <thead>
            <tr>
              <th scope="col">{{ t('Jogador') }}</th><th scope="col">{{ t('Cargos') }}</th><th scope="col">{{ t('Selos') }}</th>
              <th scope="col">{{ t('Premium') }}</th><th scope="col">{{ t('Discord') }}</th><th scope="col">{{ t('Primeira entrada') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="c in contas.dados.value" :key="c.uuid">
              <td><button type="button" class="jogador" :aria-label="t('Abrir a ficha de {nome}', { nome: c.nome || c.uuid })" @click="aberta = c">{{ c.nome || c.uuid }}</button></td>
              <td><div class="grupo"><span v-for="x in c.cargos" :key="x" class="etiqueta espera">{{ nome(x) }}</span><template v-if="!c.cargos.length">—</template></div></td>
              <td><div class="grupo"><span v-for="x in c.selos" :key="x" class="etiqueta">{{ nome(x) }}</span><template v-if="!c.selos.length">—</template></div></td>
              <td>{{ premiumAdmin(c.premium) }}</td>
              <td>{{ c.discordId ? t('Vinculado') : '—' }}</td>
              <td>{{ quandoAdmin(c.primeiroLoginEm) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </AdminEstado>
  </section>
  <AdminFicha :conta="aberta" @fechar="aberta = null" />
</template>

<style scoped>
.jogador { min-height: 32px; padding: 0; background: none; border: 0; color: var(--lilas-claro); font-weight: 700; text-align: left; text-decoration: underline; text-underline-offset: 3px; overflow-wrap: anywhere; }
.jogador:hover { color: var(--claro); }
.grupo { display: flex; gap: 6px; flex-wrap: wrap; }
</style>
