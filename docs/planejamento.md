# Planejamento — Ligeirinho Launcher

Versão 1 · 07/12/2026 · decisões em `docs/decisoes.md`, análises em `docs/analise/`

## 1. Visão

Launcher de Minecraft: Java Edition para **Linux, Windows e macOS**, com um client próprio dentro do jogo (HUD, zoom, cosméticos), no estilo Lunar/Badlion. Feito para **o Vitor e os amigos**, com código aberto (GPL-3.0).

Princípios:
- **Fair play:** nada que dê vantagem (reach, hitbox, auto-click, x-ray). Servidores podem desligar módulos (como a Apollo da Lunar).
- **Sem anúncios e sem telemetria.** Recursos online só ligam com consentimento.
- **Leve:** app pequeno (Tauri), bom em PC modesto, Java certo baixado sozinho.
- **Em português**, com inglês como segunda língua.

## 2. Arquitetura

Monorepo:

```
ligeirinho-launcher/
├── app/                 interface do launcher (Nuxt 4 SPA, Vue 3)
├── src-tauri/           app Tauri 2 + núcleo em Rust (crates/core)
├── mod/
│   ├── common/          lógica do client sem Minecraft (módulos, config, HUD, cosméticos) — Java 8
│   ├── forge-1.8.9/     camada Forge 1.8.9 (architectury-loom da Essential, Java 8)
│   └── fabric/          camada Fabric 26.x (Loom, Java 21+)
├── backend/             Cloudflare Worker (cosméticos, capas, amigos) — D1 + KV
├── branding/            logos, ícones, paleta
└── docs/
```

Como as partes conversam:
1. O **launcher** faz login Microsoft, baixa o jogo, o loader e o Java, instala o mod certo e inicia o jogo.
2. O **mod** lê a sessão com que o jogo foi iniciado; não faz login próprio.
3. O **backend** reconhece o jogador pelo `join`/`hasJoined` da Mojang, então nenhum token chega ao nosso servidor.

## 3. De onde vem cada parte

Todas as referências são GPL-3.0, exceto o ezclient (MIT). Como somos GPL, podemos reaproveitar código mantendo os avisos de copyright (arquivo `NOTICE`). Nomes e logos das referências não são usados.

| Parte | Base principal | Também aproveitar |
|---|---|---|
| Núcleo do launcher (Rust): versões, libraries, assets, Java, Fabric/Forge, linha de comando, processos | Cubiq `src-tauri/crates/core` | — |
| Login Microsoft (PKCE + device code, tokens no chaveiro do SO) | Cubiq `auth/microsoft.rs` | fluxo e mensagens de erro do ezclient |
| Interface do launcher | Cubiq `app/` (Nuxt) | layout próprio (etapa de identidade visual) |
| Modrinth, import/export `.mrpack` | Cubiq | checagem de Iris do ezclient |
| Atualização automática assinada | Cubiq (Tauri updater + minisign) | — |
| Mod: núcleo `common` + camadas por versão | Cubiq `client-mod/common` e `client-mod/legacy` (Forge 1.8.9) | estrutura `core`/`platform` e enum `Feature` do coolclient |
| Mod: lista de módulos, HUD com 9 âncoras e snapping, temas | coolclient (102 módulos) | checklist do FrostClient |
| Mod: UI com shaders (cantos arredondados, vidro fosco) | coolclient `shape.fsh` | — |
| Cosméticos (modelos Blockbench vindos do servidor) | coolclient | preview 3D e editor de capa do ezclient |
| Backend de cosméticos e amigos | ezclient `backend/` (Cloudflare Worker) | regras de privacidade do coolclient |
| Regras de servidor (desligar freelook etc.) | `ServerRules` do coolclient | plugin do Cubiq e a Apollo como referência |
| Segurança de release (CI, SHA-256, provenance) | coolclient `SECURITY.md` | — |

## 4. Launcher — funcionalidades

**MVP**
- Login Microsoft com várias contas (troca rápida)
- Duas instâncias prontas: **1.8.9 Forge** e **26.x Fabric**, com o mod Ligeirinho instalado sozinho
- Download do jogo, libraries, assets e Java da Mojang, com checagem de hash
- Botão JOGAR, barra de progresso e log ao vivo; o jogo continua aberto se o launcher fechar
- Configurações: RAM (sugerida conforme o PC), resolução, argumentos JVM, pasta do jogo
- Português e inglês
- Linux (AppImage/deb), Windows (instalador) e macOS (.dmg)

**Depois do MVP**
- Mods, resource packs e shaders do Modrinth; mods Forge do próprio usuário na 1.8.9
- Modo "Boost": mods de desempenho baixados na hora (Sodium, Lithium, FerriteCore, ImmediatelyFast, EntityCulling)
- Lista de servidores dos amigos com ping e jogadores online, entrar com um clique
- Cosméticos com preview 3D e editor de capa
- Amigos online, notícias, Discord Rich Presence
- Importar instâncias de Prism, Modrinth App, CurseForge e launcher oficial

## 5. Client in-game — funcionalidades

**MVP (as duas versões)**
- Menu do client (Right Shift) com categorias, busca e configurações por módulo
- Editor de HUD: arrastar, redimensionar, snapping, perfis
- HUD: FPS, CPS, keystrokes, ping, coordenadas, direção, armadura, efeitos de poção, relógio, memória, servidor
- PvP (só exibição): contador de combo, alcance do último golpe, indicador de vida do alvo, hit color
- Zoom com scroll, toggle sprint/sneak, freelook (desligável pelo servidor), mira personalizada, fullbright
- Menu principal e tela de carregamento próprios
- Regras de servidor: lista local de servidores que pedem módulos desligados (ex.: freelook no Hypixel)

**Depois do MVP**
- Cosméticos visíveis entre amigos (capa, asas, chapéu…) via backend
- Minimapa e waypoints (só chunks carregados), motion blur, temas
- Screenshot com upload, modo streamer (esconde IP, nicks e coordenadas)
- Canal de regras para servidores (plugin Paper/Velocity)

## 6. Fases

| Fase | Entrega |
|---|---|
| **0. Fundação** | Repositório, CI, `NOTICE` de atribuição; **identidade visual e layout do launcher** (próxima etapa) |
| **1. Launcher MVP** | Núcleo Rust adaptado do Cubiq, login Microsoft (depende da aprovação da Mojang), instalar e iniciar 1.8.9 Forge e 26.x Fabric |
| **2. Mod MVP** | `common` + Forge 1.8.9 + Fabric 26.x com os módulos do MVP e o editor de HUD |
| **3. Distribuição** | Builds de Linux, Windows e macOS na CI, atualização automática assinada |
| **4. Conteúdo** | Modrinth, Boost de desempenho, mods do usuário na 1.8.9 |
| **5. Online** | Backend de cosméticos e amigos, lista de servidores, Discord RPC |
| **6. Extras** | Minimapa, modo streamer, plugin de regras para servidores |

## 7. Riscos e pontos de atenção

- **Aprovação da Mojang:** pedido enviado em 07/12/2026. Até sair, o login responde 403. Podemos desenvolver o resto em paralelo.
- **macOS:**
  - O Cubiq não publica build para Mac, então esse trabalho é nosso.
  - Sem conta Apple Developer (US$ 99/ano), o app não é notarizado e os amigos precisam liberar na primeira abertura.
  - A 1.8.9 usa LWJGL 2, que não tem versão nativa para Apple Silicon. É preciso trocar as bibliotecas nativas (como faz o Prism) ou rodar via Rosetta.
- **Windows:** sem assinatura de código, o SmartScreen mostra um aviso. Para uso entre amigos isso é aceitável no começo.
- **Forge 1.8.9 + OptiFine:** compatibilidade dos nossos hooks com OptiFine e Patcher precisa de teste. Preferir eventos do Forge e evitar `@Overwrite`, como faz o Cubiq.
- **26.x acompanha a Mojang:** cada versão nova pode quebrar a camada Fabric. O núcleo `common` limita o estrago.
- **Licenças de mods de terceiros:** Sodium e outros não podem ir embutidos; são baixados do Modrinth na hora.
- **Marca:** "Minecraft" só como termo secundário e aviso obrigatório "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT".

## 8. Pendências

- Identidade visual: nome curto, mascote/ícone, paleta, tipografia, tom
- Layout do launcher (telas: início, instâncias, contas, configurações, conteúdo, cosméticos)
- Hospedagem do backend (Cloudflare grátis, como o ezclient?) e domínio
- Conta Apple Developer e assinatura de código no Windows: agora ou depois?
- Prioridade dos módulos dentro do MVP
