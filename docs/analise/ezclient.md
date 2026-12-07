# Análise: ezclient

Repositório analisado: `referencias/ezclient` (um único commit, `eb0eea9`, autor "1870s", 30/10/2026).
Todos os caminhos abaixo são relativos a essa pasta. Nada foi executado; a análise é só leitura do código.

Comentários e nomes internos do código estão em alemão; README, CONTRIBUTING e SECURITY em inglês.

---

## 1. Visão geral e licença

O ezclient junta três peças num monorepo:

| Parte | Pasta | Papel |
|---|---|---|
| Launcher | `launcher/` | Electron + TypeScript. Instala Minecraft, Java e Fabric, faz login Microsoft, lista servidores, integra Modrinth, mostra cosméticos em 3D e inicia o jogo. |
| Client mod | `mod/` (1.14.4 a 26.3) e `mod-legacy/` (1.8.9 a 1.13.2) | Mod Fabric/Legacy Fabric com HUD, zoom, menu próprio, cosméticos e Discord RPC. |
| Servidor de cosméticos | `backend/` | Cloudflare Worker (D1 + KV) que guarda o que cada jogador veste, recebe capas personalizadas e serve modelos, texturas e notícias. |
| Marca | `branding/` | Logos originais + `resize.ps1` (PowerShell) que gera todos os tamanhos. |

O projeto se declara **self-hosted**: não existe servidor central nem download oficial. Quem usa compila, cria o próprio app Azure e o próprio Worker (`README.md`, "How to use ezclient").

Tamanho: cerca de 6,3 mil linhas Java em `mod/`, 5,6 mil em `mod-legacy/`, launcher com `src/renderer/app.ts` de ~48 KB e núcleo em `src/core/*.ts` (10 arquivos pequenos).

### Licença (MIT, `LICENSE`)

- **Podemos**: copiar, modificar, redistribuir, vender e sublicenciar qualquer parte do código, inclusive em projeto fechado.
- **Obrigação única**: manter o aviso de copyright ("Copyright (c) 2026 ezclient contributors") e o texto da licença MIT em "todas as cópias ou partes substanciais". Na prática: um arquivo `THIRD_PARTY_LICENSES`/`NOTICE` no Ligeirinho com o texto MIT do ezclient, e manter cabeçalho ou menção nos arquivos copiados.
- **Fora da MIT** (`README.md`, seção "License"): nome "ezclient" e logos (`branding/`, imagens de `docs/`, `launcher/assets/`, `mod/src/main/resources/assets/ezclient/textures/gui/`). Não podemos usar; o próprio README pede nome e logo próprios em versões modificadas.
- **Terceiros dentro do repositório**: fonte Inter (SIL OFL 1.1, `launcher/assets/fonts/INTER-LICENSE.txt` e `mod/.../font/inter-license.txt`), que pode ser redistribuída mantendo a licença.
- **Cosméticos** (`backend/models`, `backend/textures`, `backend/thumbnails`): são gerados por script próprio (`backend/tools/generate-cosmetics.mjs`, pixel art procedural) e, portanto, entram na MIT. Exceção prática: os que levam a marca (`ezclient`, `ezclient_gold`, `ez_neon`, `ez_backpack`, `ez_shield`, `ez_wings`, `ez_buddy`) devem ser descartados ou refeitos.
- **IDs embutidos que não são nossos**: o Client ID do app Discord (`mod/src/main/java/eu/ezclient/discord/DiscordPresence.java`, `CLIENT_ID = "1335654397614624888"`) pertence ao app Discord deles; trocar pelo nosso.

---

## 2. Stack e arquitetura

### Tecnologias

- **Launcher**: Electron 45, TypeScript 5.9, esbuild para o renderer, `three` (preview 3D) e `adm-zip` (ler/extrair jars). Sem framework de UI: é **HTML/CSS/TypeScript puro** (`launcher/src/renderer/index.html`, `app.ts`, `styles.css`, um `Dropdown` próprio em `dropdown.ts`). Build: `tsc` + `scripts/build-renderer.mjs` + `electron-builder` (`launcher/package.json`).
- **Mod**: Java, Fabric Loader 0.20.1, Fabric API, Fabric Loom 1.18.4 (`mod/gradle.properties`); mapeamentos oficiais da Mojang (até 1.21.11) e nenhum a partir de 26.1 (versões não ofuscadas, plugin `net.fabricmc.fabric-loom` sem remap) (`mod/build.gradle`).
- **Mod legado**: Java 8, Legacy Fabric (`legacy-looming`), Legacy Yarn build 604 e Legacy Fabric API 1.13.5 (`mod-legacy/build.gradle`, `mod-legacy/versions/*.properties`).
- **Backend**: Cloudflare Worker em JavaScript puro (`backend/src/worker.mjs`), D1 (SQLite), KV, Rate Limiting, cron diário, assets estáticos do Workers (`backend/wrangler.jsonc`).

### Como as peças se conectam

```
Launcher (Electron)
  ├─ main process: src/main/*.ts (janela, contas, settings, jogo) + src/core/*.ts (Node puro: install/launch/Modrinth/ping)
  ├─ preload: src/preload/preload.ts expõe window.ez (contextBridge, ~30 chamadas IPC)
  └─ renderer: src/renderer/*.ts (UI, three.js)

Build do mod  →  launcher/client-mods/<versão>/ezclient-*.jar   (task copyToLauncher em mod*/build.gradle)
Instalador    →  extraResources "client-mods" (launcher/package.json)
Ao jogar      →  jar copiado para instances/<versão>/mods (core/instances.ts, syncOwnMod)
Launcher → mod:   -Dezclient.api=<url> e -Dezclient.session=<token>  (main/game.ts)
Launcher ↔ backend: HTTPS (main/cosmetics.ts)
Mod ↔ backend:    HTTPS com java.net.http (mod/.../cosmetics/CosmeticsManager.java)
```

- O launcher só lista as versões para as quais existe jar em `client-mods/` (`renderer/app.ts`, `supportedVersions()`; `core/instances.ts`, `ezclientVersions()`). Não há como jogar vanilla puro pela UI.
- Não há atualização automática: o jar do mod viaja dentro do instalador e não existe `electron-updater`. Nova versão do mod ou do launcher exige reinstalar.
- O renderer roda com `sandbox: true`, `contextIsolation: true`, `nodeIntegration: false` e CSP restritiva (`launcher/src/main/main.ts`, `index.html`). Requisições a servidores externos (modelos 3D, por exemplo) passam pelo main process.

### Suporte a sistemas operacionais

Hoje o projeto é **na prática só Windows**:

| Ponto | Arquivo | Situação |
|---|---|---|
| Empacotamento | `launcher/package.json` (`electron-builder --win`, alvo `nsis`, `icon.ico`) | Só gera `.exe`. |
| Scripts de build/execução | `build-mod.bat`, `start-launcher.bat`, `start-backend.bat` | Só Windows; `build-mod.bat` baixa o JDK 25 **de Windows** da Adoptium. |
| Marca | `branding/resize.ps1` | PowerShell. |
| Discord RPC legado | `mod-legacy/.../discord/DiscordIpc.java` | Lança "nur unter Windows" fora do Windows (named pipe). |
| Cifra de tokens | `launcher/src/main/store.ts` (`safeStorage`) | No Linux sem keyring (libsecret/kwallet) cai para `plain:` (base64, sem cifra). |
| Testes | `scripts/test-launch.cjs` usa `APPDATA` com fallback `~/.config` | Funciona, mas só foi pensado para Windows. |

O que já é multiplataforma no código:

- `core/rules.ts` resolve `os.name`/`arch` das regras da Mojang para windows/osx/linux.
- `core/java.ts` baixa o runtime Java oficial da Mojang com chaves `linux`, `mac-os`, `mac-os-arm64`, `windows-*`, aplica `chmod 755` fora do Windows e conhece o caminho `jre.bundle/Contents/Home/bin/java` do macOS.
- `core/launch.ts` usa `path.delimiter` no classpath.
- `mod/.../discord/DiscordIpc.java` já procura o socket Unix (`XDG_RUNTIME_DIR`, `TMPDIR`, `/tmp`).
- `mod/.../ui/FilePicker.java` usa diálogos nativos (SDL em versões novas, TinyFileDialogs ou AWT nas antigas).

O que faltaria para Linux/macOS:

1. Alvos `linux` (AppImage/deb/rpm/tar.gz) e `mac` (dmg, assinatura e notarização) no `electron-builder`, com ícones `.png`/`.icns`.
2. Reescrever `.bat`/`.ps1` como scripts portáveis (Node ou shell) e baixar o JDK de build conforme o SO.
3. Discord IPC via socket Unix também no `mod-legacy` (Java 8 não tem `UnixDomainSocketAddress`; precisaria de biblioteca ou JNI, ou simplesmente não oferecer RPC no legado fora do Windows).
4. Tratar Linux sem keyring: avisar o usuário ou usar um cofre próprio em vez de gravar o token em base64.
5. `core/java.ts`, `platformKey()`: em Linux ARM64 devolve `linux` (x64) por engano. Em macOS Apple Silicon, versões que exigem Java 8 (1.8.9 a 1.13.2) dependem de existir `jre-legacy` para `mac-os-arm64` no índice da Mojang e de natives LWJGL 2 para ARM; o código não trata esse caso (fallback para x64/Rosetta ou Java de terceiros).
6. `core/versions.ts`, `withDefaultJvmArgs()`: para versões antigas só acrescenta o argumento de heap dump do Windows; não há nada específico para macOS. Precisa ser testado em cada SO.
7. Testes reais nas três plataformas: nada indica que tenham sido feitos.

---

## 3. Launcher: como funciona de verdade

### 3.1 Login Microsoft

Arquivos: `launcher/src/core/microsoft.ts`, `launcher/src/main/accounts.ts`, `launcher/src/main/constants.ts`.

Fluxo:

1. **Authorization Code + PKCE** contra `login.microsoftonline.com/consumers/oauth2/v2.0/authorize`, escopo `XboxLive.signin offline_access`, `redirect_uri = https://login.microsoftonline.com/common/oauth2/nativeclient`, `prompt=select_account`, com `state` verificado.
2. Abre um `BrowserWindow` modal com sessão efêmera (`session.fromPartition('ms-login-<timestamp>')`, sandbox) e captura o `code` pelos eventos `will-redirect`/`will-navigate`/`did-navigate` quando a URL começa com o redirect.
3. Troca o code por tokens em `/oauth2/v2.0/token` (cliente público, sem secret).
4. Xbox Live (`user.auth.xboxlive.com/user/authenticate`, `RpsTicket: d=<token>`) → XSTS (`xsts.auth.xboxlive.com`, relying party `rp://api.minecraftservices.com/`) com mensagens próprias para os códigos XErr 2148916233/35/36/37/38 → `api.minecraftservices.com/authentication/login_with_xbox` → `/minecraft/profile`. O `xuid` é lido do payload JWT do token Minecraft.
5. Erros traduzidos: 403 em `login_with_xbox` vira "Mojang has not approved the ezclient Azure app yet"; 404 em `/profile` vira "não possui Minecraft".
6. Armazenamento em `%APPDATA%/.ezclient/accounts.json`: refresh token da Microsoft e access token do Minecraft cifrados com `safeStorage` (`enc:`), ou `plain:` em base64 se não houver cifra disponível (`main/store.ts`).
7. Renovação: se faltar menos de 5 min para expirar, usa o refresh token e refaz toda a cadeia (`validMinecraftToken`).

**Client ID próprio**: `MS_CLIENT_ID` vem de `process.env.EZCLIENT_MS_CLIENT_ID` e o padrão é vazio (`constants.ts`). Sem ele, aparece "Microsoft sign-in is not set up yet".

**Aprovação da Mojang**: o README (Tutorial 1) documenta o processo:
- registrar o app no Azure ("Personal Microsoft accounts only", plataforma "Public client/native", "Allow public client flows = Yes"; o nome não pode conter Minecraft/Mojang/Microsoft/Xbox);
- pedir liberação no formulário `https://aka.ms/mce-reviewappid` com Client ID, Tenant ID, e-mail e descrição. O README traz um texto pronto e avisa que a análise leva uma semana ou mais. Enquanto o app não for aprovado, `login_with_xbox` responde 403.

**Contas offline**: só no modo desenvolvimento (`DEV_MODE = !app.isPackaged`); o instalador final aceita apenas contas Microsoft.

### 3.2 Versões, assets, libraries e natives

Arquivos: `launcher/src/core/versions.ts`, `install.ts`, `http.ts`, `rules.ts`.

- Manifesto `piston-meta.mojang.com/mc/game/version_manifest_v2.json`, filtrado por `type === 'release'` e lançamento a partir de 02/09/2014 (`OLDEST_RELEASE`).
- Para descobrir o loader de cada versão, cruza com as versões estáveis de `meta.fabricmc.net/v2` e `meta.legacyfabric.net/v2`.
- Perfil do loader: escolhe o loader estável mais recente e baixa `/versions/loader/<mc>/<loader>/profile/json`. `mergeProfile()` junta com o JSON vanilla; as bibliotecas do loader têm prioridade (a chave é grupo:artefato[:classifier]).
- **Cache offline**: todo JSON baixado é gravado em disco e usado se a rede falhar (`cachedJson`, `getVanillaJson`, `getLoaderProfile`).
- Downloads: 16 em paralelo, 3 tentativas com backoff (sem repetir erros 4xx), verificação SHA-1 em streaming, escrita em `.part` com rename atômico. Arquivos existentes são pulados se o tamanho bater, sem recalcular o hash (`http.ts`).
- Libraries: resolve `rules`, `natives` com `${arch}` e caminhos Maven; extrai natives com `adm-zip` respeitando `extract.exclude` (`install.ts`).
- Assets: índice em `assets/indexes/<id>.json`, objetos em `resources.download.minecraft.net/<xx>/<hash>`.
- Configuração de log4j (`logging.client`) é baixada e passada como argumento.
- Layout de dados: `%APPDATA%/.ezclient/{versions,libraries,assets,runtime,instances/<versão>}`. Libraries e assets são compartilhados; cada versão tem sua própria instância (mods, mundos, options).

### 3.3 Java

`launcher/src/core/java.ts` + `JAVA_RUNTIMES` em `install.ts`:

- Usa os runtimes oficiais da Mojang (`launchermeta.mojang.com/v1/products/java-runtime/.../all.json`): `jre-legacy` (8), `java-runtime-alpha` (16), `gamma` (17), `delta` (21), `epsilon` (25).
- Lê o `javaVersion` do JSON da versão e sobe de versão se o mod exigir mais. O mínimo vem de `depends.java` no `fabric.mod.json` do jar (`instances.ts`, `ezclientJava`). Por isso 1.14.4 a 1.16.5 rodam com **Java 17** em vez de 8.
- Um marcador `.ezclient-installed` com o SHA-1 do manifesto evita reinstalar. Offline, usa o que já existe.

### 3.4 Fabric e mods automáticos

`launcher/src/core/instances.ts`:

- Pacote instalado automaticamente via Modrinth (`PACK`): Fabric → `fabric-api`, `sodium`, `lithium`, `ferrite-core`, `modmenu`; Legacy Fabric → `legacy-fabric-api`. Verificação no máximo uma vez por hora (`packCheckedAt`).
- O jar do ezclient é copiado de `client-mods/<versão>/` e só é substituído se o SHA-1 mudar.
- `ezclient-index.json` em cada instância registra a origem de cada arquivo (`pack`, `user`, `ezclient`), o título e o ícone.
- Na primeira vez, cria `options.txt` com o idioma do launcher e tutorial desligado (`writeDefaultOptions`). O código de idioma vai em maiúsculas para versões anteriores a 1.11 (`shared/i18n/index.ts`, `minecraftLang`).

### 3.5 Linha de comando

`launcher/src/core/launch.ts`, `buildArguments()`:

- JVM: `-Xmx<mem>M`, `-Xms<min(mem,1024)>M`, `-D` extras (`ezclient.api`, `ezclient.session`), argumentos do JSON expandidos por regras/features e `-Djava.library.path`/`-cp` padrão para versões antigas (`withDefaultJvmArgs`).
- Variáveis preenchidas: `auth_*`, `clientid` (UUID aleatório por instalação, `store.ts`), `user_type` (`msa` ou `legacy`), `version_type = 'ezclient'` (aparece no menu como "Minecraft 26.3/ezclient"), `launcher_name`, resolução e `quickPlayMultiplayer`.
- **Entrar direto num servidor**: Quick Play (`is_quick_play_multiplayer`, 1.20+) ou `--server/--port` nas versões antigas.
- Memória padrão: 1/4 da RAM, entre 2 e 6 GB (`store.ts`).
- Processo filho via `spawn` com `cwd` na instância; stdout/stderr vão para o console do launcher. Em caso de crash, as últimas 60 linhas aparecem. O launcher esconde ou mantém a janela conforme `launcherBehavior` (`main/game.ts`).
- Cria `config/` antes de iniciar (o FerriteCore 1.17 trava sem ela).

### 3.6 Lista de servidores com contagem de jogadores

- `launcher/src/core/serverping.ts`: implementação própria do **Server List Ping** sobre TCP, com protocolo 47 (1.8, aceito por servidores com ViaVersion), resolução de SRV `_minecraft._tcp`, MOTD sem códigos `§`, favicon em data URL e timeout de 5 s.
- `launcher/src/main/servers.ts`: oito servidores "featured" fixos no código (Hypixel, Minemen, PvP Legacy, GommeHD, CubeCraft, Wynncraft, Complex, ManaCube) mais servidores do usuário. Fallback em `api.mcstatus.io` se o ping direto falhar; cache de 60 s. O botão "Join" usa o mesmo `play()` com `joinServer`.

### 3.7 Modrinth (mods, resource packs, shaders)

`launcher/src/core/modrinth.ts`:

- Busca em `api.modrinth.com/v2/search` com facets `project_type`, `versions`, `categories:<loader>`, categoria opcional, ordenação (relevância/downloads/etc.), 20 por página.
- Shaders: filtro `categories:iris`; loaders aceitos `iris`/`optifine`.
- **Checagem Iris**: `shadersSupported()` consulta se existe versão do projeto Iris (`YL57xq9U`) para a versão do jogo e loader. Em caso de erro de rede, assume que sim. A UI mostra um aviso (`renderShaderHint` em `app.ts`). Observação: o código **não instala o Iris automaticamente** junto com um shader; o usuário instala o Iris como mod.
- Dependências obrigatórias resolvidas em largura (`resolveWithDependencies`). Dependências `incompatible` são ignoradas e não há detecção de conflito.
- Instalados: listar, ativar/desativar (sufixo `.disabled`), remover, atualizar trocando a versão anterior do mesmo projeto.

### 3.8 Cosméticos com preview 3D

- `launcher/src/renderer/mcmodel.ts`: reimplementa em three.js o `ModelPart.Cube` do Minecraft (mesma disposição de UV), monta o jogador (skin wide/slim, conversão de skins 64×32 antigas) e a capa, e aplica animações declarativas (`flap`, `spin`, `bob`, `sway`).
- `launcher/src/renderer/preview3d.ts`: `PlayerPreview` com seis slots (cape, hat, face, back, wings, pet), câmera virada para trás nos slots de costas e `renderThumbnail()` para gerar miniaturas (`scripts/thumbnails.cjs`, `renderer/thumbs.ts`).
- A skin vem do `sessionserver.mojang.com/session/minecraft/profile/<uuid>`; sem conta, usa a skin Steve extraída do jar instalado (`main/skin.ts`).
- O fundo animado do launcher é o panorama oficial do menu, tirado dos assets da Mojang (`main/panorama.ts`).
- Fluxo: `GET /api/cosmetics` (catálogo), `GET /api/players?uuids=` (o que eu visto), `PUT /api/me` (vestir) (`main/cosmetics.ts`).

### 3.9 Editor de capa

`launcher/src/renderer/capeart.ts`:

- Aceita qualquer imagem (PNG, JPG, WebP, GIF, BMP, até 15 MB; seleção em `main/main.ts`, `pickImage`).
- Gera a textura no layout 64×32 com fator 8 (512×256): frente, verso, bordas e região da elytra. Modos `fill`/`contain`/`stretch`, cor de fundo automática (média da imagem) ou escolhida, interior como imagem ou cor.
- Detecta capas prontas (64×32, formato OptiFine 46×22 e múltiplos, com o canto superior esquerdo transparente) e as usa sem alteração.
- Envia PNG para `PUT /api/me/cape`. No jogo existe equivalente em `mod/.../cosmetics/CapeArt.java` + `ui/FilePicker.java`, inclusive arrastando o arquivo para a janela.

### 3.10 Notícias

`GET /api/news` no backend (`backend/news.json`, multilíngue, cache de 5 min). Sem servidor, usa a cópia empacotada no build (`scripts/build-renderer.mjs` copia para `assets/news/news.json`; `main/cosmetics.ts`, `bundledNews`). As imagens ficam em `launcher/assets/news/`.

### 3.11 i18n

- Launcher: `launcher/src/shared/i18n/{en,de,fr,es,tr,ru}.ts`, cerca de 230 chaves cada. `en.ts` é o modelo e `Dictionary = Record<keyof en, string>`, então o build falha se faltar chave em outro idioma. Os erros (`LocalizedError`) são traduzidos no main process antes de chegar à UI (`main/main.ts`, `handle`).
- Mod: `mod/lang/translations.mjs` gera `assets/ezclient/lang/*.json` (os valores são arrays na ordem en, de, fr, es, tr, ru). O `mod-legacy` usa `.lang`, convertidos para JSON no build a partir da 1.13 (`mod-legacy/build.gradle`).
- **Não há português.** Para o Ligeirinho, seria preciso acrescentar `pt.ts`/`pt_br`.

### 3.12 Instalador

`electron-builder` com NSIS assistido (`oneClick: false`, permite escolher a pasta), `appId eu.ezclient.launcher`, `client-mods` em `extraResources`. Sem assinatura de código: o README avisa do SmartScreen. Sem auto-update.

---

## 4. Client in-game (`mod/` e `mod-legacy/`)

### 4.1 Funcionalidades

Lista em `mod/src/main/java/eu/ezclient/module/Modules.java` (espelhada em `mod-legacy`):

- **HUD (arrastáveis)**: FPS, CPS, Ping, Coordenadas, Relógio, Endereço do servidor, Memória (`TextModules`), Keystrokes, Armor status, Potion effects, Toggle Sprint (que também mostra o estado), Combo counter, Reach display, Speed (`PvpModules`), Compass, Item counter.
- **Mecânicas**: Zoom (tecla C, nível 1,5x a 20x, roda do mouse, câmera suave, transição suave; `module/mechanic/ZoomModule.java`), Crosshair personalizado, Discord Rich Presence, Cosmetics (mostrar os próprios e os dos outros).
- **Interface**: menu principal próprio (`ui/screen/EzTitleScreen.java` + `mixin/GuiMixin.java`), tela de carregamento própria (`mixin/LoadingOverlayMixin.java`), título da janela, fundo desfocado (`shaders/post/menu_blur.json`, `compat/LegacyBlur.java`), fonte Inter (`assets/ezclient/font`).
- **Menu Right Shift** (`ui/screen/EzMenuScreen.java`) funciona como HUD editor: arrastar com snap de 4 px e guias de alinhamento, clique direito abre as configurações do módulo, cards de mods (`ModsScreen`) e guarda-roupa (`CosmeticsScreen`) com provador e upload de capa.
- Configuração salva em `config/ezclient/modules.json` (Gson). Settings tipados: `BoolSetting`, `SliderSetting`, `ChoiceSetting`, `ColorSetting`.
- Combo e Reach só contam ataques, sem alterar o jogo (`feature/CombatTracker.java`; `mod-legacy/.../ClientPlayerInteractionManagerMixin.java`).
- `DevScreenshots.java`: automação de screenshots para testes (`EZ_SHOTS`).

Não há FPS boost próprio, freelook/perspective, motion blur, chat tweaks, replay, contador de vida de alvo, waypoints, hitbox/hit color, mira com lembrança de inventário, nem perfis de HUD por servidor.

### 4.2 Como cobre 17 versões

**Não usa Stonecutter, Architectury nem o preprocessor do ReplayMod.** Usa um **pré-processador próprio** de cerca de 120 linhas em Groovy (`gradle/preprocessor.gradle`), compartilhado pelos dois projetos:

- Blocos `//#if MC >= 1.20 … //#elseif … //#else … //#endif`. As linhas de versões antigas ficam comentadas com `//$$`, para que o arquivo compile normalmente na versão principal (26.3). O número de linhas é preservado para os erros apontarem a linha certa. Há cerca de 178 diretivas `#if` em `mod/`.
- Renomeações por versão em `versions/<versão>.renames` (palavra inteira ou trecho literal), por exemplo `GuiGraphicsExtractor -> GuiGraphics`, `Identifier -> ResourceLocation`, `KeyMappingHelper -> KeyBindingHelper` (`mod/versions/1.16.5.renames`).
- Propriedades por versão em `versions/<versão>.properties` (Fabric API, Java, mappings).
- Um único projeto Gradle compilado N vezes com `-Pmc=<versão>`, cada uma com `build/<versão>/` próprio. A lista de mixins em `ezclient.mixins.json` é gerada automaticamente, incluindo só as classes que, depois do pré-processamento, ainda contêm `@Mixin(`.
- Diferenças concentradas em classes de compatibilidade: `compat/Mc`, `ui/Draw`, `ui/screen/EzScreen`, `compat/GuiGraphics` (reimplementação do `GuiGraphics` para versões anteriores a 1.20), `compat/PoseStack`, `compat/LegacyEntity`; no legado, `Ez.java` e `Events.java`.
- **Duas árvores de código**: `mod/` (Mojang mappings, Fabric, Java 16 a 25) e `mod-legacy/` (Yarn legado, Legacy Fabric, Java 8). É uma reimplementação paralela com o mesmo visual. Qualquer funcionalidade precisa ser escrita duas vezes.
- Detalhes de build: a fonte "reference" é removida antes da 1.20; Fabric API se chama `fabric` antes da 1.18; arquivos `.lang` passam para minúsculas a partir da 1.11 e viram JSON na 1.13.

### 4.3 Mixins

- `mod/` (11): `AbstractClientPlayerMixin` (capa), `CameraMixin` (FOV do zoom), `CrosshairMixin`, `GuiMixin` (substitui o menu principal), `HudMixin` (só 1.14), `LoadingOverlayMixin`, `MinecraftMixin` (título da janela), `MinecraftAccessor`, `MouseHandlerMixin` (roda no zoom), `PlayerRendererMixin` (camada de cosméticos antes da 1.17), `CreateWorldScreenAccessor` (testes).
- Nas versões novas o projeto prefere a Fabric API: `HudElementRegistry.attachElementBefore(CHAT)` e `replaceElement(CROSSHAIR)` a partir da 1.21.11, `HudRenderCallback` entre 1.15 e 1.21, `LivingEntityRenderLayerRegistrationCallback` a partir da 1.17 (`EzClient.java`).
- `mod-legacy/` (17): eventos de cliente, contagem de CPS em `KeyBindingMixin`, combo/reach, FOV em `GameRendererMixin`, HUD, crosshair, mouse, recursos, título e tela inicial, entre outros. Sem API para 1.13.2, todos os eventos vêm de mixins próprios.

### 4.4 Cosméticos no jogo e como os outros veem as capas

`mod/src/main/java/eu/ezclient/cosmetics/`:

- `CosmeticsManager`: lê `-Dezclient.api` e `-Dezclient.session`. Quando um jogador aparece, o UUID entra numa fila; a cada 1 s o mod faz `GET /api/players?uuids=…` em lote (até 100) e recarrega todos a cada 60 s. Texturas, modelos e miniaturas são baixados sob demanda e transformados em `DynamicTexture`.
- **Capa**: `AbstractClientPlayerMixin` intercepta `getSkin()` (1.20.2+) e devolve um `PlayerSkin` com a textura da capa ezclient. Em versões anteriores, intercepta `getCloakTextureLocation()`. Assim o renderizador vanilla de capa, inclusive a física, cuida do resto.
- **Modelos 3D** (hat/face/back/wings/pet): `CosmeticsLayer` é uma camada de render do jogador presa à cabeça ou ao corpo. `CosmeticModel` constrói `ModelPart`s a partir do JSON do servidor (formato documentado no topo do arquivo) e anima no cliente. Chapéus somem quando há capacete; costas e asas somem com elytra.
- **Visibilidade para os outros**: só quem usa o mod **e** aponta para o **mesmo backend** vê os cosméticos. Não há nada no protocolo do servidor de jogo; cada cliente consulta o backend pelo UUID dos jogadores que está renderizando. Jogadores vanilla ou de outros clients não veem nada.
- O provador do guarda-roupa sobrescreve só a visão local (`PREVIEW`). Vestir de verdade chama `PUT /api/me` com o token de sessão passado pelo launcher.

### 4.5 Fabric e Legacy Fabric

- Fabric Loader 0.20.1 nos dois. `fabric.mod.json` com `depends` `minecraft: ~<versão>`, `java >= N` e `fabric-api` (`mod/src/main/resources/fabric.mod.json`).
- O legado depende da Legacy Fabric API (exceto 1.13.2) e de Java 8 (`mod-legacy/src/main/resources/fabric.mod.json`).

---

## 5. Mods de terceiros

O repositório **não embute** jar de terceiros. Tudo é baixado pelo launcher, das fontes oficiais, em tempo de execução:

| Componente | Origem | Licença (conhecida publicamente) | Onde |
|---|---|---|---|
| Fabric Loader / perfis | `meta.fabricmc.net` | Apache 2.0 | `core/versions.ts` |
| Legacy Fabric Loader / perfis | `meta.legacyfabric.net` | Apache 2.0 | `core/versions.ts` |
| Fabric API | Modrinth (`fabric-api`) | Apache 2.0 | `core/instances.ts` |
| Legacy Fabric API | Modrinth (`legacy-fabric-api`) | Apache 2.0 | `core/instances.ts` |
| Sodium | Modrinth | PolyForm Shield 1.0.0 nas versões recentes (versões antigas LGPL-3.0). Download pelo usuário é permitido; redistribuição tem condições | `core/instances.ts` |
| Lithium | Modrinth | LGPL-3.0 | `core/instances.ts` |
| FerriteCore | Modrinth | MIT | `core/instances.ts` |
| Mod Menu | Modrinth | MIT | `core/instances.ts` |
| Iris (verificação) | Modrinth, projeto `YL57xq9U` | LGPL-3.0 | `core/modrinth.ts` |
| Runtime Java | Mojang (`launchermeta`) | Termos da Mojang/Oracle/Microsoft, baixado diretamente | `core/java.ts` |
| Minecraft, assets, libraries | Mojang | EULA, nunca redistribuído | `core/install.ts` |
| Fonte Inter | No repositório | SIL OFL 1.1 | `launcher/assets/fonts`, `mod/.../font` |
| npm: electron, three, adm-zip, esbuild, typescript, electron-builder | npm | MIT | `launcher/package.json` |
| wrangler | npm | MIT/Apache | `backend/package.json` |
| mcstatus.io | API externa (fallback do ping) | Serviço de terceiros | `main/servers.ts` |

As licenças dos mods vêm do conhecimento público dos projetos, não do repositório. Convém conferir na página de cada um antes de decidir.

Ponto de atenção: baixar do Modrinth no PC do usuário evita o problema de redistribuição (especialmente do Sodium/PolyForm). Embutir esses jars no instalador do Ligeirinho exigiria rever cada licença.

O mod legado não recebe mod de desempenho. Para a 1.8.9 PvP, onde os jogadores costumam querer ganho de FPS, não há equivalente a OptiFine/Sodium.

---

## 6. Backend

Arquivos: `backend/src/worker.mjs`, `backend/wrangler.jsonc`, `backend/migrations/0001_init.sql`, `backend/tools/*.mjs`.

### Papel

Guardar o que cada UUID veste, autenticar sem nunca receber o token Minecraft, receber e servir capas personalizadas, servir catálogo, notícias e arquivos estáticos (modelos, texturas, miniaturas).

### Hospedagem

- Cloudflare Workers, plano gratuito (100 mil requisições/dia segundo o README). D1 (SQLite) para `players`, `sessions` e `challenges`. KV `CAPES` para os PNGs personalizados, indexados por hash. Assets estáticos do Workers (`public/`, gerado por `tools/build-assets.mjs`) com cache de 10 min a 1 h.
- Rate limit por IP: 90/min geral, 20/min na autenticação, 10/min no upload de capa.
- Cron diário (`17 4 * * *`) limpa sessões e challenges expirados.
- Modo de teste local (`EZCLIENT_DEV=1`, porta 8777) aceita o cabeçalho `X-Dev-Uuid`, ou seja, contas offline.

### Endpoints

| Método | Rota | Auth | Função |
|---|---|---|---|
| GET | `/api/cosmetics` | não | Catálogo (id, tipo, raridade, nomes por idioma, caminhos). |
| GET | `/api/news` | não | Notícias (`news.json`). |
| GET | `/api/players?uuids=a,b,…` | não | O que cada UUID veste (até 100 por vez). |
| POST | `/api/auth/challenge` | não | Gera `serverId` aleatório (válido por 2 min, uso único). |
| POST | `/api/auth/session` | não | Recebe `{name, serverId}`, consulta `sessionserver.mojang.com/.../hasJoined` e emite um token de 30 dias (guardado como SHA-256). |
| PUT | `/api/me` | Bearer | Veste ou tira cosméticos por slot (valida contra o catálogo). |
| PUT | `/api/me/cape` | Bearer | Upload de PNG 2:1, de 64×32 a 1024×512, múltiplo de 64, até 1,5 MB. Também equipa a capa. |
| DELETE | `/api/me/cape` | Bearer | Remove a capa personalizada (e apaga do KV se ninguém mais usar). |
| GET | `/textures/capes/custom_<hash>.png` | não | Serve capa personalizada (cache imutável de 7 dias). |
| GET | `/` | não | Status: nome, nº de cosméticos e de jogadores. |

### Autenticação (o ponto mais reaproveitável)

O launcher pede um challenge, chama `sessionserver.mojang.com/session/minecraft/join` com o próprio token e o `serverId` (`core/microsoft.ts`, `joinSession`), e o backend confirma com `hasJoined`. É o mesmo handshake de um servidor Minecraft online-mode. **O token Minecraft nunca chega ao backend.**

### Dados que trafegam

- Do cliente para o backend: nome, `serverId`, slots, PNG da capa, IP (para rate limit) e UUIDs consultados.
- Guardados: UUID, slots, hash da capa, hash do token de sessão. Nenhum e-mail ou dado da Microsoft.
- Do launcher para o mod: URL do backend e token de sessão por `-D` na linha de comando. Em Linux/macOS, isso fica visível em `ps` para outros usuários da máquina, assim como o access token do Minecraft, que todo launcher passa por argumento.

### Moderação

Não há fila nem filtro automático: qualquer imagem enviada aparece na hora para todos. A remoção é manual, via `npm run capes` e `npm run capes -- remove <arquivo>` (`backend/tools/capes.mjs`).

---

## 7. Avaliação

### Pontos fortes

1. **Código limpo, pequeno e bem comentado**, sem dependências pesadas. O núcleo do launcher (`launcher/src/core/`) é Node puro, sem Electron, e pode ser copiado quase direto.
2. **Login Microsoft correto e moderno** (PKCE, cliente público, erros XSTS tratados, janela com sessão efêmera, tokens cifrados) e documentação clara do processo de aprovação da Mojang.
3. **Autenticação no backend via `join/hasJoined`**: elegante e segura, nunca recebe o token.
4. **Instalação robusta**: SHA-1, retry, `.part`, cache offline dos JSONs, Java oficial da Mojang por versão, merge de perfil Fabric/Legacy Fabric.
5. **Ping de servidor próprio** com SRV e fallback; Quick Play / `--server` para entrar direto.
6. **Cosméticos orientados a dados**: modelo JSON + textura, renderizados igualmente no launcher (three.js) e no jogo (`ModelPart`). Item novo não exige atualizar o mod.
7. **Cobertura de 1.8.9 a 26.3** com um pré-processador simples e legível. A arquitetura de compatibilidade (`compat/Mc`, `Draw`, `EzScreen`) é um bom molde.
8. **Editor de capa** completo, com detecção de template e formato OptiFine.
9. **Segurança razoável no Electron**: sandbox, contextIsolation, CSP, IPC enxuto.
10. **i18n tipada**: faltar chave quebra o build.

### Pontos fracos

1. **Só Windows** na prática (empacotamento, scripts, Discord legado, cifra de tokens no Linux). Ver seção 2.
2. **Sem auto-update** do launcher nem do mod.
3. **Duas bases Java paralelas** (`mod/` e `mod-legacy/`): tudo é escrito duas vezes.
4. **Funcionalidades modestas** para um client PvP: 20 módulos simples, sem perfis de HUD, sem freelook, sem FPS boost no 1.8.9, sem anticheat, sem amigos/chat ou social.
5. **UI em DOM puro** num `app.ts` de ~48 KB. Funciona, mas escala mal quando as telas crescem.
6. **Moderação de capas manual** e upload aberto a qualquer conta autenticada.
7. **Lista de servidores e escolha de mods fixas no código**, sem configuração remota.
8. **Sem português**, sem nenhum teste automatizado (há só scripts de screenshot), repositório com um único commit e autor pseudônimo: manutenção futura incerta.
9. Pequenos bugs ou lacunas: `platformKey()` em Linux ARM64; Java 8 em Mac ARM; arquivos existentes validados só por tamanho; Modrinth sem tratar `incompatible`; sem verificação de espaço em disco.

### O que vale reaproveitar no Ligeirinho

| Prioridade | O quê | De onde |
|---|---|---|
| Alta | Núcleo de instalação e launch (manifesto, merge de perfil, libraries/natives/assets, rules, Java da Mojang, argumentos, Quick Play) | `launcher/src/core/{versions,install,java,launch,rules,http}.ts` |
| Alta | Login Microsoft completo + texto do formulário da Mojang | `launcher/src/core/microsoft.ts`, `launcher/src/main/accounts.ts`, README (Tutorial 1) |
| Alta | Handshake `join/hasJoined` para autenticar no nosso backend | `core/microsoft.ts` (`joinSession`), `main/cosmetics.ts`, `backend/src/worker.mjs` |
| Alta | Server List Ping + fallback mcstatus | `launcher/src/core/serverping.ts`, `main/servers.ts` |
| Média | Integração Modrinth (busca, dependências, verificação do Iris, ativar/desativar) | `launcher/src/core/modrinth.ts`, `core/instances.ts` |
| Média | Formato de cosmético JSON + render three.js + `CosmeticModel` + injeção de capa via mixin em `getSkin` | `renderer/mcmodel.ts`, `renderer/preview3d.ts`, `mod/.../cosmetics/*` |
| Média | Editor de capa | `renderer/capeart.ts`, `mod/.../cosmetics/CapeArt.java` |
| Média | Pré-processador Gradle e organização das classes de compatibilidade (ou avaliar Stonecutter, mais mantido pela comunidade) | `gradle/preprocessor.gradle`, `mod/versions/`, `mod/.../compat/` |
| Média | HUD editor com snap/guias e sistema `Module`/`Setting` | `mod/.../ui/screen/EzMenuScreen.java`, `mod/.../module/` |
| Baixa | Backend Cloudflare como MVP de cosméticos | `backend/` |
| Baixa | i18n tipada | `launcher/src/shared/i18n/` |

O que **não** copiar: nome, logos, texturas com a marca "ez", ID do app Discord, lista de servidores (que precisa ser a nossa) e scripts `.bat`/`.ps1`.

### Riscos

1. **Aprovação da Mojang** para o app Azure é obrigatória e demorada. Começar cedo, com nome sem "Minecraft" e conta Microsoft dedicada.
2. **Multiplataforma não testada**: Linux e macOS precisam de trabalho e testes reais (natives, Java 8 em ARM, assinatura e notarização no macOS, keyring no Linux).
3. **Manutenção de 17 versões** com duas bases de código é cara. Para o Ligeirinho, convém escolher menos versões no começo (por exemplo 1.8.9 + 1.21.x + última).
4. **Conteúdo gerado por usuários** (capas) exige moderação. Responsabilidade legal e risco de imagens impróprias.
5. **Atribuição MIT**: lembrar de incluir o aviso ao copiar.
6. **Servidores (Hypixel etc.)**: os módulos são "fair play", mas Reach display, CPS e Toggle Sprint costumam ser tolerados, não oficialmente aprovados. Manter a política de "nada de vantagem".
7. **Licenças de mods de terceiros** se um dia o Ligeirinho decidir embutir jars em vez de baixá-los (Sodium com PolyForm Shield).
8. **Projeto jovem e de autor desconhecido**: não depender dele como upstream, tratá-lo como referência e fazer fork pontual do que for útil.
9. Tokens por argumento de linha de comando (`-Dezclient.session`) ficam visíveis em `ps`. Para o Ligeirinho, considerar passar por arquivo temporário com permissão 600 ou por variável de ambiente.
