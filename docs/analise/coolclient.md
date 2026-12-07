# Análise: Cool Client (referência para o Ligeirinho Launcher)

Repositório analisado: `referencias/coolclient` (GitHub `XonistReal/coolclient`), versão `0.1.7-beta`
(`gradle.properties`). Só leitura; nada foi compilado nem executado. Todos os caminhos abaixo são
relativos a `referencias/coolclient/`.

---

## 1. Visão geral e licença

**O que é.** Um client PvP no estilo Lunar, distribuído como **um mod Fabric por versão**:
Minecraft **1.8.9** (Legacy Fabric, PvP clássico) e **1.21.4** (Fabric, crystal PvP). Inclui
102 módulos (contando os específicos de versão), editor de HUD por arrastar e soltar, cosméticos
animados, main menu próprio, 10 temas, 8 fundos animados e 9 skyboxes, tudo com a UI desenhada por
shaders. Tem também um launcher próprio (Java + LWJGL) e um servidor de cosméticos (Node, zero
dependências).

- Tamanho: ~31,7 mil linhas Java (core ~20 mil), ~1,4 mil linhas JS no servidor, ~750 linhas GLSL.
- Histórico git: **um único commit** ("Cool Client 0.1.7-beta: about 40 new mods"), então não dá
  para estudar a evolução nem a autoria do código.
- Status (`PLAN.md`, seção 4): fases 0–3 (core + duas plataformas) prontas; launcher funcional,
  mas ainda não publicado (aguarda assinatura de código no Windows).
- Filosofia declarada (`PLAN.md`, topo): só recursos visuais, informativos ou de conveniência;
  nada de reach, aim assist, ESP, autoclick ou truques de pacote.

**Licença: GPL-3.0-only** (`LICENSE`, `fabric.mod.json` com `"license": "GPL-3.0-only"`).
O que isso implica para o Ligeirinho:

| Situação | Consequência |
|---|---|
| **Copiar código** (mesmo trechos, adaptado, traduzido, shaders GLSL, o JSON parser, o `app.js`) | O Ligeirinho inteiro que for distribuído junto com esse código vira obra derivada: tem de ser GPL-3.0, com código-fonte disponível para quem recebe o binário, avisos de copyright mantidos (`Copyright (C) 2026 XonistReal and Cool Client contributors`) e sem restrições extras (ex.: proibir engenharia reversa). Vale para o mod e para o launcher (o launcher compila `core` dentro dele). |
| **Servidor** (`server/`) | GPL (não AGPL): rodar uma cópia modificada como serviço **não** obriga a publicar o código, desde que não se distribua o servidor. Mesmo assim, copiar o `app.js` para dentro de um projeto que será distribuído contamina. |
| **Se inspirar** (arquitetura, ideias, fluxo de dados, nomes de endpoints, divisão core/platform, modelo de monetização, design dos shaders reescritos do zero) | Livre. Ideias e arquitetura não são protegidas por direito autoral. A regra prática: escrever do zero sem copiar e colar, sem traduzir linha a linha. |
| **Marca** (`TRADEMARKS.md`) | Nome "Cool Client" e logo não são cobertos pela GPL. Um fork precisa de outro nome/logo e não pode apontar para a API/loja oficiais. |

Decisão a tomar: se o Ligeirinho aceitar ser GPL-3.0 (como o próprio Cool Client argumenta em
`MONETIZATION.md`, seção "Licensing"), dá para reaproveitar código diretamente. Se quiser manter
código fechado, só inspiração (estilo "clean room").

---

## 2. Arquitetura

### 2.1 Core compartilhado + camada `platform`

```
core/                  Java 8 puro, zero imports do Minecraft (dev.coolclient.core)
platform/v1_8_9/       Legacy Fabric + Mixin (yarn legado), Java 8
platform/v1_21_4/      Fabric + Mixin (mapeamentos oficiais da Mojang), Java 21
launcher/              Java 21 + LWJGL 3 (reaproveita a UI do core)
server/                Node 20 / Cloudflare Workers
```

- `core` não é um jar separado: os fontes e recursos do core são **compilados dentro** de cada jar
  de versão e do launcher (`build.gradle` raiz define `coreSrc`/`coreRes`; cada
  `platform/*/build.gradle` e `launcher/build.gradle` faz `sourceSets.main.java.srcDir(rootProject.coreSrc)`).
  O `core/build.gradle` compila com `options.release = 8` e só tem JUnit para testes, o que garante
  que nada de Java 9+ ou do Minecraft vaze para o core.
- Contratos que cada versão implementa ficam em `core/src/main/java/dev/coolclient/core/api/`:
  `Platform` (versão, diretório, abrir tela, chat, clipboard, `joinSession`), `GameState` (estado do
  jogador/mundo), `GuiRenderer`, `Gpu` (shaders), `Textures`, `Input`, `ItemRef`, `ModelRenderer`
  (pose stack + quads, usado pelos cosméticos 3D), `WorldDraw`, `WorldEntity`, `LivingInfo` etc.
- Implementações por versão: `platform/v1_8_9/src/main/java/dev/coolclient/v1_8_9/` (`Platform189`,
  `GameState189`, `Renderer189`, `Gpu189`, `ModelRenderer189`, `Input189` + `KeyMap` que traduz
  teclas LWJGL2 para códigos GLFW) e o equivalente `...v1_21_4/` (`Platform21`, `Gpu21`,
  `ChamsBuffers`, `CosmeticsLayer`...).
- **Gate por capacidade**: `core/.../api/Feature.java` lista capacidades que mudam entre versões
  (`OLD_ANIMATIONS`, `MOUSE_DELAY_FIX`, `BORDERLESS`, `TOTEMS`, `SHIELDS`, `COOLDOWNS`,
  `END_CRYSTALS`, `ELYTRA`, `ATTACK_COOLDOWN`, `SHULKER_BOXES`, `MOTION_BLUR`...). Cada módulo
  declara o que precisa no construtor e o `ModuleManager` só registra se `Platform.supports()`
  aceitar (`Platform189.java:32`, `Platform21.java:31`).
- Barramento de eventos próprio (`core/.../event/EventBus.java`, `Events.java`): mixins disparam
  eventos (tick, render, ataque, chat, totem pop...) e os módulos escutam.
- Configuração: JSON próprio sem Gson (`core/.../json/Json.java`) para não depender da versão do
  Gson de cada Minecraft; perfis em `.minecraft/coolclient/profiles/<nome>.json`
  (`core/.../config/ConfigManager.java`).
- Fontes: atlas de glifos rasterizado em tempo de execução com `java.awt` a partir de fontes do
  sistema (`core/.../font/Fonts.java`: Segoe UI → Inter → Roboto → Helvetica Neue → Arial →
  SansSerif). Nenhuma fonte embutida.
- Adicionar uma versão nova (1.21.11, 26.x) = criar outro `platform/` (`PLAN.md`, seção 2).

### 2.2 Build Gradle

- Projeto multi-módulo (`settings.gradle`): `core`, `platform:v1_8_9`, `platform:v1_21_4`, `launcher`.
- Plugins: `net.fabricmc.fabric-loom-remap` e `legacy-looming` (Legacy Fabric), `loom_version=1.16-SNAPSHOT`,
  `loader_version=0.18.3`, `legacy_yarn_build=604` (`gradle.properties`).
- 1.8.9: `mappings legacy.yarn(...)`, `release = 8`; 1.21.4: `mappings loom.officialMojangMappings()`,
  `release = 21`. **Sem Fabric API** nos dois jars (tudo é mixin); `-PwithFabricApi` só adiciona no
  dev run para testar compatibilidade (`platform/v1_21_4/build.gradle`).
- Tarefas úteis: `runClient` com `-Pselftest` (tour automático que tira screenshots,
  `core/.../SelfTest.java`, `SelfTestReel.java`), `-Preel` (grava clipes promocionais), e
  **`prodClient`**, que roda o jar remapeado em um jogo com mapeamento intermediary, igual a uma
  instalação real (`platform/*/build.gradle`). Para 1.8.9 há um truque de repositório Ivy para
  apontar `net.fabricmc:intermediary` para o intermediary da Legacy Fabric.
- Launcher: plugin `application`, LWJGL 3.3.6 com natives para Windows/macOS/Linux (x64 e arm64),
  embute os dois jars do client em `bundled-mods/` e tem `packageWindows` via `jpackage` com JRE
  enxuta (`launcher/build.gradle`).
- CI (`.github/workflows/ci.yml`): testes do servidor, build da imagem Docker, `./gradlew build`.

### 2.3 Mixins

- `platform/v1_8_9/src/main/resources/coolclient.mixins.json`: 34 mixins (compatibilityLevel JAVA_8).
- `platform/v1_21_4/src/main/resources/coolclient.mixins.json`: 49 mixins (JAVA_21).
- `"injectors": {"defaultRequire": 1}`: se um injetor não achar o alvo, o jogo falha na hora
  (bom para pegar quebra de mapeamento cedo).
- Os mixins são finos: leem configuração dos módulos e disparam eventos. Exemplos: `HeldItemRendererMixin`
  (1.8.9, animações 1.7 e hand chams), `SkyRendererMixin` (1.21.4, cancela `renderSkyDisc`,
  `renderSunMoonAndStars` etc. para a skybox), `PlayerRendererMixin`/`EntityRendererMixin` (badges no
  nametag), `ClientPacketListenerMixin` (totem pops), `FramerateLimitTrackerMixin` (Smart FPS).
- `PLAN.md` (seção 6) diz que cada alvo é verificado com `javap` contra o jar remapeado e depois
  pelo `runClient`/`prodClient`.

---

## 3. Módulos do client

Registro completo em `core/src/main/java/dev/coolclient/core/modules/Modules.java` (103 chamadas
`register`, sendo uma o módulo fixo "Client"). Categorias em `core/.../module/Category.java`:
HUD, Combat, Visual, Mechanic, Utility, Performance, Client.
Legenda: **[8]** só 1.8.9, **[21]** só 1.21.4; sem marca = ambas. Resultado: 95 módulos na 1.8.9 e
99 na 1.21.4.

### 3.1 HUD (35) — `core/.../modules/hud/`
Todos são `HudElement` (âncora + offset + escala, arrastáveis, com fundo, cor/chroma, sombra, fonte
e opção de vidro "Blur Behind").

| Módulo | O que faz |
|---|---|
| FPS | Quadros por segundo. |
| CPS | Cliques por segundo (esquerdo/direito/combinado). |
| Keystrokes | WASD, botões do mouse com CPS e espaço, com animação ao pressionar. |
| Ping | Latência ao servidor. |
| Coordinates | XYZ, direção, bioma, conversão para coordenadas do Nether. |
| Direction | Faixa de bússola rolando com o rumo. |
| Armor Status | Armadura e item na mão com durabilidade (valor, %, barra). |
| Potion Effects | Efeitos ativos com tempo restante, piscando no fim. |
| Clock | Hora real (12/24 h). |
| Memory | Uso do heap Java. |
| Server Address | Servidor conectado. |
| Reach Display | Distância do último golpe. |
| Combo Counter | Golpes seguidos sem levar de volta. |
| Speed | Velocidade em blocos/s. |
| Saturation | Saturação oculta da fome. |
| Item Counter | Flechas, poções, pérolas, maçãs (mais totens, cristais, obsidiana etc. na 1.21). |
| Totem Counter [21] | Totens restantes. |
| Cooldowns [21] | Barras de cooldown de itens (pérola, chorus, escudo, mace...). |
| Pack Display | Resource pack ativo. |
| Session Time | Tempo de sessão. |
| Day Counter | Dia do jogo. |
| Stopwatch | Cronômetro por tecla. |
| Custom Text | Texto livre com códigos de cor `&`. |
| CPS Graph | Gráfico ao vivo dos cliques. |
| Durability Alerts | Aviso antes do equipamento quebrar. |
| Target HUD | Vida e distância do alvo em combate. |
| TPS | Ticks por segundo do servidor (estimado). |
| System Info | CPU, RAM e placa de vídeo. |
| Mouse Strokes | Direção do movimento do mouse. |
| Paperdoll | Modelo do jogador no HUD (como o do Bedrock). |
| Block Info | Nome e ícone do bloco na mira. |
| Pickup Log | Lista itens coletados/perdidos por alguns segundos. |
| Held Item Info | Encantamentos e durabilidade do item na mão. |
| Horse Stats | Velocidade, pulo e vida do cavalo montado. |
| Auto Hide HUD | Esconde o HUD durante zoom, F3 ou menus (`utility/UtilityTweaks.java`). |

### 3.2 Combat / PvP (12)

| Módulo | O que faz |
|---|---|
| Hit Color | Muda a cor do flash vermelho de dano. |
| Hurt Cam | Reduz/remove o tremor de câmera ao tomar dano. |
| Hitboxes | Estiliza as hitboxes do F3+B. |
| Particles | Mais partículas de golpe (sempre crítico/afiação). |
| 1.7 Animations [8] | Animações clássicas (block-hit, vara, arco, comer, flash de armadura, sneak suave). |
| Mouse Delay Fix [8] | Corrige o bug de atraso do vetor de visão da 1.8. |
| Totem Pop Counter [21] | Conta pops de totem por jogador (chat e nametag), zera na morte. |
| Totem Animation [21] | Encolhe/esconde a animação grande do totem. |
| Low Shield [21] | Escudo mais baixo e menor na tela. |
| Crystal Tweaks [21] | Escala/rotação/quique dos end crystals (só visual). |
| Attack Indicator [21] | Restiliza o indicador de cooldown de ataque. |
| Hit Markers | Marcador na mira ao acertar algo. |

### 3.3 Visual (28)

| Módulo | O que faz |
|---|---|
| Hand Chams | Cor/efeito (tint, flat, glow, wireframe, chroma, alpha) **só na própria mão/item**. |
| View Model | Posição, rotação, escala e velocidade de swing da mão. |
| Block Outline | Cor, espessura, preenchimento e chroma do contorno do bloco. |
| Crosshair | Editor de mira pixel a pixel com presets e gap dinâmico. |
| Nametags | Ajustes de nametag, incluindo o próprio em F5. |
| Item Physics | Itens dropados deitam no chão. |
| Low Fire | Overlay de fogo menor. |
| Motion Blur | Mistura de quadros (via `post.fsh`). |
| Fullbright | Ver no escuro. |
| Skybox | Céus em shader ou imagem própria (ver 3.8). |
| Time Changer | Hora do dia só no cliente. |
| Weather Changer | Clima só no cliente. |
| FOV Changer | Desliga FOV dinâmico (velocidade, sprint, arco). |
| Bobbing | Balanço só na mão ou só na câmera. |
| Glint | Recolore o brilho de encantamento. |
| Fog | Afasta/remove neblina, vê mais longe debaixo d'água. |
| Color Grading | Saturação, contraste, brilho e matiz do mundo. |
| Menu Blur | Desfoca o jogo atrás de inventários e menus. |
| Titles | Encolhe/esconde títulos grandes enviados pelo servidor. |
| Camera | Distância da câmera em 3ª pessoa, F5 sem a vista frontal. |
| Armor Bar | Ícones de armadura coloridos pela peça, pulsando se encantada. |
| UHC Overlay | Ouro, maçãs douradas e cabeças dropadas maiores. |
| 2D Items | Itens dropados sempre virados para a câmera. |
| Chunk Borders | Contorno do chunk atual. |
| TNT Timer | Tempo restante da TNT acesa. |
| Loot Beams | Feixe colorido pela raridade sobre itens dropados. |
| Light Levels | Marca onde mobs podem nascer. |
| Mob Outline | Contorno do mob/jogador sob a mira (só o alvo mirado, como o block outline). |

### 3.4 Mechanic (5)

| Módulo | O que faz |
|---|---|
| Zoom | Zoom segurando tecla (C), com scroll e modo cinematográfico. |
| Freelook | Orbitar a câmera segurando Alt; desligado automaticamente em servidores que proíbem. |
| Toggle Sprint | Sprint/sneak por toggle, com indicador. |
| Snaplook | 3ª pessoa enquanto segura a tecla. |
| Auto Perspective | 3ª pessoa ao planar/montar, volta à 1ª depois. |

### 3.5 Utility (18)

| Módulo | O que faz |
|---|---|
| Auto GG | Manda "gg" no fim da partida (gatilhos Hypixel e genéricos). |
| Text Hotkeys | Mensagens/comandos ligados a teclas. |
| Chat | Timestamps, empilhar spam, histórico maior. |
| Scoreboard | Limpa o placar lateral (esconde números vermelhos etc.). |
| Tab List | Ping numérico na lista de jogadores. |
| Boss Bar | Esconde/escala a boss bar. |
| Nick Hider | Troca o próprio nome no cliente (gravações). |
| Waypoints | Marcadores no mundo com feixe, por servidor. |
| Borderless Window [8] | Tela cheia sem borda. |
| Drop Protection | Exige apertar drop duas vezes para armas, ferramentas e raros. |
| Toast Control | Esconde toasts (conquistas, receitas, dicas). |
| Reconnect | Botão de reconectar e auto-reconnect. |
| Tooltips | Rolar tooltips longos, durabilidade, preview de shulker (1.21). |
| Sounds | Volume por som (chuva, explosões, portais...). |
| Death Info | Diz onde morreu e cria waypoint. |
| World Backups | Zip do mundo single player ao sair. |
| Screenshots | Copia o print para a área de transferência. |
| Log Cleaner | Apaga logs antigos ao iniciar. |

### 3.6 Performance (4) — `core/.../modules/perf/PerformanceModules.java`

| Módulo | O que faz |
|---|---|
| Render Distance | Não renderiza entidades/block entities distantes. |
| Particle Limit | Limita o número de partículas. |
| Smart FPS | Reduz FPS em segundo plano e nos menus. |
| No Texture Animations | Pausa texturas animadas (água, lava, fogo). |

Observação: não há otimização real de renderização (nada no nível de Sodium/OptiFine). O
"perf pack" com Sodium/Lithium citado no `PLAN.md` **não está implementado** no launcher.

### 3.7 Client (1)
`modules/client/ClientSettings.java`: tecla do menu (Right Shift), tema, fundo do menu, vidro e
intensidade do blur, **Shader Rendering** (liga/desliga), cores de destaque, opacidade, fonte da
interface, main menu customizado e layout (Centered/Showcase), layout do mod menu
(Sidebar/Tabs/Compact), snapping do HUD, badges, notificações, **Online Features (padrão: desligado)**,
URL da API e título da janela.

### 3.8 Telas, temas, menus e skyboxes

- **Mod menu**: `core/.../gui/screen/ModMenuScreen.java` (~1000 linhas), com busca, favoritos e
  três layouts. Widgets próprios em `core/.../gui/widget/` (Toggle, Slider, ColorPicker com chroma,
  KeyBinder, GridEditor para a mira, ScrollArea, TextField).
- **HUD editor**: `core/.../gui/screen/HudEditorScreen.java`. Arrastar move, scroll redimensiona,
  botão direito abre configurações, snapping de 4 px com guias (Shift desliga), e um "dock" central
  com atalhos (Mods, Cosmetics, Settings, Reset HUD). Posição salva como uma de 9 âncoras +
  offset (`core/.../hud/HudElement.java`), então sobrevive a troca de resolução/GUI scale.
- **Temas**: `core/.../render/Theme.java` com 10 presets (Aurora, Midnight, Synthwave, Sakura,
  Inferno, Ocean, Terminal, Royal, OLED e o claro Snow). Cada preset define paleta completa + fundo
  animado preferido; toda tela lê `Theme.*`, então um tema novo não exige mudar telas. Página de
  aparência em `AppearancePage.java`. O launcher compartilha o tema.
- **Main menu**: `core/.../gui/screen/MainMenuScreen.java`, dois layouts: Centered e Showcase
  (botões à esquerda e um "spotlight" do drop de cosméticos atual, configurável pelo servidor via
  `featured` em `server/catalog.json`). `WelcomeScreen.java` aparece na primeira execução e explica o
  que as Online Features enviam.
- **Fundos animados**: `core/.../render/gpu/Backgrounds.java` + `shaders/background.fsh` (8:
  Aurora, Nebula, Synthwave, Liquid, Waves, Warp Speed, Lava Lamp, Minimal), seguindo as cores do tema.
- **Skyboxes**: `core/.../modules/visual/Skybox.java`, `render/gpu/SkyRenderer.java`,
  `SkyStyle.java`, `shaders/sky.fsh` (288 linhas). Estilos: Aurora Night, Deep Space, Nebula,
  Sunset, Synthwave, Cotton Candy, Blood Moon, Dynamic (segue o ciclo dia/noite) e Custom Image
  (PNG/JPG equirretangular 2:1 em `.minecraft/coolclient/skyboxes/`). Céu procedural: a direção de
  visão vem da inversa da view-projection; cada estilo tem uma cor de neblina para "Match Fog"
  misturar o terreno distante ao horizonte. O mesmo shader renderiza um preview dentro da GUI
  (`#define PREVIEW`). Na 1.21.4 o mixin cancela as etapas do céu vanilla (`SkyRendererMixin`).

### 3.9 Renderização com shaders (como funciona e se vale para nós)

- **Interface `Gpu`** (`core/.../api/Gpu.java`): cada plataforma só implementa compilar programa,
  setar uniforms, desenhar triângulos, ligar textura, `captureBackdrop()` (copia o frame para uma
  textura com mipmaps, uma vez por frame) e `copyFrame()` (para motion blur). Toda a lógica fica no core.
- **Shaders escritos uma vez** (`core/src/main/resources/assets/coolclient/shaders/`): `Shaders.java`
  gera um cabeçalho que mapeia um dialeto neutro (`ATTRIBUTE`, `VARYING_IN`, `TEX`, `MVP`,
  `FRAG_COLOR`) para **GLSL 120** (contexto legado da 1.8.9) ou **GLSL 150** (core profile da 1.21.4
  e do launcher). Variantes por `#define` (um programa por estilo de fundo/céu), com cache por contexto.
- **`shape.fsh` (uber-shader SDF)**: cada retângulo arredondado, contorno, sombra, glow, círculo,
  anel, arco e painel de vidro é **um único quad** sombreado por campo de distância assinado. Modos
  `FILL/STROKE/SHADOW/GLOW/ARC/GLASS`, raios por canto, gradientes (horizontal, vertical, radial,
  diagonal) e brilho animado. Anti-aliasing com `fwidth()`, então a borda fica com 1 pixel em
  qualquer escala.
- **Vidro fosco**: amostra o backdrop capturado num nível de mip escolhido + dois anéis de taps
  para disfarçar o serrilhado do mip (`backdrop()` em `shape.fsh`). Barato: uma cópia por frame.
- **`post.fsh`**: color grading e mistura de frames (motion blur).
- **Fallback**: se o shader falhar ou o usuário desligar (`Shader Rendering` ou
  `-Dcoolclient.noshaders=true`), `core/.../render/Draw.java` tesselá as formas na CPU
  (`GpuDraw` devolve `false` e `Draw` cai para geometria).

**Vale para o Ligeirinho?** Sim, é a parte mais aproveitável conceitualmente:
1. Um uber-shader SDF resolve 90% da UI moderna (cantos arredondados, sombras, glow, vidro) com
   pouco código e visual nítido em qualquer GUI scale; é muito melhor que texturas 9-slice.
2. A abstração mínima `Gpu` permite reusar a mesma UI no jogo e no launcher (se o launcher for
   OpenGL). Se o nosso launcher for web (Electron/Tauri), a ideia de SDF continua válida, mas o
   reuso de código entre launcher e mod deixa de existir; o equivalente seria CSS
   (`border-radius`, `backdrop-filter`).
3. Riscos: drivers antigos/Intel e macOS (OpenGL obsoleto, 4.1 no máximo) — o fallback CPU é
   obrigatório; compatibilidade com Iris/Sodium na 1.21 (o projeto diz usar pontos de entrada vanilla).

---

## 4. Cosméticos

### 4.1 Tipos e catálogo embutido
Slots (`core/.../cosmetic/CosmeticType.java`, um item por slot): **CAPE, WINGS, HAT, HALO, BANDANA,
AURA**. Raridades COMMON/RARE/EPIC/LEGENDARY/MYTHIC (`Rarity.java`). Catálogo embutido em
`core/.../cosmetic/CosmeticCatalog.java`:
- **Capas** (procedurais, animadas, `cosmetic/cape/CapeStyles.java`): Aurora Borealis, Cool Emblem,
  Galaxy, Inferno, Ocean, Spectrum, Matrix, Synthwave, Void, Sakura, Thunderstorm, Custom Gradient,
  além de Founder (exclusiva), Media/On Air/Premiere (criadores), Owner, e as sazonais Autumn,
  Gobbler, Harvest Moon. Elytra acompanha a capa na 1.21.
- **Asas** (`model/WingsCosmetic.java`): Dragon, Angel, Demon, Butterfly, Energy (batendo, tingíveis).
- **Cabeça** (`model/HeadCosmetics.java`): halos (Golden, Frost, Crimson), Crown, Top Hat, Witch Hat,
  Cat Ears, Demon Horns, Pilgrim Hat, Turkey Hat; bandanas (Red, Shadow, Frost).
- **Auras** (`model/AuraCosmetic.java`): Sparkles, Flame, Snowfall, Hearts, Orbiting Orbs, Falling Leaves.
- **Badges** no nametag e tab list (aqua padrão; estrela dourada para supporter, play vermelho para
  media, coroa roxa para owner).

### 4.2 Formato
- **Embutidos**: gerados em código. Capas são arrays ARGB procedurais reenviados à GPU a cada
  frame de animação, passando pelo pipeline vanilla de capa (física de graça). Modelos 3D são malhas
  (`model/Mesh.java`) desenhadas via `ModelRenderer` (pose stack + quads), idênticas nas duas versões.
- **Remotos (sem atualizar o mod)**, `COSMETICS.md` e `core/.../cosmetic/RemoteCatalog.java`:
  definidos em `server/catalog.json` → `remote`, arquivos em `server/public/cosmetics/`. Três formas:
  1. Capa por imagem (face externa 10:16, frames empilhados com `frames`/`fps`, ou layout vanilla 64×32).
  2. **Modelo Blockbench** "Java Block/Item" + PNG (`model/ModelCosmetic.java`), com cabeça de
     referência `[4,0,4]–[12,8,12]`, corpo `[4,0,6]–[12,12,10]`, e animações opcionais `spin`, `bob`,
     `sway`, `glow`.
  3. Recolor de um design embutido (`kind`: `crown`, `halo`, `dragon`, `sparkle`...).
  Campo `"v"` força redownload. Cliente relê o catálogo a cada 30 min e guarda cópia em disco.
- **Temporadas** (`Season.java`, `seasons`/`seasonal` no catálogo): cosméticos grátis durante a
  temporada; equipar enquanto logado garante posse permanente.
- Loadout do jogador (`Loadout.java`): `{equipped: {SLOT: id}, colors: {id: "#RRGGBB"}, chroma: {id: true}}`.
- Testes de consistência cliente/servidor: `core/src/test/.../CatalogSyncTest.java`,
  `RemoteCatalogTest.java`, `SeasonalCosmeticsTest.java`.

### 4.3 Sincronização entre jogadores (`server/`)
Servidor: `server/app.js` (753 linhas, só APIs web padrão), rodando em Node (`server.js`, JSON em
disco, Docker + Caddy em `docker-compose.yml`/`Caddyfile`) **ou** Cloudflare Workers com um Durable
Object SQLite (`server/worker/worker.js`, `wrangler.toml`). Como a Mojang recusa IPs da Cloudflare,
há um relay Netlify (`server/relay/functions/mojang.mjs`) para `hasJoined` e lookup de nome.

Fluxo (`core/.../net/ApiClient.java`, `cosmetic/CosmeticsManager.java`):
1. **Autenticação sem token Microsoft**: `POST /api/auth/challenge {name, uuid}` → servidor devolve
   `serverId` aleatório → o cliente faz o `joinServer` da Mojang com a própria sessão do jogo
   (`Platform.joinSession`) → `POST /api/auth/verify` → servidor confere em `hasJoined` (o mesmo que
   um servidor de Minecraft faz) e emite um token de sessão de 30 dias. Contas offline só com
   `AURORA_INSECURE=1` (dev).
2. `PUT /api/me/loadout` ao mudar cosméticos (debounce de 750 ms); `sanitizeLoadout` aceita só slots
   conhecidos, ids válidos e cores hex.
3. `POST /api/heartbeat` a cada 60 s enquanto está num mundo (presença "online").
4. `POST /api/players {uuids: [...]}` a cada 2 s para jogadores carregados ainda não buscados (até
   100 por pedido, cache de 5 min por jogador). Resposta: nome, loadout **visível**, flags
   supporter/media/owner, online.
5. Outros: `GET /api/catalog`, `/api/store`, `/api/news`, `/api/me`, `/api/health`,
   `GET /api/players/<uuid>`, `/api/admin/grant|revoke` (token de admin), `/api/webhooks/payment`
   (HMAC-SHA256) e `/api/webhooks/tebex`.

Proteções no servidor: rate limit por IP em memória, corpo máximo de 64 KiB, desafio expira em 2 min,
comparação de assinatura em tempo constante, idempotência de webhooks por `id`.

### 4.4 O que trafega e privacidade (`PRIVACY.md`)
- **Online Features vêm desligadas** (`ClientSettings.onlineFeatures` padrão `false`); a tela de
  boas-vindas pede o consentimento. Desligado = nenhum contato com o servidor do Cool Client.
- Ligado, envia: nome e UUID; a verificação `joinServer` vai à Mojang (o token Microsoft/Minecraft
  **nunca** vai ao servidor do client); cosméticos equipados e cores; heartbeat; **UUIDs dos
  jogadores carregados ao redor** (isso revela ao servidor com quem você está jogando — ponto a
  mencionar na nossa política).
- Servidor guarda: nome, UUID, loadout, entitlements, último online. IP só em memória para rate limit.
- O token de sessão da API fica em texto puro na config do client (`apiToken` em `clientData`).
- Exclusão de dados: por issue ou relatório privado no GitHub.

---

## 5. Launcher (`launcher/`)

- **Stack**: Java 21 + **LWJGL 3.3.6 (GLFW + OpenGL)**, sem Electron (o `PLAN.md` ainda descreve
  Electron na seção 2, mas a fase 4 e o código são Java). A UI é o **mesmo toolkit do core**
  (`launcher/.../gl/GlRenderer.java`, `GlWindow.java`, `LauncherScreen.java`), então o launcher
  tem a mesma aparência dos menus do jogo. Abas: Play, Cosmetics, Settings, Console
  (`LauncherScreen.java:249`). Empacotamento: `jpackage` com JRE enxuta, só Windows (`packageWindows`).
- **Login Microsoft** (`launcher/.../core/Accounts.java`): fluxo **device code** (usuário digita o
  código em microsoft.com/link) → Xbox Live (`user.auth.xboxlive.com`) → XSTS → `login_with_xbox`
  → perfil em `api.minecraftservices.com`. Escopo `XboxLive.signin offline_access`, endpoint
  `consumers`. **Exige que o usuário cadastre o próprio Azure App ID** e peça aprovação à Mojang
  (formulário `aka.ms/mce-reviewappid`), configurado em Settings. Também há contas offline.
- **Download do jogo** (`core/Mojang.java`, `core/Http.java`): manifesto `piston-meta`, bibliotecas,
  assets em `resources.download.minecraft.net` e natives, com verificação **SHA-1** e pool de
  downloads paralelos. Regras de SO/argumentos do JSON da Mojang avaliadas em `Mojang.allowed`.
- **Loader** (`core/Loaders.java`): perfil JSON de `meta.fabricmc.net` (1.21.4) ou
  `meta.legacyfabric.net` (1.8.9), loader fixo 0.18.3, com cache para iniciar offline. Natives do
  LWJGL2 corrigido da Legacy Fabric são baixados **sem hash**.
- **Java** (`core/JavaRuntimes.java`): runtimes oficiais da Mojang (`jre-legacy` = Java 8,
  `java-runtime-delta` = Java 21) pelo índice `launchermeta.mojang.com`, por plataforma
  (windows-x64/arm64/x86, mac-os/mac-os-arm64, linux/linux-i386), com SHA-1 e marcador de instalação completa.
- **Injeção do client** (`core/ModJars.java`, `core/GameLauncher.java`): os jars do mod vão **dentro**
  do launcher (`bundled-mods/`), são copiados para `mods/` e carregados com
  `-Dfabric.addMods=<jar>`; `-Dcoolclient.dataDir` aponta para os dados compartilhados.
- **Onde guarda** (`core/LauncherPaths.java`): Windows `%APPDATA%\.coolclient`; macOS
  `~/Library/Application Support/coolclient`; Linux `~/.coolclient`. Subpastas `versions`,
  `libraries`, `assets`, `runtimes`, `mods`, `logs`, `instances/<versão>`, `natives/<versão>`,
  `coolclient/` (config compartilhada entre versões e launcher), `launcher_settings.json`,
  `launcher_accounts.json`.
- **Contas em texto puro**: `launcher_accounts.json` guarda `accessToken` e `refreshToken` em JSON
  (`Accounts.save()` → `LauncherSettings.writeAtomic`), sem keyring do SO nem criptografia.
- **SO suportados**: código pensa nos três (paths, natives, runtimes), mas **só o Windows é
  empacotado e citado como testado**. No macOS o GLFW exige `-XstartOnFirstThread` para a janela do
  próprio launcher e não há tratamento disso no código (`Main.java`), nem bundle `.app`/assinatura.
- **Falta** (`PLAN.md`, fase 4): preview 3D no locker, lista de servidores com quick-join, perf pack
  (Sodium etc.), **auto-update**.

---

## 6. Documentos de projeto

### PLAN.md
Metas (launcher estilo Lunar, multi-versão com ~80% de código compartilhado, 50+ módulos legítimos,
visual próprio, cosméticos, beta), arquitetura, decisões técnicas, catálogo de módulos com marcação
de versão, fases 0–6 com critérios de aceite, definição de beta, riscos e mitigações (App ID da
Microsoft, mapeamentos legados, regras de servidor, Sodium/Iris, hospedagem) e roadmap pós-beta
(emotes, pets, nova versão 1.21.11/26.x, Discord RPC, amigos/party, navegador de mods, auto-updater,
clipes de replay, editor de tema). Bom modelo de documento para nós.

### MONETIZATION.md — ideias aproveitáveis
- **"Venda o que os outros veem, não o que o client faz."** Qualquer um equipa tudo localmente
  (preview); o servidor só mostra cosmético pago para os outros jogadores se a conta tiver posse
  (`ENFORCE_ENTITLEMENTS=1`). Um client modificado não burla, porque os outros buscam seu loadout no servidor.
- Módulos de gameplay sempre grátis (regras da Mojang: não vender vantagem, não usar marca
  Minecraft na loja, declarar não afiliação).
- Tiers: Free, Supporter, Supporter+, Store (avulso), Exclusive (Founder: primeiros N logins,
  `FOUNDER_LIMIT`), Media (criadores), Owner. Padrão por raridade (`Unlock.forRarity`).
- **Temporadas** grátis com posse permanente ao equipar (gera engajamento e FOMO saudável).
- Bundles para concessões (ex.: boosters do Discord).
- Integração **Tebex** direta (concede em `payment.completed`, revoga em reembolso/chargeback/fim de
  assinatura, idempotente) e **webhook genérico assinado** para qualquer provedor via relay de ~30 linhas.
  Para o Brasil: o mesmo padrão serve para Mercado Pago/Pix via relay.
- `admin.js` para concessões manuais por linha de comando.
- Licença GPL + marca separada: forks precisam ficar abertos e com outro nome; o dinheiro fica com
  quem opera a API oficial e a marca.

### SECURITY.md — confiança e cadeia de build
- **Builds reproduzíveis no sentido de "construídos pela CI"**: todo release sai do workflow
  público `.github/workflows/release.yml` a partir da tag, nunca da máquina de alguém. (Não é build
  bit a bit reprodutível; é build verificável.)
- **SHA256SUMS.txt** anexado a cada release.
- **Provenance assinada**: `actions/attest-build-provenance@v2` (precisa de repositório público);
  qualquer um verifica com `gh attestation verify <arquivo> --repo <dono>/<repo>`.
- Sem ofuscação; o client não baixa nem executa código em tempo de execução.
- Release como rascunho para revisão; checklist: assinar o `.exe` (SignPath OSS ou Azure Trusted
  Signing) para o SmartScreen, escanear no VirusTotal e linkar, nunca subir arquivo feito localmente.
- Relato de vulnerabilidade por GitHub private reporting, resposta em 72 h.
- README tem seção "Is it safe?" voltada a leigo — ótima prática para launcher de Minecraft, onde
  o medo de malware/roubo de conta é grande.

### TRADEMARKS.md
Curto: GPL cobre só o código; nome e logo não. Forks devem trocar nome e logo e não apontar para a
API/loja oficiais. Vale copiarmos a estrutura (texto próprio) caso o Ligeirinho seja aberto.

### PRIVACY.md
Ver 4.4. Modelo bom: tabela "o que é enviado / por quê", opt-in explícito, onde está o código de
rede para verificação.

---

## 7. Mods e dependências de terceiros

**Nenhum mod de terceiros é embutido** nos jars. Nem Fabric API (tudo por mixin). Dependências:

| Componente | Uso | Licença |
|---|---|---|
| Fabric Loader 0.18.3 | runtime (não embutido; baixado pelo launcher) | Apache-2.0 |
| Legacy Fabric (loader/intermediary, LWJGL2 corrigido) | 1.8.9 | Apache-2.0 (projeto Legacy Fabric) |
| SpongePowered Mixin | via loader | MIT |
| Fabric Loom / legacy-looming | build | MIT |
| Yarn legado (mapeamentos 1.8.9) | build | CC0-1.0 |
| Mapeamentos oficiais da Mojang (1.21.4) | build | licença própria da Mojang (uso em desenvolvimento permitido; não redistribuir) |
| LWJGL 3.3.6 | launcher (embutido) | BSD-3-Clause |
| JUnit 4.13.2 | testes | EPL-1.0 |
| Fabric API 0.119.4 | só em dev run com `-PwithFabricApi` | Apache-2.0 |
| wrangler (Cloudflare) | deploy do worker (devDependency) | MIT/Apache-2.0 |
| Node 20 (Docker `node:20-alpine`) | servidor | MIT |
| Fontes | do sistema (Segoe UI, Inter, Roboto...), não embutidas | — |
| Ícones SVG (`core/src/main/resources/assets/coolclient/icons/`) | UI | sem origem declarada (parecem traçados com potrace) |
| JRE da Mojang (Java 8/21) | baixada pelo launcher do servidor da Mojang | termos da Mojang/fornecedor |

Sodium, Lithium, FerriteCore e EntityCulling aparecem no `PLAN.md` como "perf pack opcional", mas
não há código que os baixe.

---

## 8. Avaliação para o Ligeirinho

### Pontos fortes
- **Arquitetura core + platform** limpa e enxuta: 1 core Java 8 sem Minecraft, 2 camadas finas,
  gate por `Feature`. ~80% de código compartilhado é realista.
- **Self-contained**: sem Fabric API, sem Gson, sem libs; jar único por versão. Menos conflito com
  outros mods.
- **UI por SDF** com vidro, temas e fallback CPU; mesma UI no jogo e no launcher.
- **Testes automatizados de verdade** para mod: `SelfTest` (tour com screenshots) e `prodClient`
  (jar de release em ambiente intermediary) — raro em projetos desse tipo.
- **Servidor de cosméticos simples e barato**: zero dependências, roda em Docker ou no plano grátis
  da Cloudflare; autenticação via `joinServer`/`hasJoined` sem tocar no token da conta.
- **Cosméticos remotos** (Blockbench + PNG) sem atualizar o mod; temporadas; catálogo sincronizado
  por teste.
- **Monetização e confiança bem pensadas**: entitlements no servidor, Tebex/webhook, opt-in de rede,
  CI com checksums e provenance, documentação de segurança para leigos.
- **Regras por servidor** (`core/.../net/ServerRules.java`): desliga Freelook no Hypixel
  automaticamente.

### Pontos fracos
- Só duas versões fixas (1.8.9 e 1.21.4); cada nova versão é um port de ~50 mixins.
- Launcher **só empacotado para Windows**; macOS sem `-XstartOnFirstThread`, sem `.app`, sem
  assinatura/notarização; Linux sem AppImage/Flatpak; **sem auto-update**.
- **Login Microsoft exige que cada usuário registre seu próprio Azure App ID** — inviável para
  público leigo. Nós precisamos de um App ID próprio aprovado pela Mojang.
- **Tokens em texto puro** (`launcher_accounts.json`, `apiToken` na config do client).
- Natives da Legacy Fabric baixados sem hash.
- Performance é rasa (sem otimização de renderização; perf pack não implementado). Lunar/Badlion
  competem muito em FPS.
- Fontes dependem do SO (Segoe UI no Windows, outra coisa no Linux/macOS) → visual inconsistente.
- `POST /api/players` envia UUIDs de quem está por perto (privacidade) e ocorre a cada 2 s.
- Servidor guarda tudo em memória + JSON (Node) ou num único Durable Object: não escala muito.
- Histórico de um commit só; documentação parcialmente desatualizada (Electron no `PLAN.md`);
  projeto beta e recente, sem comunidade estabelecida.
- Sem anticheat/handshake com servidores (Lunar tem APIs para servidores ligarem/desligarem mods).

### O que reaproveitar (como ideia ou código, conforme a decisão de licença)
1. **Estrutura Gradle multi-projeto** com `core` compilado em cada jar e `Feature` gating.
2. **Interface `Platform`/`Gpu`/`ModelRenderer`** como fronteira entre lógica e versão.
3. **Uber-shader SDF + vidro via backdrop com mipmaps** e dialeto GLSL 120/150 por cabeçalho.
4. **HUD com âncora de 9 pontos + offset + escala**, snapping com guias, auto-hide.
5. **Catálogo de módulos** como checklist de paridade com Lunar (as tabelas da seção 3).
6. **Autenticação da API via `joinServer`/`hasJoined`** (zero risco de vazar token).
7. **Cosméticos remotos via Blockbench** com versionamento `"v"` e cache em disco.
8. **Modelo de monetização** (visibilidade no servidor, temporadas, Founder, Media, webhook genérico
   assinado → adaptável a Pix/Mercado Pago).
9. **CI de release** com SHA256SUMS + `attest-build-provenance` + release em rascunho + assinatura de
   executável; seção "É seguro?" no README; `PRIVACY.md` em tabela.
10. **`ServerRules`** (lista de bloqueio por domínio) e opt-in de recursos online na primeira tela.
11. Launcher: uso dos runtimes Java da Mojang e dos perfis `meta.fabricmc.net`/`meta.legacyfabric.net`,
    `-Dfabric.addMods` para injetar o client sem mexer na pasta `mods` do usuário.

### O que fazer diferente
- App ID Microsoft próprio, tokens no keyring do SO (Windows Credential Manager, Keychain,
  Secret Service/libsecret).
- Empacotamento e teste real nos três SO (MSI/NSIS assinado, `.dmg` notarizado, AppImage/Flatpak),
  com auto-update assinado.
- Hash em todo download, inclusive natives.
- Fonte embutida com licença livre (ex.: Inter, OFL) para visual igual em todo SO.
- Pacote de performance (Sodium etc.) opcional e com licenças verificadas.
- Lookup de cosméticos com menor frequência/agrupado e política de privacidade explícita sobre os UUIDs.

### Riscos
- **Jurídico/licença**: copiar qualquer trecho torna o Ligeirinho GPL-3.0. Decidir antes de abrir
  qualquer arquivo para "adaptar".
- **Marca**: não usar nome, logo nem nomes de cosméticos-assinatura (Cool Emblem etc.).
- **Mojang/Microsoft**: aprovação do App ID pode demorar; regras de uso proíbem vender vantagem e usar
  a marca Minecraft na loja.
- **Servidores**: Freelook e afins proibidos em alguns servidores; sem um canal de "regras do
  servidor" podemos gerar banimentos.
- **Manutenção**: cada versão nova do Minecraft (principalmente as mudanças de renderização da 1.21.x
  em diante) quebra mixins; o custo de manter várias plataformas é o maior risco técnico.
- **GPU/drivers**: UI 100% shader sem fallback testado vira tela preta em placas antigas e no macOS.
