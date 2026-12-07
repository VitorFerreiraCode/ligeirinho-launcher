<script setup lang="ts">
const versoes = [
  { id: '1.8.9', loader: 'Forge', desc: 'PvP clássico' },
  { id: '26.3', loader: 'Fabric', desc: 'Versão mais recente' },
]
const escolhida = ref('1.8.9')
const atual = computed(() => versoes.find((v) => v.id === escolhida.value)!)
</script>

<template>
  <Cabecalho titulo="Início" />
  <section class="cartao destaque">
    <img class="gato" src="/mascote.svg" alt="" width="260" height="280">
    <div class="topo">
      <h2 class="titulo">Pronto para jogar</h2>
      <p class="apagado">Escolha a versão. O Ligeirinho instala o jogo, o loader e o Java sozinho.</p>
    </div>
    <div class="versoes" role="radiogroup" aria-label="Versão do jogo">
      <button
        v-for="v in versoes" :key="v.id" type="button" role="radio" :aria-checked="escolhida === v.id"
        class="versao" :class="{ ativa: escolhida === v.id }" @click="escolhida = v.id"
      >
        <span class="titulo numero">{{ v.id }}</span>
        <span class="loader">{{ v.loader }}</span>
        <span class="apagado desc">{{ v.desc }}</span>
      </button>
    </div>
    <div class="jogar">
      <button type="button" class="botao grande" disabled title="Chega no marco M5 da Fase 1">JOGAR »</button>
      <span class="apagado">{{ atual.id }} {{ atual.loader }} · o botão Jogar chega no marco M5</span>
    </div>
  </section>
  <div class="paineis">
    <section class="cartao painel">
      <h2 class="titulo">Amigos online</h2>
      <p class="apagado">Quem estiver jogando com o Ligeirinho aparece aqui, com o servidor e um botão para entrar junto.</p>
    </section>
    <section class="cartao painel">
      <h2 class="titulo">Servidores da galera</h2>
      <p class="apagado">Ping e jogadores online, entrar com um clique.</p>
    </section>
  </div>
</template>

<style scoped>
.destaque { position: relative; overflow: hidden; padding: 40px; display: flex; flex-direction: column; gap: 28px; }
.gato { position: absolute; right: 40px; top: 16px; pointer-events: none; }
.topo, .versoes, .jogar { position: relative; }
.topo h2 { margin: 0; font-size: 56px; line-height: 1; }
.topo p { margin: 6px 0 0; font-size: 16px; }
.versoes { display: flex; gap: 16px; flex-wrap: wrap; }
.versao { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; min-width: 200px; padding: 18px 22px; text-align: left; color: var(--texto); background: var(--menu); border: 2px solid var(--borda); }
.versao.ativa { background: var(--superficie-2); border-color: var(--roxo); }
.numero { font-size: 30px; line-height: 1; }
.loader { font-weight: 600; font-size: 14px; }
.desc { font-size: 13px; }
.jogar { display: flex; align-items: center; gap: 24px; flex-wrap: wrap; }
.grande { min-height: 64px; padding: 0 56px; font-size: 30px; font-weight: 900; letter-spacing: 1px; transform: skewX(-14deg); }
.paineis { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px; }
.painel { padding: 24px; }
.painel h2 { margin: 0 0 12px; font-size: 20px; font-weight: 800; }
.painel p { margin: 0; line-height: 1.5; font-size: 14px; }
@media (max-width: 1100px) { .gato { opacity: 0.25; } }
</style>
