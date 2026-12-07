# Análise: FrostClient

Repositório analisado: `referencias/FrostClient` (só leitura; nada foi compilado nem executado).
Caminhos abaixo são relativos a essa pasta. Para encurtar, `SRC` = `1.8.9/cloudclient/src/main/java/dev/frostclient`.

> **Achado principal:** o README e o ROADMAP descrevem bem mais do que o código faz. O último (e único) commit do histórico é o merge de um branch `claude/frostclient-minecraft-pvp-yefrh2` (29/08/2026), e boa parte da documentação parece texto gerado por IA. Vários recursos anunciados (config Base64, hitboxes, combo counter, cache de HUD, redução de GC, Discord RPC, cosméticos) **não existem no código**. A seção 6 compara documentação e realidade.

---

## 1. Visão geral, licenças e relação com o CloudClient

### O que é
- Mod **Forge 1.8.9** (`Forge 11.15.1.2318`, mappings MCP `stable_22`) com **Mixin 0.7.11-SNAPSHOT** embutido no jar. É um "client PvP" no estilo Lunar/Badlion, mas distribuído como `.jar` para a pasta `mods/`, sem launcher próprio.
- Publicado no Modrinth como "Frost" (`README.md`, `1.8.9/cloudclient/src/main/resources/mcmod.info`). Versão `1.4.1 [1.8.9]` (`SRC/Frost.java`), ou seja, herdou a numeração do CloudClient.
- O tamanho é modesto: 37 módulos, cerca de 200 arquivos no 1.8.9, nenhum código de rede.
- **Só o 1.8.9 é do FrostClient.** `1.7.10/` e `1.12.2/` são o CloudClient original sem alterações (pacote `dev.cloudmc`, modid `cloudmc`), o que o próprio `README.md` admite ("Not yet ported").

### Relação com o CloudClient
- Fork do CloudClient de **DupliCAT** (`github.com/cloudclientdev/cloudclient`). Quase todos os arquivos ainda têm o cabeçalho `Copyright (c) 2022 DupliCAT / GNU Lesser General Public License v3.0`.
- O rebrand foi mecânico: `dev.cloudmc` virou `dev.frostclient`, `Cloud` virou `Frost` e a pasta de config passou de `.minecraft/cloud/` para `.minecraft/frostclient/`, com migração automática em `SRC/config/ConfigSaver.java#migrateLegacyConfig`.
- Comparando os módulos com o CloudClient 1.7.10, aparecem só no Frost 1.8.9: `AnimationMod`, `AutoGGMod`, `ParticleCullingMod` e `ScreenshotMod`. É possível que o Animation já existisse no CloudClient 1.8.9 upstream; não dá para confirmar porque o histórico git foi achatado em um commit.

### Licenças
- `LICENSE` contém o texto da **GPL-3.0**. `LESSER.LICENSE` contém o texto da **LGPL-3.0**.
- Esse par é o jeito normal de distribuir LGPL-3.0: a LGPLv3 é a GPLv3 mais permissões adicionais, então a própria LGPL manda incluir os dois textos. O projeto se declara **LGPL-3.0** (`README.md` "License", cabeçalhos de 106 arquivos).
- **O que cada uma vale para nós:**
  - **LGPL-3.0** (a maior parte do código, de DupliCAT/Frost): permite usar como *biblioteca separada* em software de qualquer licença, desde que a biblioteca continue substituível e com fonte disponível. **Copiar trechos para dentro do nosso mod** cria uma "versão modificada da Biblioteca". Nesse caso o resultado (ou ao menos esses arquivos) fica sob LGPL-3.0, com aviso de mudanças e fonte disponível.
  - **GPL-3.0** em `SRC/helpers/animation/Easing.java` e `SRC/helpers/animation/Animate.java` (LaVache-FR, cabeçalho "GPL-3.0 license"). Isso é mais forte que a LGPL: incorporar esses arquivos obriga a obra combinada (o mod inteiro) a ser GPL-3.0. Na prática, o próprio jar do Frost é distribuído como obra GPL-3.0 por causa deles, embora o README fale em LGPL.
  - **MIT** em `SRC/helpers/font/GlyphPage.java` e `GlyphPageFontRenderer.java` (superblaubeere27): pode reaproveitar mantendo o aviso de copyright.
  - **Sem licença declarada** em `SRC/feature/mod/impl/MotionblurMod.java`, que só diz "Copyright (c) 2022 Moulberry". Não reaproveitar sem verificar a licença na origem.
  - **Código derivado da Mojang** em `SRC/gui/titlescreen/Panorama.java` ("Copyright (c) 2022 Mojang & slightly edited by DupliCAT", com rótulo LGPL). Relicenciar código da Mojang não é válido. Evitar.
- **Para o Ligeirinho:** o *launcher* é um programa separado e não é afetado pela licença do mod (agregação). A licença só pesa sobre o **mod in-game**. Se o mod do Ligeirinho for open source sob GPL-3.0, dá para aproveitar quase tudo. Se não for GPL, só dá para reescrever com base nas ideias, ou usar os arquivos MIT.

---

## 2. Arquitetura do mod 1.8.9

### Build e bootstrap
- `1.8.9/cloudclient/build.gradle`: ForgeGradle `2.1-SNAPSHOT` e MixinGradle `0.6-SNAPSHOT`, repositórios `jcenter()` e `files.minecraftforge.net/maven`.
  - O **jcenter foi desativado** e essa URL do Forge é antiga, então o build provavelmente não funciona hoje sem ajustes.
  - O wrapper aponta para Gradle 4.4.1 (`gradle/wrapper/gradle-wrapper.properties`).
- O jar embute o Mixin (configuração `embed` + `zipTree`) e declara no manifest `TweakClass: org.spongepowered.asm.launch.MixinTweaker`, `MixinConfigs: mixins.frostclient.json`, `FMLCorePluginContainsFMLMod: true` e `ForceLoadAsMod: true`. É o padrão clássico de mod 1.8.9 com Mixin via tweaker.
- `SRC/Frost.java` é o `@Mod` principal. No `FMLInitializationEvent` ele:
  1. muda o título da janela;
  2. cria e registra no `MinecraftForge.EVENT_BUS` os managers `CpsHelper`, `SettingManager`, `ModManager`, `OptionManager`, `HudEditor`, `FontHelper` e `MessageHelper`;
  3. migra/cria/carrega a config;
  4. inicia as fontes;
  5. registra um *shutdown hook* que salva a config.
- Singleton global `Frost.INSTANCE`, usado em todo o código.

### Estrutura de pacotes (`SRC/`)
| Pacote | Conteúdo |
| --- | --- |
| `config/` | `Config`, `ModConfig`, `ConfigLoader`, `ConfigSaver` (JSON via Gson) |
| `feature/mod/` | `Mod` (base), `ModManager`, `Type` (categorias), `impl/` (36 módulos + `crosshair/`) |
| `feature/setting/` | `Setting` (valor de um módulo), `SettingManager` |
| `feature/option/` | `Option`, `OptionManager` (opções globais do client) |
| `gui/hudeditor/` | `HudEditor` (GuiScreen), `SnapPosition`, `impl/HudMod` (base) e `impl/impl/*Hud` (18 HUDs) |
| `gui/modmenu/` | `ModMenu`, `impl/Panel`, sidebar com controles (`CheckBox`, `Slider`, `ColorPicker`, `ModePicker`, `Keybinding`, `TextBox`, `CellGrid`) |
| `gui/titlescreen/` | `TitleScreen`, `Panorama`, botões |
| `helpers/` | render 2D/3D/GL, fonte TTF (GlyphPage), animação (Easing/Animate/DeltaTime), CPS, scroll, OS, cores |
| `mixins/` | 15 mixins (`resources/mixins.frostclient.json`, `"required": true`) |

### Sistema de módulos
- `SRC/feature/mod/Mod.java`: classe simples com nome, descrição, `Type` e `toggled`. **`onEnable()` registra o próprio objeto no event bus do Forge e `onDisable()` desregistra.** Assim, um módulo desligado não recebe eventos.
- `SRC/feature/mod/ModManager.java`: lista fixa, instanciada no construtor. A busca por nome é linear (`getMod(String)`).
- **As settings ficam fora do módulo**: cada módulo faz `Frost.INSTANCE.settingManager.addSetting(new Setting("Nome", this, ...))` no construtor. A leitura usa `getSettingByModAndName("Mod", "Setting")` (`SRC/feature/setting/SettingManager.java`), que percorre a lista inteira comparando strings. Isso é chamado **várias vezes por frame** nos HUDs e mixins.
- Tipos de `Setting`, definidos pelo construtor (`SRC/feature/setting/Setting.java`): CheckBox, Slider, ModePicker, ColorPicker, CellGrid (a mira desenhada em grade 11×11), Keybinding e TextBox.
- Categorias (`SRC/feature/mod/Type.java`): `All`, `Hud`, `Mechanic`, `Visual`, `Tweaks`.
- Muitos módulos de HUD são só "contêineres de settings". O desenho fica na `*Hud` correspondente em `gui/hudeditor/impl/impl/`, que verifica `modManager.getMod(getName()).isToggled()`. A ligação entre `Mod` e `HudMod` é **pelo nome em string**.

### Eventos
- **Não há event bus próprio.** Usa direto o bus do Forge: `TickEvent.ClientTickEvent/PlayerTickEvent`, `RenderGameOverlayEvent` (Pre/Post/Text), `InputEvent.KeyInputEvent`, `MouseEvent`, `GuiOpenEvent`, `AttackEntityEvent`, `DrawBlockHighlightEvent` e `EntityViewRenderEvent.CameraSetup`.
- Onde o Forge não tem evento, entra um mixin que consulta o estado do módulo diretamente (`if (Frost.INSTANCE.modManager.getMod("X").isToggled())`).
- `SRC/mixins/MinecraftMixin.java` injeta em `runGameLoop` para calcular o *delta time* usado nas animações de UI (`SRC/helpers/animation/DeltaTime.java`).

### Mixins (15)
| Mixin | Alvo | Técnica | Para quê |
| --- | --- | --- | --- |
| `EntityFXMixin` | `EntityFX.renderParticle` | `@Inject HEAD` cancelável | Particle culling |
| `EntityRendererMixin` | `updateCameraAndRender`, `orientCamera`, `hurtCameraEffect`, `getFOVModifier`, `setupCameraTransform` | `@Redirect`/`@Inject` | Freelook, NoHurtCam, Zoom, Minimal View Bobbing |
| `FontRendererMixin` | `renderString`, `getStringWidth` | `@ModifyArg`/`@ModifyVariable` | NickHider (troca o nick em **toda** string renderizada) |
| `GuiIngameMenuMixin` | `initGui`, `actionPerformed` | **2× `@Overwrite`** | Botão "Frost Client" no menu de pausa |
| `GuiInGameMixin` | `renderScoreboard`, `renderBossHealth` | `@Inject` cancelável | Esconde o vanilla para o HUD próprio desenhar |
| `GuiMainMenuMixin` | `GuiMainMenu.initGui` | `@Inject HEAD` | Troca o menu principal pelo `TitleScreen` próprio |
| `GuiScreenMixin` | `drawWorldBackground` | `@Redirect` | Gui Tweaks (não escurecer fundo) |
| `GuiUtilsMixin` (Forge) | `drawHoveringText` | `@Inject` com locals | ScrollTooltips |
| `InventoryPlayerMixin` | `changeCurrentItem` | `@Inject` | Bloqueia a roda do mouse na hotbar durante o Zoom |
| `ItemRendererMixin` | `renderItemInFirstPerson`, `doBlockTransformations`, `renderItem`, `renderFireInFirstPerson` | **`@Overwrite`** + `@Inject`/`@Redirect` | Animações 1.7, Fire Height |
| `ModelBipedMixin` | `setRotationAngles` | **`@Overwrite`** | Pose de bloqueio 1.7 em 3ª pessoa |
| `RendererLivingEntityMixin` | `canRenderName`, `setBrightness` | `@Redirect`/`@Inject` | NameTag, Hit Color |
| `RenderMixin` | `renderLivingLabel` | **`@Overwrite`** | NameTag (opacidade, tamanho, cor) |
| `WorldMixin` | `getCelestialAngle` | `@Redirect` | TimeChanger |

São **6 `@Overwrite`** em 4 arquivos, nenhum mixin com `priority` e nenhum `try/catch`, o que contradiz as "regras" do ROADMAP.

### Config
- Um único arquivo `.minecraft/frostclient/config.json` (`SRC/helpers/OSHelper.java#getFrostDirectory`), serializado com Gson a partir de `Config` → `ModConfig[]` (nome, toggled, settings, posição x/y, escala) + `Option[]` + darkMode/snapping.
- **O carregamento é posicional** (`SRC/config/ConfigLoader.java`): o i-ésimo item do JSON vai para o i-ésimo mod de `ModManager.getMods()`, e o mesmo vale para as settings. Reordenar ou adicionar módulos corrompe configs antigas.
- Salva só no shutdown hook (`Frost.java`). Se o jogo crashar, as mudanças da sessão se perdem.

### HUD editor
- `SRC/gui/hudeditor/HudEditor.java` é um `GuiScreen` aberto pela tecla da opção "ModMenu Keybinding" (padrão **Right Shift**) ou pelo botão "Frost Client" do menu de pausa.
- Funcionalidades: fundo escurecido + shader `blur.json`, arrastar HUDs, **scroll do mouse para redimensionar** (0,5× a 2×), limitação às bordas da tela, **snapping** de 5 px entre HUDs com linha-guia (`SnapPosition`), e botões para tema claro/escuro e grade on/off. O botão central "Open Mods" abre o `ModMenu`.
- Cada `HudMod` (`SRC/gui/hudeditor/impl/HudMod.java`) se registra no event bus no construtor e desenha em `RenderGameOverlayEvent` (há 34 assinaturas desse evento nas HUDs). Também desenha um preview dentro do editor (`renderMod`).
- A maioria das HUDs tem dois modos: "Modern" (retângulo arredondado + fonte TTF) e "Legacy" (fonte vanilla).
- **Não existe config Base64 nem compartilhamento de layout.** `grep -ri base64` no código não retorna nada. Isso está apenas no README e no ROADMAP §7.

### Mod menu
- `SRC/gui/modmenu/ModMenu.java` + `impl/Panel.java`: painel com sidebar animada (aba de mods e aba de opções), abas de categoria (`Type.values()`) e **busca por texto** (`impl/sidebar/TextBox.java`). A grade de botões tem **4 colunas** (`Panel#initButtons`, `buttonCounter % 4`); o ROADMAP fala em 3.
- Clicar num card alterna o módulo, com animação de cor. A engrenagem abre `impl/sidebar/mods/impl/Settings.java`, que mostra os controles de cada `Setting`.
- A aba "Options" (`impl/sidebar/options/`) lista as `Option` globais de `SRC/feature/option/OptionManager.java`: fonte (qualquer fonte instalada no sistema, via AWT), cor de destaque, Minimal View Bobbing, Fire Height, desativar title screen, cantos arredondados e a tecla do menu.
- Fontes: `GlyphPageFontRenderer` rasteriza a fonte do sistema em atlas de glifos (tamanhos 15/20/30/40, `SRC/helpers/font/FontHelper.java`).
- Title screen próprio com panorama (`SRC/gui/titlescreen/`), injetado de forma meio gambiarra: `GuiMainMenu.initGui` chama `displayGuiScreen(new TitleScreen())`.

---

## 3. Lista completa de módulos (37, de `SRC/feature/mod/ModManager.java`)

Legenda da coluna "Hypixel": **OK** = cosmético/informativo, aceito em clients populares; **Cinza** = tolerado na prática, mas discutível; **Risco** = historicamente restrito ou capaz de dar vantagem.

### Hud (Type.Hud)
| Módulo | O que faz | PvP? | Hypixel |
| --- | --- | --- | --- |
| FPS | Mostra o FPS | não | OK |
| Keystrokes | WASD + botões do mouse, opção de CPS embutido | sim | OK |
| Armor Status | Armadura e durabilidade na tela | sim | OK |
| Coordinates | XYZ + bioma | não | OK (o F3 já mostra) |
| Server Address | IP do servidor | não | OK |
| Ping | Latência | sim | OK |
| CPS | Cliques/s esquerdo (e direito, opcional); janela de 1 s em `SRC/helpers/CpsHelper.java` | sim | OK |
| Potion Status | Efeitos ativos + tempo | sim | OK |
| Speed Indicator | Blocos por segundo | não | OK |
| BlockInfo | Bloco sob a mira | não | OK |
| ReachDisplay | Distância olho→ponto de impacto no último hit (`ReachdisplayHud#onAttack`) | **sim** | **Cinza**: só informa, mas fica no limite; Lunar e Badlion têm algo parecido |
| Day Counter | Dia do mundo | não | OK |
| Crosshair | Mira desenhada em grade 11×11 de pixels, com cor (`impl/crosshair/`) | sim | OK |
| Direction | Direção cardeal | não | OK |

Observação: `Time` (relógio real) está como `Type.Visual`, mas é uma HUD.

### Mechanic
| Módulo | O que faz | PvP? | Hypixel |
| --- | --- | --- | --- |
| ToggleSprint | Alterna o sprint (força `keyBindSprint` todo tick) + HUD | sim | OK |
| ToggleSneak | Alterna o sneak (exceto em containers) + HUD | sim | OK |
| Snaplook | 3ª pessoa enquanto segura a tecla (F) | sim | OK |
| Freelook | Câmera 360° sem girar o jogador (tecla R; mixin em `EntityRendererMixin`) | **sim** | **Risco**: o Hypixel pediu aos clients que desativassem Freelook no servidor. Lunar e Badlion obedecem a sinal do servidor; o Frost **não tem esse mecanismo** |
| Zoom | Zoom com animação e scroll (C) | sim | OK (equivale ao zoom do OptiFine) |
| AutoGG | Na tela de morte envia "gg" e/ou dá **respawn automático** | não | Cinza: AutoGG é aceito; respawn automático é automação simples |

### Visual
| Módulo | O que faz | PvP? | Hypixel |
| --- | --- | --- | --- |
| Fullbright | Força o gamma (sobrescreve todo tick) | sim | Cinza: comum e aceito, mas dá visão no escuro |
| Animation | Animações 1.7 (bloqueio, comer/beber, arco, vara); swing só local | sim | OK: puramente visual, não envia pacote |
| Motionblur | Blur entre frames com framebuffers (código de Moulberry) | não | OK |
| ReachDisplay | (ver Hud) | | |
| NoHurtCam | Remove o tremor de câmera ao tomar dano | **sim** | OK: padrão em todos os clients |
| ParticleMultiplier | Gera N partículas de crítico/encantamento por hit | sim | OK (cosmético; **piora** o FPS) |
| NickHider | Troca o seu nick em todo texto renderizado | não | OK |
| Hit Color | Cor e alfa do overlay de dano (`setBrightness`) | sim | OK |
| TimeChanger | Hora do mundo só visual (offset/velocidade) | não | OK |
| ParticleCulling | Não desenha partículas fora de um ângulo da visão | não | OK |
| Time | Relógio do sistema na HUD | não | OK |

### Tweaks
| Módulo | O que faz | PvP? | Hypixel |
| --- | --- | --- | --- |
| Gui Tweaks | Blur e "não escurecer" fundo de GUIs | não | OK |
| BlockOverlay | Contorno/preenchimento customizado do bloco mirado | não | OK |
| ScrollTooltips | Tooltips longas roláveis | não | OK |
| Scoreboard | Scoreboard próprio (fundo, remover números vermelhos), posicionável | não | OK |
| Bossbar | Bossbar posicionável | não | OK |
| NameTag | Nametag própria em 3ª pessoa, opacidade, tamanho, altura, cor, opção de esconder nametags de jogadores | não | OK |
| Screenshot | F4 copia a tela para o clipboard | não | OK |

Opções globais com efeito no jogo: **Minimal View Bobbing** e **Fire Height** (abaixa o fogo em 1ª pessoa; Lunar tem o equivalente "Low Fire").

### Hitboxes e o que não existe
- **Não há módulo de hitboxes**, nem "Combo Counter", "Item Counters", "Chat Enhancer", "Chunk Animator" ou "Discord RPC", apesar do README ("CPS counter, combo counter, reach display, hitboxes, and more") e do ROADMAP §5. `grep -ri "hitbox\|combo\|discord"` não acha nada no código.
- Nada no código atual é cheat em sentido estrito: não há reach, velocity, autoclicker nem ESP.
- Os pontos sensíveis são três:
  1. **Freelook**, sem kill-switch remoto;
  2. **ReachDisplay**, informativo;
  3. **Fullbright**.
- Se for implementar hitbox no Ligeirinho, ela é equivalente ao F3+B vanilla e costuma ser aceita como cosmética (cor/espessura). Estender o tamanho da caixa ou mostrar a caixa de alcance seria vantagem.

---

## 4. Otimizações de FPS (o que existe de verdade)

1. **Particle culling** (`SRC/mixins/EntityFXMixin.java` + `SRC/helpers/render/Helper3D.java#isOutsideView`).
   - Funcionamento: no início de `EntityFX.renderParticle`, calcula o ângulo entre o vetor de visão e o vetor olho→partícula (`acos` do produto escalar). Se passar do limite (setting "Cull Angle", padrão 70°, máx. 150°), cancela o desenho. Partículas a menos de 2 blocos sempre são desenhadas.
   - Limitações: o módulo é opcional e vem desligado (como todos). Cria **2 objetos `Vec3` por partícula por frame** e faz `acos` por partícula, o que gera pressão de GC (o contrário do que o README promete). Também não é *frustum culling* de verdade, só um cone angular.
2. **Font renderer com atlas de glifos** (`SRC/helpers/font/GlyphPage*.java`): rasteriza a fonte TTF uma vez em textura e depois desenha quads. É eficiente para fontes customizadas, mas é infraestrutura de UI, não otimização do jogo.
3. **Remoção de efeitos** (efeito colateral, não otimização): Scoreboard/Bossbar trocam o vanilla pelo próprio; Minimal View Bobbing.

**Não existem**, apesar do ROADMAP §3: cache de strings da HUD, otimização de render de entidades, troca de `new BlockPos` por instâncias reutilizáveis e throttling de texturas animadas. A categoria "Performance" do menu de opções só contém "Rounded Corners" (`OptionManager.java`).

**Contrapontos de desempenho no próprio código:**
- busca linear por string em `getSettingByModAndName` várias vezes por frame em cada HUD e mixin;
- `Fullbright` sobrescreve o gamma todo tick;
- `ParticleMultiplier` multiplica partículas;
- `Motionblur` faz dois blits de tela cheia por frame.

---

## 5. `gui/`, `Cloud.java`, `index.html` e os `.jar`

- **`gui/` (raiz):** cópia solta do pacote `gui` do **CloudClient 1.8.9 antes do rebrand** (pacote `dev.cloudmc.gui`). Comparando com `SRC/gui` após trocar `frostclient→cloudmc` e `Frost→Cloud`, sobram só 4 arquivos com diferenças, todas de marca (logo `cloudlogo.png` vs `frostlogo.png`, texto "Cloud" vs "Frost Client" em `HudEditor`, `Panel`, `Panorama` e `TitleScreen`). Não pertence a nenhum build. É resto do fork, sem valor próprio.
- **`Cloud.java` (raiz):** a classe `@Mod` original do CloudClient 1.8.9 (`modid = "cloudmc"`), idêntica a `Frost.java` exceto pelo nome e pela migração de config. Também é resto.
- **`index.html` + `styles.css`:** página estática "Coming Soon..." com contagem regressiva para 1º/09/**2023** e flocos de neve animados, sem nenhum recurso externo além de classes `fa` não carregadas. É publicada pelo workflow `.github/workflows/static.yml` (GitHub Pages do repositório inteiro). `styles.css` é um template genérico não usado. Inofensivos.
- **Os 3 `.jar`** são `1.7.10/`, `1.8.9/` e `1.12.2/cloudclient/gradle/wrapper/gradle-wrapper.jar`, todos **Gradle Wrapper**.
  - `unzip -l` mostra só `org/gradle/wrapper/*`, `org/gradle/cli/*`, `META-INF/MANIFEST.MF`, `build-receipt.properties` e `gradle-*-classpath.properties`, sem classes de outros pacotes.
  - Manifest: `Implementation-Title: Gradle`, versões **2.5** (1.8.9 e 1.12.2, mesmo SHA-256 `718d7b25…bb7e`) e **2.0** (1.7.10, SHA-256 `80a33ca1…661f`).
  - Não são dependências do mod nem algo suspeito pelo conteúdo listado. Ainda assim, antes de qualquer uso, valide os SHA-256 contra os checksums oficiais do Gradle. Wrapper commitado é um vetor clássico de supply chain.

---

## 6. ROADMAP.md: resumo e confronto com o código

**Visão declarada:** client PvP "definitivo" open source, sem telemetria nem bloat, rodando como `.jar` Forge sem launcher proprietário, concorrendo com Lunar e Badlion.

**Seções:**
1. Filosofia: LGPL, zero telemetria, startup leve.
   - Telemetria: **confirmado**, não há nenhum código de rede (`grep http|socket|url` vazio).
2. UI: grade de 3 colunas, bordas verde `#00E676`/vermelha `#FF1744`, abas All/Combat/Movement/Render/Status/QoL.
   - Real: 4 colunas, abas All/Hud/Mechanic/Visual/Tweaks, sem essas cores.
3. "Boosted Frames": frustum culling de partículas, cache de HUD, culling de entidades, redução de GC, throttling de texturas.
   - Real: **só o culling de partículas (angular)**.
4. **Padrões de compatibilidade com outros mods** (a parte mais útil do documento, como diretriz):
   1. proibir `@Overwrite` e preferir `@Inject` em HEAD/RETURN/opcode específico;
   2. definir `priority` (999/1001) em todos os mixins para não brigar com OptiFine e ReplayMod;
   3. kill-switch por módulo, envolvendo cada caminho injetado em `if (config.isModuleEnabled(...))`;
   4. `try/catch` em hooks não críticos dentro de dispatchers de eventos.
   - Real: 6 `@Overwrite`, nenhuma prioridade, nenhum try/catch. Os kill-switches existem só em parte: os mixins checam o toggle do módulo, mas o código injetado continua presente e os `@Overwrite` substituem o método mesmo com o módulo desligado.
5. Biblioteca de módulos: Combat/Movement/Visuals/Status/QoL, incluindo hitbox, combo, item counters, chunk animator, chat enhancer e Discord RPC. Cerca de metade não existe (ver §3).
6. Cosméticos/capas: API REST (Express/FastAPI) + OAuth Microsoft para provar posse da UUID + mixin em `getLocationCape`, com schema JSON de manifesto. **Nada implementado.**
7. Perfis Base64: JSON em `config/frostclient/profiles/default.json` comprimido e codificado.
   - Real: não existe, e o caminho real da config é outro (`.minecraft/frostclient/config.json`).
8. CI: YAML de exemplo. O real (`.github/workflows/build.yml`) compila as 3 versões em matriz com JDK 8 no branch `develop`.
9. Fases: (1) aperfeiçoar 1.8.9, (2) API de cosméticos, (3) portar para Fabric 1.19+ com Sodium/Iris.

**Conclusão:** trate o ROADMAP como lista de desejos, não como descrição do projeto. A §4 serve como checklist de boas práticas para o nosso mod.

---

## 7. Código e bibliotecas de terceiros

| Componente | Onde | Licença |
| --- | --- | --- |
| CloudClient (DupliCAT) | quase todo `SRC/` | LGPL-3.0 |
| Font renderer (superblaubeere27) | `SRC/helpers/font/GlyphPage.java`, `GlyphPageFontRenderer.java` | MIT (cabeçalho completo) |
| Easing/Animate (LaVache-FR) | `SRC/helpers/animation/Easing.java`, `Animate.java` | **GPL-3.0** |
| MotionBlur (Moulberry) | `SRC/feature/mod/impl/MotionblurMod.java` | não declarada no arquivo; verificar na origem |
| Panorama (Mojang, editado) | `SRC/gui/titlescreen/Panorama.java` | código Mojang, rotulado LGPL (indevido) |
| SpongePowered Mixin 0.7.11-SNAPSHOT | embutido no jar (`build.gradle`) | MIT |
| Minecraft Forge 11.15.1.2318 | dependência de runtime | LGPL-2.1 |
| ForgeGradle 2.1 / MixinGradle 0.6 / Gradle Wrapper | build | LGPL-2.1 / MIT / Apache-2.0 |
| MCP mappings `stable_22` | build | licença MCP (restrições sobre redistribuir mappings, não o mod compilado) |
| Gson, LWJGL 2, AWT | vêm com Minecraft/Java | Apache-2.0 / BSD |
| Shader `shaders/post/blur.json` | asset do próprio Minecraft | Mojang |
| Ícones e panorama em `resources/assets/frostclient/` | origem não declarada | desconhecida: não reaproveitar |

---

## 8. Avaliação para o Ligeirinho

### Pontos fortes
- Código **pequeno e legível**, ótimo como mapa de "onde mexer" no 1.8.9. Os alvos de mixin estão em §2 (Freelook em `EntityRenderer.updateCameraAndRender`/`orientCamera`, Zoom em `getFOVModifier`, NoHurtCam em `hurtCameraEffect`, Hit Color em `RendererLivingEntity.setBrightness`, TimeChanger em `World.getCelestialAngle`, NickHider em `FontRenderer`).
- HUD editor completo e simples: arrastar, escalar com scroll, snapping com guias, dois estilos.
- Mod menu com busca, categorias e um conjunto bom de controles (color picker HSV, keybind, grid de mira, mode picker).
- Sem telemetria e sem rede.
- Implementações compactas e úteis de: animações 1.7 (`AnimationMod` + `ItemRendererMixin` + `ModelBipedMixin`), motion blur por framebuffer, screenshot para clipboard, scroll de tooltip.

### Pontos fracos
- Documentação enganosa (README e ROADMAP prometem o que não existe).
- Config **posicional por índice**, salva só no shutdown e sem versão de schema.
- Settings buscadas por string a cada frame; ligação Mod↔HudMod por nome; singleton global para tudo.
- 6 `@Overwrite` em métodos de render muito disputados (`ItemRenderer.renderItemInFirstPerson`, `ModelBiped.setRotationAngles`, `Render.renderLivingLabel`, `GuiIngameMenu`), com alto risco de conflito com OptiFine, Patcher, mods de cosméticos/emotes e mods de nametag.
- Mixin embutido 0.7.11-SNAPSHOT: o problema clássico de 1.8.9, em que vence a versão de Mixin que carregar primeiro entre os mods.
- `"required": true` no config de mixins: qualquer falha de injeção derruba o jogo.
- Build com tooling morto (jcenter, ForgeGradle 2.1).
- 1.7.10 e 1.12.2 são só cópias do CloudClient, sem manutenção.
- Sem protocolo de "mods desabilitados pelo servidor".
- Mistura de licenças (LGPL + GPL + sem licença + código Mojang).

### O que reaproveitar (ideias e, se a licença permitir, código)
1. **Modelo de dados de módulo/setting/HUD** como referência de UX, reescrito com: settings como campos tipados dentro do módulo, config por **chave (nome)** com versão de schema, salvamento ao fechar o menu e também em intervalo.
2. **Lista de módulos** como checklist do MVP: os 37 cobrem o básico de um client PvP 1.8.9. Faltam (e o ROADMAP aponta bem): combo counter, item counters, chat tweaks, Discord RPC, perfis compartilháveis em Base64 (dá para fazer de verdade, serializando o JSON da config de HUD com gzip+Base64).
3. **Mapa de pontos de injeção** de §2 para o 1.8.9, que vale em Forge e em Legacy Fabric porque o código do Minecraft é o mesmo; só muda o mapeamento (MCP/SRG vs Yarn/intermediary).
4. **Font renderer de superblaubeere27** (MIT): pode ser usado com atribuição.
5. **Diretrizes da §4 do ROADMAP**, que o próprio Frost não segue: sem `@Overwrite`, prioridades explícitas, kill-switch real (não aplicar o mixin ou retornar cedo) e `required: false` para mixins não essenciais.

### Forge 1.8.9 vs Legacy Fabric (implicações)
- **O Frost só ajuda diretamente a quem for de Forge 1.8.9.** A estrutura (`@Mod`, eventos do Forge como `RenderGameOverlayEvent`, `GuiOpenEvent`, `AttackEntityEvent`, `DrawBlockHighlightEvent`, MixinTweaker no manifest) depende do Forge.
- **Forge 1.8.9:** compatível com o ecossistema que os jogadores de 1.8.9 usam (OptiFine, Patcher, mods de SkyBlock). O custo é tooling velho; se for por aqui, usar um toolchain moderno mantido pela comunidade em vez de ForgeGradle 2.1 + jcenter. O launcher do Ligeirinho controla os argumentos de lançamento e pode injetar o tweaker do Mixin sem depender do manifest.
- **Legacy Fabric 1.8.9:** Mixin moderno, Loom e um único modelo de código para 1.8.9 e versões modernas (Fabric), o que casa com a fase 3 do próprio Frost (portar para Fabric). Em troca, perde-se a compatibilidade com mods Forge e o OptiFine, cujo suporte em 1.8.9 no Legacy Fabric precisa ser verificado. Seria preciso ter otimizações próprias ou de terceiros.
- **Sugestão:** arquitetura em núcleo independente de loader (módulos, settings, HUD, config, UI) + camada fina de adaptação por loader (eventos → bus próprio; mixins por plataforma). O Frost mostra o que vai na camada de adaptação 1.8.9: os 15 mixins e os ~10 eventos do Forge listados em §2.

### Riscos
- **Licença:** copiar código do Frost para o mod do Ligeirinho o torna LGPL-3.0 (e GPL-3.0 se incluir Easing/Animate). Não usar `Panorama.java`, `MotionblurMod.java` (até verificar) nem os assets.
- **Anticheat e servidores:** Freelook sem kill-switch remoto já foi motivo de pedido do Hypixel aos clients. O Ligeirinho deve ter, desde o início, um mecanismo para o servidor (ou uma lista mantida por nós) desativar módulos por servidor. Também deve evitar qualquer coisa que altere hitbox, alcance, input automático (autoclicker, auto-respawn configurável é borderline) ou que revele informação oculta.
- **Compatibilidade:** os `@Overwrite` do Frost conflitam com OptiFine/Patcher. Repetir o padrão gera crash reports difíceis de diagnosticar.
- **Confiabilidade da referência:** como a documentação foi inflada, qualquer afirmação do README/ROADMAP precisa ser conferida no código antes de virar requisito.
- **Supply chain:** validar os `gradle-wrapper.jar` por checksum antes de qualquer build. Pelo `unzip -l`, nada indica algo malicioso.
