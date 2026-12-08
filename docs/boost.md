# Boost de desempenho

Regra: deixar o jogo o mais leve possível **sem mudar o visual** nem a renderização que o jogador
escolheu. Tudo o que o Boost faz pode ser desfeito: desligar renomeia os mods para `.disabled`
(religar não baixa de novo) e as flags do Java só entram enquanto ele está ligado.

Código: `src-tauri/crates/core/src/conteudo.rs` (`BOOST_FABRIC`, `BOOST_FORGE_189`,
`opcoes_do_boost`, `JVM_BOOST`, `DYNAMIC_FPS`) e `rodar` em `src-tauri/src/lib.rs`.

## Fabric (qualquer versão)

| Mod | O que faz | Config |
| --- | --- | --- |
| Sodium | Renderização nova; no padrão desenha igual ao vanilla | Padrão (já é o melhor: chunks em segundo plano, culling ligado, threads automáticas) |
| Lithium | Física, IA dos mobs, redstone e ticks mais rápidos, mesmo comportamento | Padrão |
| FerriteCore | Bem menos RAM com estados e modelos de blocos | Padrão |
| ImmediatelyFast | HUD, textos, placas e entidades com menos chamadas à GPU | Padrão |
| EntityCulling | Não desenha entidades e blocos com entidade (baús, placas) escondidos | Padrão |
| BadOptimizations | Pula recálculos de luz, céu e mapa de cores quando nada mudou | Padrão |
| Dynamic FPS | Diminui o FPS quando a janela não está em uso | **Próprio**, abaixo |

As dependências (Fabric API etc.) vêm junto pelo Modrinth. Mod que ainda não tem versão para a
versão do jogo é pulado, e a tela avisa quais foram.

### Dynamic FPS (`config/dynamic_fps.json`, só se o arquivo não existir)

O padrão do mod é ruim para quem joga com Discord aberto: fora de foco cai para **1 FPS** e o som
para **25%**, e ele baixa bibliotecas nativas da internet para ler a bateria. No Boost:

| Estado | FPS | Som |
| --- | --- | --- |
| Mouse em cima, janela sem foco | 60 | normal |
| Fora de foco (outra janela) | 30 | normal |
| Minimizada | 0 | normal (dá para ouvir a fila do servidor) |
| Parado 5 min (sem teclado/mouse) | 10 | normal |

`download_natives: false` e leitor de bateria desligado. Se o jogador mudar o arquivo, o Boost nunca
sobrescreve.

### Opções do jogo (`options.txt`, só essas chaves; o resto fica)

- `simulationDistance:8`: a distância de renderização continua a mesma; só a simulação (mobs,
  plantas crescendo) fica em 8 chunks. Em singleplayer é o ganho de CPU mais visível.
- `biomeBlendRadius:1`: a transição de cor de grama/água entre biomas fica mais curta (3×3 em vez
  de 5×5). Quase invisível; os chunks montam bem mais rápido.

## Forge 1.8.9

- EntityCulling (versão Forge da 1.8.9), **só sem o Ligeirinho**: o mod do Ligeirinho já tem culling de
  entidades e de baús/placas, e os dois juntos fariam o mesmo trabalho duas vezes. Com o Ligeirinho, o Boost
  não instala mod nenhum e só ajusta o jogo e o Java (a tela explica).
- `useVbo:true`: a geometria dos chunks fica na placa de vídeo. Imagem igual.
- O resto do desempenho da 1.8.9 vem do próprio Ligeirinho Client (C6 no plano do mod).

Outras versões Forge (1.7.10, 1.12.2) e Vanilla ainda não têm Boost; a tela não mostra o cartão.

## Modpacks

- **Mod repetido:** o Boost lê o id de dentro de cada jar ligado (`fabric.mod.json` ou `mcmod.info`). O que o
  modpack já trouxe (por exemplo, o Sodium de um `.mrpack`, que fica fora do índice do launcher) não é
  instalado de novo, nem religado, porque dois iguais fecham o jogo.
- **Incompatíveis:** com OptiFabric, VulkanMod ou Canvas ligados o Boost não liga e diz qual mod desligar
  (`INCOMPATIVEIS_FABRIC`).
- **Estado:** guardado em `<instância>/boost-ligeirinho.json`; instâncias antigas sem o arquivo seguem a regra
  de antes (o mod principal instalado e nenhum do Boost desligado).

## Memória (qualquer instância, com ou sem Boost)

`memoria_recomendada`: ¼ da RAM (entre 2 e 4 GB), ou mais para modpacks grandes (2 GB + 40 MB por mod ligado,
até 8 GB), sem nunca passar da metade da RAM do PC. Ex.: PC de 16 GB → 4 GB sem mods, ~6 GB com 100 mods,
8 GB com 150.

## Java (com o Boost ligado, qualquer loader)

Validadas no Java 8 (`jre-legacy`, 1.8.9) e no Java 25 (`java-runtime-epsilon`, 26.x):

```
-Xms<memória>M                    memória inicial = máxima (só em PC com 8 GB ou mais)
-XX:+UseG1GC                       coletor G1
-XX:+ParallelRefProcEnabled        processa referências em paralelo
-XX:MaxGCPauseMillis=50            meta de pausa curta (menos travadinhas)
-XX:+UnlockExperimentalVMOptions   libera as duas de baixo
-XX:G1NewSizePercent=20            geração nova maior: o jogo cria muito objeto de vida curta
-XX:G1ReservePercent=20            reserva contra pico de alocação (evita coleta completa)
-XX:G1HeapRegionSize=8M            regiões maiores, menos objetos "gigantes"
-XX:+PerfDisableSharedMem          não escreve estatísticas em disco (evita travadas de I/O)
-XX:+DisableExplicitGC             ignora System.gc() chamado por mods
```

## O que ficou de fora e por quê

| Mod/ajuste | Motivo |
| --- | --- |
| MoreCulling | Muda o visual das folhas e de blocos transparentes |
| C2ME | Ainda alpha; já deu corrupção de mundo |
| ModernFix | Sem versão para 26.3 quando foi avaliado |
| Krypton | Mexe na rede; ganho pequeno no cliente e histórico de incompatibilidade |
| FPS Reducer (1.8.9) | Mostra HUD própria e pergunta no chat |
| PolyPatcher (1.8.9) | Puxa o OneConfig inteiro |
| Phosphor (1.8.9) | Alpha |
| FoamFix "anarchy" | Quebra mods |
| Mudar distância de renderização, partículas, nuvens, sombras | Mexe no visual: decisão do jogador, não do Boost |
| Flags Aikar completas / ZGC | Feitas para servidor ou dependem da versão do Java; o conjunto acima é o que funciona igual no 8 e no 25 |

## Medições

Bancada no repositório do client (`mod/ferramentas/bancada-fabric`, `LEIAME.md`): Fabric 26.3 em 7 cenas,
com e sem o Boost. Em 08/12/2026, a média com Boost ficou acima em todas (de ~1,25× no voo por terreno novo
a ~3,2× no Nether); o 1% low melhorou em todas menos com 200 mobs andando (empate). G1 e ZGC empataram.
