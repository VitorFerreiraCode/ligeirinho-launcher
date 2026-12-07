# Análise: Cubiq Launcher

Repositório analisado: `referencias/Cubiq-launcher` (commit único `fe37d6e`, "Release v0.3.7"; mod em `mod_version=0.24.0`).
Análise feita só por leitura: nada foi compilado ou executado. Caminhos abaixo são relativos à raiz do repositório.

---

## 1. Visão geral e licença

- **O que é:** launcher de Minecraft Java (Tauri 2 + Nuxt 4 + Rust) com um client in-game próprio ("Cubiq Client",
  estilo Lunar/Badlion), um relay de hospedagem de mundos (Node/TypeScript) e um plugin de servidor que controla
  os módulos do client. Autor: PwiePixel (alemão; comentários de código e muitos nomes de módulo estão em alemão).
- **Tamanho:** cerca de 110 mil linhas de Rust só no núcleo (`src-tauri/crates/core`), 1 802 arquivos Java no
  `client-mod/`, 460 arquivos Vue/TS no `app/`, 50 arquivos no relay + server-plugin. É um projeto grande e maduro
  para "0.3.7", com testes em quase todo módulo.
- **Licença:** GPL-3.0-only em tudo (`LICENSE`, `client-mod/LICENSE`, `server-plugin/LICENSE`,
  `relay/package.json` → `"license": "GPL-3.0-only"`). O `NOTICE` lista as partes de terceiros:
  - código de processo adaptado do **Polyfrost OneLauncher** (GPL-3.0-only) — `src-tauri/crates/core/src/process.rs`;
  - **Chat Heads** (MPL-2.0) em `client-mod/.../core/chatheads` (arquivos mantêm o cabeçalho MPL);
  - **AppleSkin** (Unlicense) só como ideia do overlay de fome;
  - motor mobile baseado em **Amethyst/PojavLauncher** (LGPL-3.0 / GPL-3.0) e várias libs nativas;
  - protocolo do **e4mc** (MIT) reimplementado em Rust; ponte Java em `client-mod/e4mc-bridge` com `LICENSE-e4mc`.

### O que a GPL-3.0 implica para o Ligeirinho

| Cenário | Consequência |
|---|---|
| **Copiar código** (mesmo trechos, mesmo traduzidos para outra linguagem de forma literal/derivada) para o launcher ou para o mod | O componente que recebe o código vira **obra derivada**: precisa ser distribuído sob GPL-3.0 (compatível), com código-fonte completo disponível a quem recebe o binário, avisos de copyright preservados, marcação das modificações e sem restrições extras (ex.: proibir engenharia reversa, DRM que impeça modificação). Não dá para manter o launcher ou o client fechados. |
| Copiar só para o **client-mod** | O mod (que roda dentro do Minecraft) fica GPL. Isso é aceito no ecossistema de mods, mas impede um client "fechado" para dificultar cheats/cópia de cosméticos. |
| Copiar só para o **launcher** | O launcher fica GPL; o mod pode continuar com outra licença se for um programa separado que só é baixado/iniciado (comunicação por arquivo/variável de ambiente/socket local não costuma criar derivação). |
| Usar o **protocolo** (formato de arquivo, canal de plugin `cubiqclient:rules`, formato do token do relay) e reimplementar do zero | Protocolos e formatos não são protegidos pela GPL; reimplementação limpa é livre. |
| **Só se inspirar** (arquitetura, lista de funcionalidades, fluxos, decisões) | Ideias, arquitetura e funcionalidades não são protegidas por direito autoral. Liberdade total de licença, desde que o código seja escrito do zero e não seja uma tradução linha a linha. |
| Código MPL-2.0 (Chat Heads) | Copyleft por arquivo: o arquivo copiado continua MPL, o resto pode ter outra licença. |

Recomendação: tratar o Cubiq como **referência de design**, não como fonte de cópia, a menos que o Ligeirinho já
vá ser GPL-3.0. Se for GPL, dá para reaproveitar módulos inteiros (ex.: parser de Forge, auth), mantendo os
cabeçalhos e o `NOTICE`.

---

## 2. Stack e arquitetura

```
app/                      Frontend Nuxt 4 (SPA, sem SSR), Vue 3, Pinia, Tailwind 4, vue-i18n, zod, skinview3d/three
src-tauri/
  src/                    Camada Tauri fina: commands/*.rs, deep link, push, overlay de clipes
  crates/core/            cubiq-core: TODO o núcleo do launcher, independente de UI
  plugins/                tauri-plugin-cubiq-game (JVM embarcada Android/iOS), tauri-plugin-cubiq-push
  resources/client-mod/   builds.json do client embutido (vazio neste checkout: "builds": [])
client-mod/               Cubiq Client (Java): common/ + árvores por loader (fabric, forge, neoforge, legacy...)
server-plugin/            "Cubiq Server Rules": Bukkit/Paper/Folia, Bungee, Velocity, Sponge, mods de servidor
relay/                    Relay TCP/UDP + STUN para hospedagem de mundo single-player
packaging/                AUR, Flatpak, Linux
.github/workflows/        CI, release automática, publicação do client-mod, iOS
```

- **Regra de arquitetura** (`README.md`, seção Architecture): a lógica fica em `cubiq-core`; a camada Tauri só
  expõe comandos. **O webview não tem permissão de sistema de arquivos, rede ou shell**; tudo passa por comandos
  validados, com CSP estrita (`src-tauri/tauri.conf.json`, `security.csp`). Janela sem decoração (barra própria).
- Dependências Rust relevantes (`src-tauri/crates/core/Cargo.toml`): `reqwest`, `tokio`, `rusqlite` (bundled),
  `zip`, `minisign-verify`, `quinn` (QUIC do e4mc), `keyring-core`/Secret Service no Linux, `windows` (DPAPI etc.).

### Como as peças se conectam

```
 Launcher (Tauri/Rust) ──baixa jar assinado──▶ GitHub release "client-mod"
   │ escreve config/cubiqclient/launcher-theme.json (tema, idioma, animações)
   │ escreve config/cubiqclient/cubiq-api.json ({enabled: true|false})
   │ passa -Dcubiqclient.api.url=<base> e env CUBIQ_CLIENT_LINK=2:<porta>:<sid>:<key>
   ▼
 Minecraft + Cubiq Client ◀──"Cubiq Link" TCP 127.0.0.1 (HMAC)──▶ Launcher (clipes, hosting, FPS ao vivo)
   │                         ──HTTPS──▶ Cubiq API (servidor próprio, NÃO está no repo)
   │                         ──plugin channel cubiqclient:hello / :rules──▶ Server plugin
   └─ hosting de mundo ──TCP 25503 / UDP 25504 (token HMAC emitido pela API)──▶ Relay
```

- A **Cubiq API** (amigos, chat, capas, presença, criadores, moderação, hosting) é um servidor separado, fora deste
  repositório (`relay/PROTOCOL.md` cita `api/API.md` no branch `website`). O cliente Rust fica em
  `src-tauri/crates/core/src/cubiq_api/` (≈45 arquivos). Sem `CUBIQ_API_BASE` no build, os serviços somem.

### Suporte a SO

- **Windows:** sim — instalador NSIS por usuário (sem admin), ZIP portátil (`.github/workflows/release.yml`,
  job `windows-latest`). Não assinado (SmartScreen avisa).
- **Linux:** sim — AppImage, `.deb`, `.rpm` (`pnpm tauri build --bundles appimage,deb,rpm`, `ubuntu-22.04`),
  receitas AUR/Flatpak em `packaging/` (não publicadas).
- **macOS desktop: não.** O README diz "for Windows and Linux"; não há job de release macOS desktop. O código tem
  mapeamentos `osx`/`mac-os-arm64` (`src-tauri/crates/core/src/platform/mod.rs`) e trata symlinks de runtimes
  Mojang de macOS, então portar seria viável, mas não é testado nem empacotado.
- **Android/iOS:** em desenvolvimento, com JVM embarcada (Amethyst/Pojav) — `src-tauri/plugins/tauri-plugin-cubiq-game`,
  `docs/mobile.md`. Irrelevante para o Ligeirinho, mas mostra a ambição do projeto.

---

## 3. Launcher: como funciona de verdade

### 3.1 Login Microsoft — `src-tauri/crates/core/src/auth/microsoft.rs`

- **Client ID próprio**, exigido em build: `CUBIQ_MSA_CLIENT_ID` (cai para `CUBIQ_APP_ID` = `5cc8876f-…`, que
  segundo `docs/microsoft-sign-in.md` **foi reprovado** pela Microsoft; uma segunda app foi aprovada e só entra via
  variável de CI). Ou seja: cada fork precisa da sua própria app Azure aprovada no formulário
  `https://aka.ms/mce-reviewappid`.
- Tenant `consumers`, escopo `XboxLive.signin offline_access`.
- **Fluxo principal:** Authorization Code + **PKCE** com servidor loopback em `http://localhost:28443/login`
  (Microsoft ignora a porta em localhost; o caminho precisa bater). Valida `state`, timeout de 5 min.
- **Fallback:** device code (`/oauth2/v2.0/devicecode`) — exige "Allow public client flows" na app Azure.
- Cadeia: token MS → XBL (`user.auth.xboxlive.com`) → XSTS (`rp://api.minecraftservices.com/`, com mensagens de erro
  por `XErr`) → `login_with_xbox` → **checagem de posse** (`/entitlements/mcstore`) → perfil.
- Repetição automática em erro de rede (pensado para mobile). **Sem modo offline/pirata** (política explícita).
- **Tokens criptografados** (`auth/crypto.rs`, `platform/`): Windows DPAPI; Linux ChaCha20-Poly1305 com chave no
  Secret Service (zbus, sem libdbus) ou arquivo 0600 de reserva. Múltiplas contas em `accounts.json`.
- `docs/microsoft-sign-in.md` tem o passo a passo do Azure e **respostas prontas para o formulário de aprovação** —
  ótimo material de referência para o Ligeirinho.

### 3.2 Versões, assets, libraries — `meta/`, `prepare.rs`, `download.rs`

- Manifest: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` (`meta/manifest.rs`), todas as versões
  de 1.5.2 em diante, snapshots incluídos.
- `prepare.rs` executa as etapas: Mods → Version → Java → Loader → Libraries → Assets → Starting, com progresso por
  etapa. Assets de `resources.download.minecraft.net`, libraries de `libraries.minecraft.net`, regras `os`/`arch`
  avaliadas em `meta/version.rs`, natives extraídas.
- `download.rs`: verificação SHA-1/SHA-512 e tamanho, tratamento de `429 Retry-After`, força HTTPS,
  **lista de hosts permitidos** para arquivos de modpack (Modrinth CDN, forgecdn, GitHub releases, raw GitHub,
  GitLab) com testes contra truques como `cdn.modrinth.com.evil`.
- IDs de metadados viram nomes de pasta só depois de `is_safe_id` (`meta/mod.rs`) — proteção contra path traversal.

### 3.3 Java — `java.rs`

- Usa **somente o runtime oficial da Mojang** (`launchermeta.mojang.com/v1/products/java-runtime/.../all.json`), os
  mesmos builds do launcher oficial; `jre-legacy` (Java 8) para versões sem `javaVersion`. Sem Adoptium.
- Instala em `<dados>/java/<componente>/`, com arquivo marcador, bit executável e symlinks em Linux/macOS.

### 3.4 Loaders — `loaders.rs`, `forge.rs`

- **Fabric** (`meta.fabricmc.net/v2`) e **Quilt** (`meta.quiltmc.org/v3`): baixa o profile JSON com `inheritsFrom`
  e faz merge com o vanilla.
- **Forge e NeoForge:** parser próprio do instalador oficial (`forge.rs`, 1 644 linhas). Lê `install_profile.json` e
  `version.json` e **executa ele mesmo os processors** (mappings, split do jar, binpatch). Cobre três gerações de
  instalador (moderno com processors ≥1.13, 1.12.2 sem processors, legado 1.7–1.12.2). NeoForge 1.20.1 usa o
  artefato antigo `net.neoforged:forge`. Marcador evita reinstalar.

### 3.5 Linha de comando — `launch.rs`

- Substitui `${auth_player_name}`, `${classpath}`, `${natives_directory}` etc., suporta `arguments` moderno e
  `minecraftArguments` legado, Quick Play (`--quickPlayMultiplayer`) com fallback `--server/--port` (com SRV).
- **Flags de JVM calculadas** (`performance_flags`/`tuned_flags`): G1 ajustado ou ZGC generacional (Java 21+ e heap
  grande), `UseCompactObjectHeaders` no Java 24+, `AlwaysPreTouch`, limite de heap pela RAM do PC; `-Xmx` do usuário
  sempre vence. Tem até `heap_probe` para detectar falha de alocação.
- Prioridade de processo "acima do normal" opcional; hooks de início (variáveis de ambiente).
- `process.rs`: o jogo roda **desacoplado**, o launcher lê os logs por tail e **reencontra o processo** depois de
  reiniciar (ideia do OneLauncher).
- Para vanilla com "Boost", a instância efetiva vira Fabric (ou Forge em 1.8.9) — `boost.rs`.

### 3.6 Instâncias — `instance.rs`, `paths.rs`

- `instances/<id>/instance.json` + `minecraft/` (game dir). Libraries, assets, versions e Java compartilhados.
- Instância pode morar em outro disco (`instance-locations.json`), pastas compartilhadas por link
  (`shared_folders.rs`), grupos, ícone, tempo de jogo, overrides (RAM, args, boost, canal de atualização).
- Extras: backup de mundos (`world_backups/`), bisect de mods para achar o culpado (`bisect.rs`), diagnóstico de
  crash por regras (`crash/rules.rs`), checagem de dependências/compatibilidade (`depcheck.rs`, `modcompat/`),
  exportar como servidor (`server_export/`), presets de conteúdo (`presets.rs`, 3 819 linhas).

### 3.7 Modrinth e CurseForge

- `modrinth.rs`: busca, instala com dependências, atualização por hash, canais (release/beta/alpha).
- `curseforge/`: Core API v1 com **chave embutida no build** (`CURSEFORGE_API_KEY`), enviada só em `x-api-key` para
  `api.curseforge.com`; cliente não segue redirects (para não vazar a chave). **Respeita autores que bloqueiam
  download por terceiros** (`downloadUrl: null` → "baixar manualmente"). Modpacks CurseForge suportados.

### 3.8 Import/export

- `import/`: detecta e importa do launcher oficial, Prism/MultiMC, CurseForge App, Modrinth App (lê `app.db` SQLite
  em cópia temporária), Lunar, Badlion, Feather, TLauncher, OneLauncher, ATLauncher, GDLauncher. Nunca lê tokens de
  outros launchers; preserva IDs de projeto para atualização.
- `modpack_export.rs`: exporta `.mrpack`; arquivos conhecidos pelo Modrinth viram links no índice (pack pequeno e
  legal de redistribuir), o resto vai para `overrides/`.

### 3.9 Atualização automática

- Launcher: `tauri-plugin-updater`, endpoint `github.com/PwiePixel/Cubiq-launcher/releases/download/updater/latest.json`,
  assinatura minisign (chave pública em `tauri.conf.json`), instalação silenciosa no próximo reinício.
- **Client-mod tem canal próprio** (`client_mod_update.rs`): manifesto `client-mod.json` + `.sig` no release
  `client-mod`, verificado com a mesma chave; jars baixados sob demanda e checados por SHA-256/tamanho. Permite
  atualizar o mod sem lançar nova versão do launcher.
- Release 100% automatizada: `auto-release.yml` decide a versão por commits convencionais, gera CHANGELOG EN/DE a
  partir de `changes/*.md` e até gera arte pixel-art do release.

### 3.10 Telemetria e privacidade

- **Sem telemetria, analytics ou crash reporting** (`PRIVACY.md`). Serviços Cubiq só com **consentimento explícito**;
  antes disso nenhuma requisição sai. Compartilhamento de log via mclo.gs só com clique, com tokens e nome de
  usuário do SO removidos. Discord Rich Presence local via IPC próprio (`discord/ipc.rs`), ligado por padrão.
- `PRIVACY.md` (52 KB, também em DE/ES) é um modelo muito completo de política de privacidade por serviço.

### 3.11 i18n

- Launcher: `app/locales/*.json`, `app/utils/i18n.ts` — en, de, es completos; **pt-BR, fr, pl, tr, nl como beta**
  (tradução de máquina). Fallback para inglês.
- Client-mod: `common/src/main/resources/assets/cubiqclient/i18n/<código>.json`, mesmo conjunto; idioma vem do
  launcher (`launcher-theme.json`) ou do `options.txt`. Teste `TextFitTest` mede se os textos cabem nos botões.

---

## 4. Client in-game (`client-mod/`)

### Loaders e versões

| Árvore | Loader / versões | Ferramenta |
|---|---|---|
| `fabric/` | Fabric 1.14.4 → 26.3 (40 versões) | Loom + **Stonecutter** (um código-fonte, `//? if >=1.21.2` por versão) |
| `neoforge/` | NeoForge 1.20.2 → 26.3 | ModDevGradle + Stonecutter |
| `forge/` | Forge 1.20 → 26.3 | ForgeGradle 7 + Stonecutter |
| `forge-mojmap-legacy/` | Forge 1.14.4 → 1.19.4 | Essential Loom |
| `legacy/` | Forge **1.8.9**, 1.9 → 1.12.2 | Essential Loom |
| `forge-1.13.2/`, `legacy-1.7.10/` | Forge 1.13.2 e 1.7.10 (funções reduzidas) | ForgeGradle 6 / RetroFuturaGradle |

- `common/` é Java 8 puro, sem Minecraft (módulos, config, matemática do HUD, i18n), compartilhado pelas árvores
  modernas; as legadas mantêm uma cópia sincronizada à mão (ponto de dor admitido no `client-mod/README.md`).
- Um jar por loader e versão, publicado no canal assinado; o launcher coloca `cubiqclient.jar` em `mods/` de cada
  instância compatível e instala a **Fabric API do Modrinth** se faltar (`client_mod.rs`, `ensure_fabric_api`).
- Tabela "What is missing where" no `client-mod/README.md` mostra honestamente o que cada versão não tem.

### Módulos (categorias HUD / PvP / Chat / Mundo / Redstone / Desempenho / Outros)

Registro em `common/.../core/module/ModuleRegistry.java`; lista completa em `client-mod/README.md` § Features:

- **HUD:** FPS, CPS, keystrokes, ping, armadura + durabilidade, efeitos de poção, coordenadas/bioma, relógio,
  memória, endereço do servidor, packs ativos, status de toggle sprint/sneak.
- **PvP:** reach / combo / velocidade (só exibição — `core/pvp/ReachTracker`, `ComboTracker`, `SpeedTracker`),
  contador de totens e itens, cor de hit, animações 1.7, fogo baixo, sem tremida de dano, mira customizável com
  editor, contorno de bloco e hitboxes coloridos, posição do escudo (`core/shield`).
- **Câmera/conforto:** zoom (V, suave, roda do mouse, sensibilidade proporcional), **freelook** (Alt esquerdo,
  desligado por padrão, lista de servidores onde desliga sozinho), fullbright (só o gamma do lightmap),
  toggle sprint/sneak, câmera cinemática.
- **Mundo:** **minimapa** (só chunks carregados, sem radar/caverna, pontos de jogadores desligados por padrão),
  waypoints (compatível com o formato `xaero-waypoint:` no chat), waypoint de morte.
- **Chat:** timestamps, colapsar repetidas, Ctrl+clique copia, chat heads, Auto-GG e hotkeys de texto (desligados
  por padrão, com limite de taxa).
- **Desempenho:** FPS-Boost Baixo/Médio/Alto com "Leistungs-Check" (diagnóstico das opções de vídeo com "corrigir"),
  Dynamic FPS próprio, entity culling por raycast, limite de partículas, desligar céu/névoa/clima, desfazer tudo.
  Detecta Sodium, OptiFine etc. e cede a função ao mod externo.
- **Redstone:** força de sinal, overlay de sinal, frequencímetro com osciloscópio.
- **Outros:** física de capa (estilo WaveyCapes), color grading, emotes (roda com G), clipes/gravação (F9/F10,
  quem grava é o launcher), ferramentas de screenshot, "Conexão rápida" (cache de DNS, Happy Eyeballs, troca de
  servidor sem recarregar pack), tela de título própria, estilo de menus vanilla, guarda-roupa + editor de skin,
  hospedagem de mundo (e4mc / relay), eventos sazonais (Halloween, inverno).

### Menu e HUD editor

- **Right Shift** abre o menu: grade de tiles com busca e abas por categoria; cada tile abre a página de
  configurações. Tipos de setting: `BoolSetting`, `NumberSetting`, `ColorSetting` (com chroma), `ChoiceSetting`,
  `KeySetting`, `TextSetting` (`core/module/`).
- **HUD editor:** arrastar com snap nas bordas, centro e outros módulos (linhas-guia), Shift move livre, roda muda
  tamanho, clique direito reseta. Posição salva como âncora + offset relativo (`core/hud/HudAnchor`, `HudSnap`) —
  sobrevive a troca de resolução/GUI scale.
- **Perfis de HUD** (PvP, Construção, Gravação) que guardam layout e aparência por módulo (`HudProfiles`).
- UI desenhada só com retângulos no grid da GUI (`core/ui/Paint`), sem texturas → igual em todas as versões.
  Cores e idioma vêm do launcher via `config/cubiqclient/launcher-theme.json`.
- Config em `config/cubiqclient.json`.

### Cosméticos

- Capas Cubiq (HD e animadas, frames verticais, sincronizados pelo relógio), badge (glifo de fonte própria) no tab
  e na nametag, emotes, pets/cosméticos de cabeça v2 (`core/cosmetic/`, `core/cosmetic/pet`, `cosmetic/v2`), loja e
  criadores (`cubiq_api/store.rs`, `creator*.rs`). Tudo servido pela Cubiq API; só URLs do host da API são aceitas.
- Login do mod na API "como um servidor Minecraft": `challenge` → Mojang `session/minecraft/join` → `verify` →
  bearer em memória. O mod **não tem login Microsoft próprio**; usa a sessão com que o jogo foi iniciado
  (`core/account/CurrentSession`).

### Fair play (`client-mod/README.md` § Fair play)

- Nada automatizado, nada além do que o jogo já sabe: reach/combo só exibem, hitboxes são as vanilla, minimapa sem
  radar/caverna, freelook não gira o jogador (nenhum pacote de rotação extra), fly boost só no criativo,
  Auto-GG/hotkeys com limite de taxa.
- Servidores podem travar/forçar módulos e limitar settings pelo **server-plugin** (seção 6).
- Ponto polêmico: **"Cubiq team bypass"** — membros da equipe Cubiq com permissão `serverrules.bypass` (dada pela
  conta Cubiq, não pelo servidor) podem ignorar as regras do servidor no próprio client, sem o servidor saber
  (`core/serverrules/ServerRules.java`, `BypassPrompt.java`). É documentado, mas mina a confiança dos donos de
  servidor. **Não copiar essa ideia.**

---

## 5. Mods de terceiros

### Embutidos por jar-in-jar (só Fabric) — `client-mod/fabric/bundled-mods.json`

Fixados por versão do Minecraft com URL do CDN do Modrinth, SHA-512 e licença; o Gradle baixa, confere o hash e
inclui via `include` (Loom) — `client-mod/fabric/build.gradle` linhas ~164–240.

| Mod | Licença (declarada no JSON) | Faixa de versões |
|---|---|---|
| Lithium | LGPL-3.0-only | 1.16.2 → 26.3 |
| FerriteCore | MIT | 1.16.5 → 26.3 |
| ImmediatelyFast | LGPL-3.0-or-later | 1.18.2 → 26.3 |
| BadOptimizations | MIT | 1.19.1 → 26.3 |
| ModernFix | LGPL-3.0-only | 1.20.1 → 1.21.4 |

O launcher passa `-Dfabric.debug.disableModIds=…` para desligar a cópia embutida quando o jogador já tem o mesmo mod
na pasta `mods/` ou desligou "otimizações embutidas" (`client_mod.rs`, `bundled_jvm_args`). LGPL/MIT permitem
redistribuir dentro do jar desde que o jar original vá intacto e a licença seja respeitada.

### Baixados do Modrinth em tempo de execução — "Boost" (`boost.rs`, `presets.rs` `FPS_BOOST`)

Instâncias vanilla com Boost (padrão ligado) iniciam como Fabric + Cubiq Client + pacote de desempenho, baixado do
Modrinth na primeira vez (marcador `cubiq-boost.json`, `PACK_REVISION`). Lista do pacote:

| Mod | Observação de licença (verificar na página do projeto) |
|---|---|
| Sodium (ou Embeddium em Forge) | Sodium: PolyForm Shield 1.0.0 desde 0.6 — **não pode ser embutido livremente**, por isso é baixado; Embeddium LGPL-3.0 |
| Lithium, FerriteCore, ImmediatelyFast, ModernFix | ver tabela acima |
| Entity Culling | licença própria do autor (tr7zw) — não redistribuir sem checar |
| More Culling, Dynamic FPS, LazyDFU | permissivas (MIT na maioria) — confirmar |
| VintageFix / VanillaFix / FoamFix, PolyPatcher | Forge 1.12.2/1.8.9; licenças variadas — confirmar |
| Iris + shaderpacks (opcional, presets) | Iris LGPL-3.0; shaderpacks têm licenças próprias |
| Fabric API | Apache-2.0, instalada automaticamente para o client |

Baixar do Modrinth em runtime evita problemas de redistribuição (o usuário baixa da fonte oficial) e mantém os
contadores de download dos autores. O mod detecta ~18 mods de desempenho conhecidos e cede funções a eles.

---

## 6. Servidor/backend

### Relay (`relay/`) — hospedagem de mundo single-player

- Node 24 + TypeScript sem dependências em runtime (`relay/src/*.ts`). Contrato em `relay/PROTOCOL.md`.
- Tenta **P2P** primeiro (NAT traversal, candidatos por STUN); se falhar, relay:
  - **TCP 25503:** host mantém conexão de controle por sala; cada conexão de convidado é pareada com uma nova
    conexão de dados do host e o relay só repassa bytes crus do protocolo Minecraft.
  - **UDP 25504:** STUN (RFC 5389) e relay opcional de datagramas.
- Acesso só com **token `cbqr1.<payload>.<hmac>`** emitido pela API (HMAC-SHA256 com `RELAY_SECRET`, ligado a
  sala + UUID + papel, vida ≤ 130 s). Limites: 10 jogadores/mundo, 20 Mbit/s por mundo, limites por IP, timeouts.
- **Dados:** só o tráfego Minecraft cru (não inspecionado). Não registra payload, tokens nem IPs; host e convidado
  não veem o IP um do outro via relay.
- Alternativa embutida: "link público" via **e4mc** (broker e relays públicos `*.e4mc.link`, QUIC) — 
  `src-tauri/crates/core/src/server_share/`, `client-mod/e4mc-bridge`.

### Server plugin (`server-plugin/`) — "Cubiq Server Rules"

- Plataformas: Spigot/Paper/Purpur/**Folia** 1.8.8+, BungeeCord/Waterfall, Velocity, Sponge, e mods de servidor
  Fabric/NeoForge/Forge (`server-plugin/README.md`).
- Protocolo: o client envia `hello` em `cubiqclient:hello` (`Cubiq|Hello` em ≤1.12); o servidor responde em
  `cubiqclient:rules` com JSON ≤32 KiB, ex.:
  `{"v":1,"modules":{"minimap":{"enabled":false},"zoom":{"settings":{"factor":{"max":4.0}}}},"message":"PvP world"}`.
- Config YAML: módulos forçados on/off, settings travados ou limitados (min/max), por mundo ou por servidor de
  proxy, mensagem ao jogador, política `missing-client` (ignorar/avisar/kick), permissão e lista de bypass.
- Lógica em `server-plugin/common/` (`RulesEngine`, `RuleSet`, `ModuleIds`, `MissingClientPolicy`).
- **Dados:** só o hello (identificação/versão do client) e o conjunto de regras. Nenhum dado pessoal.

### Cubiq API (fora do repo)

Recebe, com consentimento: UUID, nome, capa escolhida, amigos, presença (a cada 60 s; servidor só se o jogador
permitir), mensagens de chat e imagens, denúncias, sincronização de guarda-roupa/configs. Autenticação pelo
`join` do session server da Mojang — **o token Minecraft nunca chega ao servidor Cubiq**. Hospedado atrás de
Cloudflare (`PRIVACY.md`).

---

## 7. Avaliação para o Ligeirinho

### Pontos fortes

- Núcleo Rust independente de UI, bem testado, com segurança pensada (webview sem permissões, CSP, allowlist de
  hosts, `is_safe_id`, tokens criptografados por SO, verificação de hash em tudo).
- Instalação de Forge/NeoForge sem rodar o instalador oficial — rápida e offline depois da primeira vez.
- Login Microsoft correto (PKCE loopback + device code, checagem de posse) e documentação do processo de aprovação.
- Client-mod com **Stonecutter** cobrindo 1.8.9 → 26.x a partir de poucas árvores, `common/` sem Minecraft.
- Canal de atualização do mod separado e assinado; contrato launcher↔mod por arquivo/env, simples e seguro.
- Ética de fair play explícita, server-plugin para donos de servidor, privacidade exemplar (sem telemetria).
- Boost: vanilla "turbinado" transparente, com opção de vanilla puro.

### Pontos fracos

- **Sem macOS desktop** (requisito do Ligeirinho).
- Escopo gigantesco para um projeto solo (mobile, clipes, chat, loja, criadores, Halloween, modo feira "Messe"…):
  difícil de manter e de entender; muito código alemão (comentários e nomes de módulos).
- Árvores legadas com cópia manual de `common/`; 1.7.10/1.13.2 com funções faltando.
- Backend de serviços (amigos, capas, cosméticos) **não é open source** neste repo — não dá para reaproveitar.
- Instalador Windows sem assinatura de código.
- "Team bypass" das regras de servidor.

### O que vale reaproveitar como ideia

1. Arquitetura **núcleo Rust + camada Tauri fina + webview sem permissões**.
2. Pipeline de preparo em etapas com progresso (`prepare.rs`) e downloads verificados com allowlist.
3. Runtime Java da Mojang (sem depender de Adoptium) e flags de JVM ajustadas por versão de Java/RAM.
4. Processo do jogo desacoplado e reencontrado após reiniciar o launcher.
5. Contrato launcher↔mod: arquivo de tema/idioma na instância, `-D` com URL da API, socket local com HMAC para
   recursos ao vivo (FPS, clipes). **Nunca** passar token pelo socket.
6. Login do mod nos serviços próprios via `challenge` + `session/join` da Mojang (sem expor tokens).
7. Stonecutter para multi-versão; `common/` sem Minecraft; HUD com âncora + offset; perfis de HUD; UI só com
   retângulos.
8. Otimizações: embutir por jar-in-jar só mods MIT/LGPL fixados por hash; baixar Sodium etc. do Modrinth.
9. Server-plugin com canal `hello`/`rules` (sem bypass de equipe) — diferencial para servidores PvP brasileiros.
10. Canal de atualização assinado separado para o mod; release automática com notas por arquivo em `changes/`.
11. `docs/microsoft-sign-in.md` e `PRIVACY.md` como modelos de documentação.
12. Import de outros launchers (Lunar, Badlion, Prism, CurseForge…) para reduzir atrito de adoção.

### Riscos

- **Licença:** copiar qualquer código torna o componente GPL-3.0. Decidir a licença do Ligeirinho antes de olhar
  código em detalhe; se não for GPL, escrever do zero (idealmente sem copiar estrutura linha a linha).
- **Aprovação Microsoft:** a primeira app do Cubiq foi reprovada; sem app aprovada ninguém loga. Planejar cedo.
- **Marca/termos:** usage guidelines da Mojang (nome não pode conter "Minecraft"; cosméticos pagos têm regras).
- **Licenças de mods:** Sodium (PolyForm Shield) e Entity Culling não podem ser simplesmente embutidos; CurseForge
  exige chave e respeito ao bloqueio de terceiros.
- **Anticheat:** módulos como freelook, minimapa, Auto-GG e animações 1.7 são proibidos em alguns servidores;
  um client PvP precisa de política de fair play e de algo como o server-plugin desde o início.
- **Infraestrutura:** cosméticos, amigos e relay exigem backend próprio, custo e moderação (chat, imagens → LGPD).
- **Manutenção multi-versão:** cada versão nova do Minecraft quebra mixins; o Cubiq cobre ~60 builds — o Ligeirinho
  deve começar com poucas versões (ex.: 1.8.9 + 1.21.x) e crescer.
