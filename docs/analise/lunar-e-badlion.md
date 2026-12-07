# Análise de concorrentes: Lunar Client e Badlion Client

Pesquisa feita em 07/12/2026 para o Ligeirinho Launcher (launcher de Minecraft Java para Linux, Windows e macOS, com client PvP próprio).

## Como ler este documento

- Fontes oficiais vêm primeiro (sites, changelogs, docs de desenvolvedor, termos). Fóruns, Trustpilot e sites terceiros aparecem como complemento e estão marcados.
- **[não confirmado]** indica algo que não consegui verificar numa fonte confiável. Não é para ser tratado como fato.
- Vários sites não puderam ser lidos diretamente na pesquisa: badlion.net (bloqueio 403), minecraft.net (sem resposta), suporte da Hypixel (403) e o artigo de ajuda da Mojang sobre o acesso à API (403). Nesses casos usei o trecho indexado pelo buscador ou cópias de terceiros, e isso está indicado. **Vale reler as fontes oficiais antes de qualquer decisão jurídica.**
- **Contexto importante:** desde **11/03/2025** o Badlion pertence à Moonsworth, dona do Lunar. A Moonsworth comprou o Badlion da ESL FACEIT Group. Hoje os dois são produtos da mesma empresa, abertos pelo mesmo launcher ([anúncio da Lunar](https://lunarclient.com/news/lunar-client-acquires-badlion-client), [próximos passos](https://lunarclient.com/news/badlion-acquisition-next-steps), [XboxEra](https://xboxera.com/2025/03/12/minecraft-ugc-platform-lunar-client-to-acquire-badlion-from-esl-faceit-group)). Na prática, a comparação é entre duas marcas do mesmo dono.

---

## 1. Lunar Client

### 1.1 Launcher

| Item | O que foi encontrado | Fonte |
|---|---|---|
| Sistemas operacionais | Windows, macOS e Linux. No Linux também há pacote no Flathub. | [FAQ](https://lunarclient.com/faq), [Flathub](https://flathub.org/fa/apps/com.lunarclient.LunarClient) |
| Tecnologia | Desde 13/08/2024 o launcher roda na plataforma **Overwolf – Electron** como app independente, ou seja, é Electron. O jogo é Java (o próprio Minecraft com as modificações da Lunar). Como a Lunar injeta o código no jogo (mixins, loader próprio etc.) **[não confirmado]**. | [Lunar x Overwolf](https://www.lunarclient.com/news/lunar-client-x-overwolf) |
| Login Microsoft e várias contas | Só aceita conta Microsoft, sem login Mojang. Dá para adicionar várias contas, alternar entre elas (menu "Switch Account"), reordenar e remover (launcher 3.8.2, 25/11/2026). Também é possível adicionar conta de dentro do jogo. | [Login com Microsoft](https://www.lunarclient.com/news/how-do-you-login-to-lunar-client-with-a-microsoft-account), [changelog](https://lunarclient.com/changelog) |
| Versões do MC | Da 1.7 até a mais recente. A 26.1 teve suporte no dia do lançamento (março/2026), e os snapshots 26+ já são suportados. Os "Vanilla Profiles" rodam praticamente qualquer versão, inclusive as que a Lunar e o Badlion não suportam diretamente. | [FAQ](https://lunarclient.com/faq), [Recap março/2026](https://www.lunarclient.com/news/lunar-client-monthly-recap-march-2026), [Recap abril/2026](https://www.lunarclient.com/news/lunar-client-monthly-recap-april-2026) |
| Fabric, Forge e mods de terceiros | Mods Fabric próprios funcionam da 1.16.5 em diante pelo add-on Fabric. Não há mods próprios na 1.7, 1.8 e 1.12 (a Lunar diz que pretende levar isso às versões legadas via Forge, sem data). O módulo Forge da Lunar traz só NEU e SkyblockAddons. NeoForge e Quilt chegaram em jan/2025. Integração com CurseForge desde fev/2025, mais Modrinth e packwiz. Há uma aba de modpacks e uma página "Explore" (modpacks, resource packs, shaders, datapacks). | [Mod loading](https://www.lunarclient.com/news/mod-loading-on-lunar-client), [troubleshooting](https://www.lunarclient.com/news/troubleshooting-mod-loading-guide), [what is](https://lunarclient.com/news/what-is-lunar-client), [2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review), [changelog](https://lunarclient.com/changelog) |
| Perfis | Perfis com abas Files e Options, e importação de exports do MultiMC e do Prism Launcher (launcher 3.8.4, 03/12/2026). | [changelog](https://lunarclient.com/changelog) |
| RAM e JVM | Slider de memória com o botão "Detect Recommended". Desde a 3.8.4 aceita valor exato em MB e argumentos JVM com variáveis como `${INST_DIR}`. O suporte avisa que alocar memória demais causa travadas por causa do GC. | [changelog](https://lunarclient.com/changelog), [suporte – memória](https://support.lunarclient.com/solutions/memory-related-launch-fail) |
| Atualizações | Automáticas, com ritmo quase diário. Exemplos: game 2.23.28 e launcher 3.8.4 em 03/12/2026. | [changelog](https://lunarclient.com/changelog) |
| Notícias | Blog oficial com patch notes, recaps mensais e guias, que também funciona como SEO. Há um feed de notícias dentro do launcher **[não confirmado em fonte, mas comum na interface]**. | [news](https://www.lunarclient.com/news/lunar-client-2025-year-in-review) |
| Loja | Loja na Tebex (store.lunarclient.com) com preços em R$ para quem acessa do Brasil, moeda "Coins" (desde nov/2025), bundles e presentes. | [loja](https://store.lunarclient.com/), [2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review) |
| Anúncios | Um espaço de anúncio no launcher desde ago/2024, com opção de recusar a segmentação. Quem assina o Lunar+ não vê anúncios. | [Lunar x Overwolf](https://www.lunarclient.com/news/lunar-client-x-overwolf) |
| Badlion dentro do launcher | Aba "Badlion" com seletor de versões. No Windows já vem ativada; no Linux e no macOS é preciso ligar "Use Badlion Services" nas configurações. Integração de julho/2025. | [guia Badlion no Lunar](https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide), [2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review) |

### 1.2 Funcionalidades no jogo

A Lunar diz ter "mais de 75" mods embutidos ([FAQ](https://lunarclient.com/faq)). Pela lista da BisectHosting (jul/2023, terceiro e possivelmente desatualizada, [fonte](https://www.bisecthosting.com/blog/lunar-client-mods-list)), mais as novidades citadas nos recaps oficiais:

- **HUD:** FPS, CPS, Keystrokes, Armor Status, Potion Effects, Coordinates, Direction HUD, Ping, Clock, Memory Usage, Playtime, Day Counter, Item Counter, Server Address, Pack Display, Reach Display, Combo Counter, PvP Info, Saturation, Boss Bar, Scoreboard, Tab Editor, Titles, Stopwatch, TNT Countdown, Cooldowns.
- **PvP:** Hit Color, Hitbox, Hurt Cam, 1.7 Visuals (animações antigas, com a opção "Always Swing" vinda do Badlion), Freelook e Snaplook, Zoom, Toggle Sneak/Sprint, Crosshair, Block Outline, Shiny Pots, Glint Colorizer, Kill Sounds (2025), TierTagger (tiers de PvP no nametag, 2025) ([2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review)).
- **Visual:** Motion Blur (o motion blur do Badlion entrou como "V3"), Menu Blur, Item Physics, 2D Items, 3D Skins, Fog Customizer, Particle Changer, Time Changer, Weather Changer, Color Saturation, Lighting, FOV Changer, Mob Size e Subtitles (2025). OptiFine nas versões legadas e módulo Sodium com Iris, Indium e Phosphor/Lithium nas modernas ([what is](https://lunarclient.com/news/what-is-lunar-client), [blog FPS](https://lunarclient.com/news/how-to-boost-fps-on-minecraft-with-lunar-client)).
- **Utilidade:** Waypoints, Markers (2025), Screenshot Uploader, Replay Mod, Rewind (captura e edição; o "Shadow Rewind" grava até 10 minutos, set/2025), Mumble Link, WorldEdit CUI, WAILA, Chunk Borders, Auto Text Hotkey, Nick Hider, Pack Organizer, Inventory Mod. Muitos recursos para Hypixel (Bedwars, Quickplay, Skyblock: mapas de dungeon, waypoints, alertas, preços de bazaar/AH) ([2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review)).
- **Minimap:** um minimap embutido para PvP **[não confirmado]**. Disponibilidade depende da versão e das regras do servidor.
- **Voice chat:** o Simple Voice Chat vem integrado nos "Hosted Worlds" (fev/2025). Trazer o voice chat do Badlion estava nos planos ([2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review), [próximos passos](https://lunarclient.com/news/badlion-acquisition-next-steps)).
- **Discord Rich Presence:** sim, e pode ser desligado no launcher ([novo launcher](https://www.lunarclient.com/news/how-to-use-the-new-lunar-client-launcher)).
- **Editor de HUD e perfis de configuração:** há um menu de mods com interface própria ([what is](https://lunarclient.com/news/what-is-lunar-client)), aberto com Right Shift segundo guia de terceiro ([BisectHosting](https://www.bisecthosting.com/blog/lunar-client-mods-list)). Não li em fonte oficial a descrição do editor de posição da HUD nem de perfis de configuração de mods: **[não confirmado]**.
- **Social:** lista de amigos no launcher e no jogo, mensagens, "best friends", convites para party, popups de pedidos de amizade, party, guild, duel e teleporte. Grupos de chat com até 24 pessoas para assinantes ([novo launcher](https://www.lunarclient.com/news/how-to-use-the-new-lunar-client-launcher), [Lunar+](https://store.lunarclient.com/category/plus)).
- **Cosméticos:** capas (cloaks), mochilas, asas, chapéus, emotes (incluindo "Jams", emotes com música, abr/2025), "Companions" (pets, lançados em mar/2026), Sprays, Badges, wristwear e suits. Os cosméticos ficam ligados ao UUID e só outros usuários da Lunar os veem ([FAQ](https://lunarclient.com/faq), [Recap março/2026](https://www.lunarclient.com/news/lunar-client-monthly-recap-march-2026)).
- **Integração com servidores:** a Lunar se apresenta como client aprovado e parceiro oficial da Hypixel ([fonte](https://www.lunarclient.com/news/is-lunar-client-an-approved-mod-on-hypixel-network)). Servidores podem usar a API Apollo (seção 1.4).
- **Modo streamer:** **[não confirmado]**. Existe o Nick Hider, mas não achei um "streamer mode" dedicado.

### 1.3 Performance

- Promessa oficial: "na maioria dos casos o FPS dobra" ([FAQ](https://lunarclient.com/faq)).
- Como faz isso: otimizações próprias (o "Turbo Engine", começando pelo "Turbo Entities", [devlog](https://lunarclient.com/news/lunar-client-devlog-turbo-entities)), OptiFine embutido nas versões antigas, módulo Sodium com Iris, Indium e Lithium nas modernas ([blog](https://lunarclient.com/news/how-to-boost-fps-on-minecraft-with-lunar-client)), além de opções como esconder folhagem e limitar o FPS do menu. O próprio devlog admite que otimizações grandes costumam render só 1 a 3 FPS em certas métricas.
- Depois da compra do Badlion: as "Badlion Parity Updates" (out/2025) teriam dobrado o FPS na 1.8 e aumentado até cerca de 50% nas versões mais novas, segundo testers internos ([2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review)).
- Benchmarks independentes são escassos. Um teste da Apex Hosting mediu cerca de 349 → 456 FPS ([fonte](https://apexminecrafthosting.com/blog/how-our-experts-got-1000-fps-in-minecraft-with-lunar-client/)), e no Trustpilot há usuários dizendo o contrário ([Trustpilot](https://ca.trustpilot.com/review/lunarclient.com)).

### 1.4 Anti-cheat, fair play e APIs para servidores

- A Lunar **não tem anti-cheat próprio para o cliente** (não achei nenhum). Ela se posiciona como "não é um hacked client" ([what is](https://lunarclient.com/news/what-is-lunar-client)) e bloqueia texture packs de x-ray ([FAQ](https://lunarclient.com/faq)).
- **Apollo** é a API para servidores, open source sob licença MIT. Roda em Bukkit, Folia, Minestom, BungeeCord e Velocity, e tem integração "lightweight" via JSON/Protobuf sem o plugin ([GitHub](https://github.com/LunarClient/Apollo), [docs](https://lunarclient.dev/apollo/introduction)). Módulos públicos: Auto Text Hotkey, Beam, Border, Chat, Colored Fire, Combat, Cooldown, Entity, Glint, Glow, Height Limit, Hologram, Inventory, Limb, Marker, **Mod Setting** (liga e desliga mods e opções do jogador, que é avisado), Nametag, Nick Hider, Notification, **PayNow** e **Tebex** (integração com lojas), Packet Enrichment, Rich Presence, Saturation, Server Link, **Server Rule**, **Staff Mod** (mods de staff como x-ray só para moderadores), Stopwatch, Team, Title, TNT Countdown, Totem Counter, Transfer, Vignette e Waypoint. Os módulos "Cosmetic" e "Mod Status" são privados. No menu, mods desativados pelo servidor aparecem em cinza com tooltip explicando o motivo ([what is](https://lunarclient.com/news/what-is-lunar-client)).
- **Freelook:** a Lunar desativou o Freelook na Hypixel quando a Hypixel passou a proibi-lo (informação das patch notes da Lunar vista em resultado de busca, provavelmente [patch notes 14](https://www.lunarclient.com/news/patch-notes-14); número e data exatos **[não confirmados]**). A regra da Hypixel permite mods de performance e estética, proíbe o que não se encaixa claramente nessas categorias e proíbe qualquer mod que altere a comunicação com o servidor ([Allowed Modifications](https://support.hypixel.net/hc/en-us/articles/6472550754962/), lido via trecho indexado). Existem ferramentas não oficiais (ex.: LCQT2) que reativam o freelook, contrariando essas regras ([GitHub](https://github.com/BestGamersH/LCQT2)).

### 1.5 Monetização

- **Lunar+:** US$ 6,99/mês desde ago/2024, antes US$ 9,99 ([Lunar x Overwolf](https://www.lunarclient.com/news/lunar-client-x-overwolf)). Na loja em reais aparece "a partir de R$ 39,47" por mês, com planos trimestral, semestral e anual cujos valores não confirmei. Benefícios: cosméticos exclusivos, 10% de desconto na loja, cargo no Discord, Cloth Cloaks (capas com física), um emote aleatório por mês, amigos ilimitados, grupos de chat de até 24 pessoas, **sem anúncios** e uma cor nova no ícone "+" a cada mês, até 15 cores ([Lunar+](https://store.lunarclient.com/category/plus), [artigo](https://lunarclient.com/news/what-is-lunar-plus-how-to-get-the-pink-lunar-client-logo)).
- **Loja de cosméticos:** exemplos vistos em 07/12/2026 foram Santa Hat R$ 28,28 (475 coins), Snow Sparkle R$ 48,07, Winter Night R$ 70,69, Mini-Me R$ 84,83 e Ice Wings R$ 113,11 (1900 coins) ([loja](https://store.lunarclient.com/)). Há coins, bundles, presentes, coleções sazonais (ex.: 23 cosméticos de St. Patrick's) e a "Vault Sale" ([recap](https://www.lunarclient.com/news/lunar-client-monthly-recap-march-2026), [vault sale](https://lunarclient.com/news/lunar-client-vault-sale-2024-review)).
- **Anúncios:** espaço de anúncio no launcher, via Overwolf.
- **Parcerias:** cosméticos de criadores (páginas de parceiros na loja), a Hypixel e influenciadores como xNestorio, Hannahxxrose e Tubbo. Também houve cosméticos grátis para quem baixava pelo CurseForge/Overwolf ([what is](https://lunarclient.com/news/what-is-lunar-client), [Overwolf](https://www.lunarclient.com/news/lunar-client-x-overwolf)).
- **Outros produtos da Moonsworth:** um launcher para Roblox anunciado em 7 de novembro, ano **[não confirmado]** ([GamesBeat](https://gamesbeat.com/?p=340286)).

### 1.6 Privacidade e polêmicas

- **Código fechado:** o software é proprietário ([AlternativeTo](https://alternativeto.net/software/lunar-client/about)). A comunidade tem ferramentas de desofuscação e patch do launcher, como o Lunacy ([ecosyste.ms](https://awesome.ecosyste.ms/projects/github.com%2Fsteviegt6%2Flunacy)). Não achei polêmica documentada especificamente sobre ofuscação.
- **Telemetria:** a política de privacidade cobre dados de uso, interação, crash e técnicos, mas não descreve em detalhe a telemetria de gameplay. Essa é a leitura de um site terceiro, a TechBloat ([fonte](https://www.techbloat.com/what-data-does-lunar-client-collect-privacy-policy-explained.html)), e a política oficial não foi lida diretamente.
- **Anúncios e Overwolf (2024):** levou o anúncio ao launcher. Há reclamações de anúncios e de performance no Trustpilot (nota 2,5/5, [fonte](https://ca.trustpilot.com/review/lunarclient.com)).
- **Launcher de Roblox:** uma build vazada gerou reação negativa. A empresa prometeu não compartilhar dados analíticos com terceiros, desligar a coleta para menores de 13 anos e permitir opt-out ([GamesBeat](https://gamesbeat.com/?p=340286)).
- **Freelook removido na Hypixel**, o que irritou parte dos usuários ([AlternativeTo](https://alternativeto.net/software/lunar-client/about)).

### 1.7 Diferenciais e reclamações

- **Diferenciais:** é o client mais usado; tem parceria com a Hypixel, versões novas no dia do lançamento, launcher que virou um "multi-launcher" (Fabric, Quilt, NeoForge, CurseForge, Modrinth, import do Prism), muito conteúdo de Skyblock, social integrado e agora o Badlion junto. Lunar e Badlion somam mais de 3 milhões de usuários ativos por mês ([anúncio](https://lunarclient.com/news/lunar-client-acquires-badlion-client)).
- **Reclamações frequentes:** anúncios, FPS e ping piores em algumas máquinas, código fechado, sem mods próprios nas versões legadas (1.8.9, a mais usada no PvP), banido em comunidades de speedrun por causa do OptiFine, e freelook bloqueado ([Trustpilot](https://ca.trustpilot.com/review/lunarclient.com), [BuiltByBit](https://builtbybit.com/threads/lunar-or-badlion.567266/post-4402394), [speedrun.com](https://www.speedrun.com/posts/lugcw), [Pika Network](https://pika-network.net/goto/post?id=934845)). Não consegui ler threads do Reddit diretamente, então as reclamações vêm de fóruns e reviews.

---

## 2. Badlion Client (BLC)

### 2.1 Launcher

| Item | O que foi encontrado | Fonte |
|---|---|---|
| Situação atual | Comprado pela Moonsworth em 03/2025. O launcher próprio do Badlion teria sido encerrado em **01/03/2026**, e hoje o Badlion abre pelo launcher da Lunar. Essa data vem de um blog terceiro e **não foi confirmada** em fonte oficial; a Lunar confirma apenas a integração ao seu launcher. A rede de servidores Badlion Network não volta. | [codegenes (terceiro)](https://www.codegenes.net/blog/badlion-client-download/), [guia Lunar](https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide), [anúncio](https://lunarclient.com/news/lunar-client-acquires-badlion-client) |
| Sistemas operacionais | Windows e macOS. Linux desde a versão 3.1 (2021, AppImage). | [GamingOnLinux](https://www.gamingonlinux.com/articles/18647/), [Homebrew](https://formulae.brew.sh/cask/badlion-client), [AUR](https://aur.archlinux.org/packages/badlion-client?O=10) |
| Tecnologia | Launcher em Electron (v30.0.6, com electron-updater, segundo análise de terceiro) e módulos nativos (`native-modules/launcher.node`). O jogo é Java. | [Desktop Insights (terceiro)](https://desktopinsights.com/apps/badlion-client), [fórum](https://www.badlion.net/forum/thread/247795) |
| Login e várias contas | Conta Microsoft. Sobre várias contas no launcher antigo **[não confirmado]**; hoje usa o sistema de contas da Lunar. | [guia Lunar](https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide) |
| Versões do MC | Pela FAQ oficial (trecho indexado, a página não pôde ser lida): 1.8, 1.12, 1.16, 1.19, 1.20 e 1.21. Sites terceiros listam desde a 1.7.10. | [FAQ](https://www.badlion.net/faq) |
| Fabric, Forge e mods de terceiros | Versões com ou sem OptiFine (add-ons). Suporte a mods próprios **[não confirmado]**. | [guia Lunar](https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide) |
| RAM e JVM | Por versão, com memória alocada, resolução e diretório do jogo, configurados hoje no launcher da Lunar. | [guia Lunar](https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide) |
| Loja | Loja própria (store.badlion.net) com cosméticos ganhos via "cases" (caixas). Situação atual da loja **[não confirmada]**. | [wiki cosméticos](https://www.badlion.net/wiki/cosmetics-menu) |

### 2.2 Funcionalidades no jogo

- Mais de 100 mods, entre eles Minimap, ArmorStatus, PotionStatus, ToggleSneak, Hitboxes, Keystrokes, TimeChanger, Crosshair, CPS, FPS e Ping, mais editor de GUI/HUD ([About](https://www.badlion.net/about), trecho indexado).
- **Minimap e Waypoints** integrados entre si e com o Direction mod ([blog minimap](https://www.badlion.net/minecraft-blog/minecraft-minimap-mod), [blog waypoints](https://www.badlion.net/minecraft-blog/minecraft-waypoint-mod)).
- **Voice chat embutido**, com salas, push-to-talk, sempre ligado ou ativação por voz, e voz por proximidade via Mumble ([blog voice](https://www.badlion.net/minecraft-blog/minecraft-voice-chat), [fórum](https://www.badlion.net/forum/thread/230402?page=1)).
- **Chat e amigos:** chat a partir de qualquer menu e lista de amigos na tecla G ([fórum](https://www.badlion.net/forum/thread/217023)). Há uma página de "new chat" na wiki ([wiki](https://www.badlion.net/wiki/new-chat)).
- **Emotes** visíveis para outros usuários do Badlion, que podem derrubar FPS e podem ser desligados ([wiki](https://www.badlion.net/wiki/emotes)).
- **Cosméticos:** capas, chapéus, pets e partículas. Só outros usuários do Badlion veem ([wiki](https://www.badlion.net/wiki/cosmetics-menu)).
- Itens que a Lunar portou do Badlion depois da compra: Motion Blur, Always Swing, nível de Bedwars sobre a cabeça no formato do Badlion, Time Passage, BetterFPS, Animations, Item Size, Height Overlay, BetterMap, Water Solver e Skyblock ([próximos passos](https://lunarclient.com/news/badlion-acquisition-next-steps), [2025 in review](https://www.lunarclient.com/news/lunar-client-2025-year-in-review)).
- **Replay, screenshot uploader e modo streamer:** **[não confirmados]**. Existe o "Server Address Mod", pensado para streamers ([fórum](https://www.badlion.net/forum/thread/242504)).

### 2.3 Performance

Era um dos pontos fortes. Havia o mod "BetterFPS" e otimizações focadas na 1.8.9, citados pela Lunar como algo a portar ([próximos passos](https://lunarclient.com/news/badlion-acquisition-next-steps)). Usuários em fóruns relatam ganho de FPS maior que o da Lunar ([BuiltByBit](https://builtbybit.com/threads/lunar-or-badlion.567266/post-4402394)), mas isso é relato anedótico.

### 2.4 Anti-cheat e APIs

- **BAC (Badlion Anticheat):** anti-cheat próprio, só para Windows, feito com tecnologia da ESEA/ESL ([fórum de lançamento](https://www.badlion.net/forum/thread/144254?page=1)). Servidores protegidos podiam exigi-lo. **Foi desativado em 19/06/2023**, com um patch para desinstalá-lo do Windows ([anúncio](https://www.badlion.net/forum/thread/348298/last-post), trecho indexado). Segundo o Badlion, só havia ban por cheats da lista negra em servidores protegidos, nunca por mods externos ou outros clients.
- **API para servidores:** o plugin Bukkit/Bungee **BadlionClientModAPI** permite desativar mods ou partes de mods (ex.: `flySpeed`) e limitar CPS. Por padrão nenhum mod vem restringido ([GitHub](https://github.com/BadlionClient/BadlionClientModAPI/blob/master/readme.md)). A comunidade criou o BadlionClientDisabler para Fabric ([Modrinth](https://modrinth.com/mod/TAH3qgEe)). A API própria do anti-cheat era o BACPluginAPI ([GitHub](https://github.com/BadlionClient/BACPluginAPI)).

### 2.5 Monetização

- Cosméticos via loja e cases, ranks e assinatura. "Badlion Plus" juntou os antigos ranks Donator e Donator+, e depois surgiu o "Lion Plus", com upgrade de rank permanente por US$ 25 a 50 ([fórum](https://www.badlion.net/forum/thread/144529), [fórum](https://www.badlion.net/forum/thread/182752)). Os posts não têm data visível. **O preço atual do Badlion Plus não foi confirmado.** Um bundle de lançamento do Badlion 3.0 custava US$ 30 (fórum, sem data).
- Depois da compra, a Lunar ofereceu uma "Golden Badlion Cloak" exclusiva para atrair a base do Badlion ([fonte](https://www.lunarclient.com/news/how-to-claim-your-exclusive-golden-badlion-cloak-with-lunar-client)).

### 2.6 Privacidade e polêmicas

- O BAC exigia acesso profundo ao sistema, o que gerou críticas de privacidade e reclamações de falsos positivos. Essas críticas aparecem em fórum de servidor ([Loka MC](https://forums.lokamc.com/threads/dont-use-badlion-client-and-dont-allow-it-here.4708)) e em site de SEO ([CyberPost](https://cyberpost.co/why-was-badlion-shut-down/)): são alegações, não auditorias.
- Um podcast fala de suposto uso de denúncias de privacidade no YouTube para derrubar críticas ([podcast](https://music.amazon.com/podcasts/02fe4d7a-e0e0-4d6c-a616-758d4b28c671/the-rageface-studios-podcast-show)). É uma alegação de uma única fonte: **[não confirmado]**.

### 2.7 Diferenciais e reclamações

- **Diferenciais históricos:** muitos mods (mais de 100), minimap e voice chat embutidos, FPS bom na 1.8.9 e um anti-cheat que dava segurança a servidores competitivos.
- **Reclamações:** BAC invasivo e restrito ao Windows, emotes pesando no FPS. Com a compra, quem gostava do Badlion perdeu a identidade própria e hoje precisa do launcher da Lunar, com anúncios. Esse último ponto é inferência a partir dos fatos acima.

---

## 3. Tabela comparativa

| Aspecto | Lunar Client | Badlion Client |
|---|---|---|
| Dono | Moonsworth, LLC | Moonsworth (comprado da ESL FACEIT em 03/2025) |
| SO | Windows, macOS, Linux (inclusive Flathub) | Windows, macOS, Linux (via launcher da Lunar; no Linux e no macOS é preciso ativar) |
| Launcher | Electron (Overwolf-Electron desde 08/2024) | Antes Electron próprio; hoje dentro do launcher da Lunar |
| Login e várias contas | Microsoft, várias contas com reordenar e remover | Contas da Lunar |
| Versões | 1.7 → 26.x, com Vanilla Profiles para quase qualquer versão | 1.8, 1.12, 1.16, 1.19–1.21 (FAQ) |
| Mods de terceiros | Fabric 1.16.5+, Quilt, NeoForge, CurseForge, Modrinth, packwiz, import do Prism/MultiMC | Só OptiFine on/off; o resto **[não confirmado]** |
| RAM e JVM | Slider, valor em MB, argumentos JVM com variáveis | Memória, resolução e diretório por versão |
| Mods embutidos | Mais de 75 | Mais de 100 |
| Minimap | **[não confirmado]** | Sim |
| Voice chat | Simple Voice Chat em Hosted Worlds; portar o do Badlion estava nos planos | Sim (salas e proximidade via Mumble) |
| Replay | Replay Mod e Rewind | **[não confirmado]** |
| Social | Amigos, party, grupos, DM, Discord RPC | Amigos e chat (tecla G) |
| Cosméticos | Capas, asas, chapéus, emotes, companions, sprays, badges | Capas, chapéus, pets, partículas, emotes, cases |
| Anti-cheat | Nenhum no cliente; controle via Apollo | BAC (Windows), **desligado em 06/2023** |
| API para servidores | Apollo (MIT; Bukkit, Folia, Minestom, Bungee, Velocity; mais de 35 módulos) | BadlionClientModAPI (desativar mods, limitar CPS) |
| Assinatura | Lunar+ US$ 6,99/mês (R$ 39,47 na loja BR) | Badlion Plus / Lion Plus, preço atual **[não confirmado]** |
| Anúncios | Sim, no launcher (sem anúncios para quem assina o Lunar+) | Herdados do launcher da Lunar |
| Código | Fechado | Fechado |

---

## 4. Questões legais para um client próprio

> As páginas da minecraft.net não abriram durante a pesquisa. Os trechos abaixo vêm de cópias e citações de terceiros (indicadas) e precisam ser conferidos em <https://www.minecraft.net/en-us/eula> e <https://www.minecraft.net/en-us/usage-guidelines> antes de qualquer decisão.

### 4.1 EULA: mods e dinheiro

- O EULA do Java permite **mods** (ferramentas, plugins), desde que sejam obra original e não contenham parte substancial do código ou conteúdo da Mojang. Proíbe distribuir **versões modificadas ou "hackeadas" do cliente ou servidor**. Na prática, um client deve baixar o jogo oficial dos servidores da Mojang e aplicar as modificações localmente, nunca redistribuir o jar ([EULA via resultado de busca](https://www.minecraft.net/pt-br/eula), [resumo terceiro](https://conductatlas.com/platform/minecraft/minecraft-usage-guidelines/)).
- O EULA diz que mods criados do zero podem ser usados livremente "contanto que você não os venda nem tente ganhar dinheiro com eles" ([citação em GameServerKings](https://www.gameserverkings.com/knowledge-base/minecraft/monetising-your-server/)). **Ponto de atenção:** Lunar e Badlion monetizam o client com cosméticos, assinatura e anúncios. Não encontrei documento público que explique como isso se encaixa no EULA, nem acordo público entre eles e a Mojang: **[não confirmado]**. A leitura mais segura é que **o client em si precisa ser grátis**, e o que se vende são serviços próprios (cosméticos visíveis só entre usuários do client, recursos sociais). Mesmo assim, é uma zona cinzenta, e vale consulta jurídica.
- As Usage Guidelines (versão capturada em set/2026) também proíbem mods "play-to-earn" e mods que verifiquem posse de NFT ou de conteúdo externo ao jogo para liberar recursos ([conductatlas](https://conductatlas.com/platform/minecraft/minecraft-usage-guidelines/)).

### 4.2 O que pode cobrar

- A regra explícita das Usage Guidelines vale para **servidores**: é permitido vender cosméticos, **exceto capas ou qualquer coisa que imite visualmente a capa do jogador**; é permitido vender itens que afetam o gameplay desde que não estraguem a experiência dos outros nem deem **vantagem competitiva** ([citação em GameServerKings](https://www.gameserverkings.com/knowledge-base/minecraft/monetising-your-server/), [artigo oficial de 2020](https://www.minecraft.net/en-us/article/commercial-usage-guidelines-updated)).
- **Implicação para o Ligeirinho:** a proibição de vender capas está escrita para servidores, mas os dois concorrentes vendem "cloaks". Se a regra se estende a clients, **não está confirmado**. O caminho de menor risco é vender asas, chapéus, pets, emotes, sprays, molduras e temas, e tratar capas com cautela (ou só gratuitas e promocionais).
- **Nunca vender vantagem de gameplay:** freelook, minimap, mods de PvP e performance precisam ser iguais para todos e grátis. Isso também é exigência de servidores como a Hypixel.

### 4.3 Uso da marca "Minecraft"

- "Minecraft" só pode aparecer como parte secundária do nome, nunca como parte principal ou dominante. Nada pode dar a entender que o produto é oficial. É obrigatório um aviso visível como: **"NOT AN OFFICIAL MINECRAFT [PRODUCT]. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT"** ([conductatlas, captura de 11/09/2026](https://conductatlas.com/platform/minecraft/minecraft-usage-guidelines/), [GameServerKings](https://www.gameserverkings.com/knowledge-base/minecraft/monetising-your-server/)). "Ligeirinho Launcher" já segue isso. Para descrição, usar algo como "launcher para Minecraft: Java Edition", sem o logo da Mojang.
- As diretrizes mudam com frequência, e a Mojang pode revogar permissões sem aviso.

### 4.4 Login Microsoft (Azure + aprovação da Mojang)

1. Registrar um app no **Microsoft Entra ID (Azure)** com tenant `consumers`, escopo `XboxLive.signin` e fluxo authorization code ou **device code** (que dispensa servidor HTTP local). Apps públicos não precisam de client secret ([minecraft.wiki – MSA](https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Microsoft_Authentication_Scheme)).
2. A cadeia de autenticação é MSA → Xbox Live (`user.auth.xboxlive.com`) → XSTS (`rp://api.minecraftservices.com/`) → `login_with_xbox` → conferir a posse em `/entitlements/mcstore` (JWT assinado) → `/minecraft/profile` ([minecraft.wiki](https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Microsoft_Authentication_Scheme)).
3. **Apps criados depois de maio/2023 precisam pedir acesso à API do Minecraft** pelo formulário **<https://aka.ms/mce-reviewappid>**. A Mojang revisa manualmente e põe o app numa allowlist; apps antigos seguem funcionando. Sem aprovação, `api.minecraftservices.com` responde **403** ("Invalid app registration") ([artigo de ajuda da Mojang](https://help-redesign.zendesk.com/hc/en-us/articles/38994884924941-Java-Edition-Game-Service-API-Review-or-Application-Process), lido via trecho; [minecraft-launcher-lib](https://minecraft-launcher-lib.readthedocs.io/en/latest/tutorial/microsoft_login.html); [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5768276/how-to-get-xboxlive-signin-permission-for-azure-ap)). O formulário pede aceite do EULA, e-mail, nome do app, Client ID, Tenant ID e uma justificativa ([mcproto](https://mcproto.readthedocs.io/en/stable/usage/authentication/)). **Prazo de aprovação e chances de aprovar um desenvolvedor individual: não confirmados.** Há relatos de hobbistas sem resposta.
4. **Recomendação:** enviar o formulário **no início do projeto**, com site, política de privacidade e descrição clara (launcher + client PvP, sem coleta de credenciais). Contas Entra ID (trabalho/escola) não funcionam. Contas de menores precisam de família Microsoft (erro XErr 2148916238).

### 4.5 Distribuição: macOS e Windows

- **macOS:** apps distribuídos fora da App Store precisam de assinatura **Developer ID** e **notarização** (obrigatória para software assinado a partir de jun/2019, no macOS 10.15+), e a notarização exige **Hardened Runtime** ([Apple – notarização](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime)). Para uma JVM embutida, a entitlement usual é `com.apple.security.cs.allow-jit`, e todos os binários e dylibs internos precisam ser assinados ([fórum Apple](https://developer.apple.com/forums/thread/129025), [AdoptOpenJDK](https://blog.adoptopenjdk.net/2020/05/a-simple-guide-to-notarizing-your-java-application/)). Cuidado: o notarytool pode dizer "sucesso" e o Gatekeeper ainda rejeitar por causa de helpers aninhados ([fórum Apple](https://developer.apple.com/forums/thread/794080)). O Apple Developer Program custa US$ 99/ano (valor conhecido, mas não verificado nesta pesquisa: conferir em <https://developer.apple.com/programs/>). Como o Java do jogo é baixado em tempo de execução, como na Mojang, é preciso testar o comportamento de quarentena e Gatekeeper sobre runtimes baixados **[não confirmado]**.
- **Windows:** sem assinatura de código, o SmartScreen alerta o usuário. A opção mais barata hoje é o **Azure Artifact Signing** (antigo Trusted Signing): Basic por US$ 9,99/mês (5.000 assinaturas) e Premium por US$ 99,99/mês, segundo o FAQ da página. A página afirma integração com SmartScreen e Smart App Control ([preços](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/)). Se pessoa física no Brasil pode se qualificar e quanto tempo leva para ganhar reputação no SmartScreen: **não confirmado**. A alternativa são certificados OV/EV tradicionais.
- **Linux:** não exige assinatura. AppImage, Flatpak (Flathub) e .deb/.rpm cobrem a maioria. A Lunar está no Flathub.
- **Brasil:** a LGPD vale para telemetria e contas. É preciso ter política de privacidade, base legal, opt-out e cuidado com menores, o que conversa com a polêmica do launcher de Roblox da Lunar.

---

## 5. Dez oportunidades de diferenciação para um launcher brasileiro

1. **Em português de verdade, com preços em reais e Pix.** A Lunar já mostra R$, mas cobra via Tebex em dólar convertido. Assinatura e cosméticos com Pix e boleto, preços pensados para o bolso brasileiro (ex.: assinatura bem abaixo dos R$ 39,47 do Lunar+) e nota fiscal.
2. **Sem anúncios, como promessa de marca.** É a reclamação mais repetida contra a Lunar desde a Overwolf. Monetizar só com cosméticos e assinatura opcional.
3. **Transparência e privacidade (LGPD):** página pública listando cada dado coletado, telemetria opt-in, código do launcher aberto (o client pode ficar fechado por causa do anti-cheat) e builds reproduzíveis. Isso contrasta com o código fechado e as polêmicas de dados.
4. **Servidores brasileiros em primeiro lugar:** lista curada de servidores BR com ping medido, integração por API (um "Apollo" simples e aberto, com plugin para Paper e Velocity e controle de mods por servidor) e parcerias com redes nacionais de PvP, Bedwars e Skywars.
5. **Leve e rápido em PC fraco:** foco explícito em hardware de entrada comum no Brasil (4–8 GB de RAM, iGPU), com preset automático de performance, RAM sugerida, Java certo para cada versão e benchmark embutido para o usuário comparar com o vanilla. A Lunar recebe queixas de FPS e ping justamente aí.
6. **Mods próprios na 1.8.9 (Forge legado)**, uma lacuna declarada da Lunar: deixar o jogador de PvP usar seus mods favoritos da 1.8 com o client, com uma lista de mods verificados como permitidos.
7. **Fair play explícito:** uma "matriz de permissões" pública (mod × servidor), freelook e minimap desativáveis pelo servidor por padrão, nada de vantagem paga e selo "permitido na rede X". Isso gera confiança dos donos de servidor, que no Brasil sofrem com cheats.
8. **Social local:** amigos e party integrados ao Discord, voice chat por proximidade (o Badlion tinha e a Lunar ainda está trazendo), clipes e Rewind fáceis de postar no TikTok, Shorts e Reels, e um modo streamer real (esconde IP do servidor, nicks, chat e coordenadas), que nenhum dos dois confirma ter.
9. **Cosméticos com identidade brasileira e criadores nacionais:** coleções de criadores BR com divisão de receita, datas locais (Carnaval, Festa Junina, Copa), evitando capas pagas por causa da regra das Usage Guidelines (seção 4.2) e apostando em asas, pets, emotes e sprays.
10. **Ferramentas de competição e treino:** torneios e ligas integrados (inscrição, chaveamento, ranking por tier, que a Lunar já explora com o TierTagger), treino de mira e CPS offline, replays com análise de combos e reach, e atendimento em português no Discord e WhatsApp com tempo de resposta curto.

---

## Resumo dos achados principais

1. **Lunar e Badlion têm o mesmo dono (Moonsworth) desde 11/03/2025.** O Badlion hoje abre pelo launcher da Lunar.
2. O Badlion Anticheat (BAC) foi **desligado em 19/06/2023**. Nenhum dos dois tem anti-cheat próprio hoje; o controle fica a cargo dos servidores, via APIs.
3. A Lunar tem launcher em Electron (Overwolf), Windows, macOS e Linux, versões 1.7 a 26.x, Fabric, Quilt, NeoForge, CurseForge e Modrinth, várias contas e argumentos JVM.
4. A **Apollo** (MIT) é a API mais completa para servidores, com mais de 35 módulos, incluindo desativar mods, regras e integração com Tebex e PayNow.
5. O **Lunar+ custa US$ 6,99/mês** (R$ 39,47 na loja BR) e remove anúncios; cosméticos custam de R$ 28 a 113 ou mais. O preço atual do Badlion Plus não foi confirmado.
6. Reclamações recorrentes: **anúncios, FPS e ping, código fechado, freelook bloqueado** e falta de mods próprios na 1.8.9.
7. O EULA permite mods, mas veta vendê-los e redistribuir o jogo modificado. Como Lunar e Badlion encaixam a monetização nisso **não está documentado publicamente**.
8. As Usage Guidelines (para servidores) permitem vender cosméticos, **exceto capas**, e vetam vantagem competitiva. Vale tratar capas pagas como risco.
9. O nome deve usar "Minecraft" só como termo secundário e trazer o aviso "NOT AN OFFICIAL MINECRAFT PRODUCT…".
10. Apps Azure novos precisam de **aprovação manual da Mojang** (aka.ms/mce-reviewappid); sem ela, a API responde 403. O prazo é incerto, então convém pedir cedo.
11. No macOS são obrigatórios Developer ID, notarização e Hardened Runtime (`allow-jit` para a JVM). No Windows, o Azure Artifact Signing custa a partir de US$ 9,99/mês.
12. Brecha para um launcher brasileiro: **Pix e preço local, sem anúncios, LGPD e transparência, foco em servidores BR e PCs modestos**.
