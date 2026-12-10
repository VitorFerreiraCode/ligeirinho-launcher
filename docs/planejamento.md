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

**Melhorias de uso (escolhidas em 07/12/2026)**
- **Continuar jogando:** a tela inicial mostra o último servidor ou mundo; um clique e o jogo já entra nele.
- **Primeira execução guiada:** login, detecção do PC, RAM e preset sugeridos, escolha do modpack.
- **Bandeja e atalhos:** minimizar para a bandeja ao jogar, abrir com o sistema, atalho na área de trabalho por instância.
- **Atalhos de teclado:** Ctrl+K para busca rápida (instâncias, servidores, configurações), Enter para jogar.
- **Instâncias próprias:** criar, duplicar e renomear com ícone, com versão e loader livres.
- **Backup de mundos:** automático antes de atualizar, restaurar com um clique.
- **Exportar e compartilhar:** `.mrpack` ou código para um amigo importar igual.
- **Verificar e reparar:** confere os arquivos do jogo e baixa de novo o que estiver corrompido.
- **Downloads mais rápidos:** paralelos, retomam se a conexão cair, cache compartilhado entre instâncias.
- **Java e GPU certos:** flags de JVM por versão e a placa dedicada forçada em notebooks (Linux e Windows).
- **Visualizador de logs:** filtro, cores, busca e envio do log por link ao pedir ajuda.
- **Verificação de mods:** checar os mods baixados contra malware conhecido (ex.: fractureiser) antes de abrir o jogo.

**Depois do MVP**
- Mods, resource packs e shaders do Modrinth; mods Forge do próprio usuário na 1.8.9
- Modo "Boost": mods de desempenho baixados na hora (Sodium, Lithium, FerriteCore, ImmediatelyFast, EntityCulling)
- Lista de servidores dos amigos com ping e jogadores online, entrar com um clique
- Cosméticos com preview 3D e editor de capa
- Amigos online, notícias, Discord Rich Presence
- **Discord Rich Presence (detalhe):** o launcher fala com o Discord pelo IPC local (crate MIT) e o mod informa o estado por um socket local. Mostra "No launcher", "Jogando PvP clássico", o servidor (ex.: Hypixel, com opção de esconder), o tempo de jogo e o logo do Ligeirinho, com um botão "Baixar Ligeirinho". Se o Discord não estiver aberto, nada acontece.
- Importar instâncias de Prism, Modrinth App, CurseForge e launcher oficial
- **Gerenciador de skins:** biblioteca de skins, trocar a skin da conta pela API oficial da Mojang, preview 3D
- **Galeria de prints:** ver as screenshots do jogo, copiar, apagar e gerar link para compartilhar
- **Desempenho e ajuda:** benchmark de FPS, preset automático para PC fraco e assistente de crash que explica o problema em português
- **Chat entre amigos:** mensagens no launcher e dentro do jogo, com notificações
- **Notícias e eventos:** aba de novidades, eventos (Carnaval, Festa Junina) e drops de cosméticos temáticos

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

Situação em 07/12/2026. O mod in-game é fechado e tem plano próprio no repositório privado (decisão 0013); aqui ele aparece só como uma linha.

| Fase | Entrega | Situação |
|---|---|---|
| **0. Fundação** | repositório, licenças, identidade visual, layout | ✅ |
| **1. Launcher MVP** | núcleo Rust, instalar e abrir 1.8.9 Forge e 26.x Fabric, login Microsoft, JOGAR com progresso e log | ✅ (falta testar o login real, depois da aprovação) |
| **1.5. Offline permitido** | jogar sem internet só depois de entrar uma vez com uma conta que tem o jogo (como no Prism Launcher) | ✅ (10/12, 0.0.3): sem internet ou com o login da Microsoft/Mojang fora do ar (5xx, 429), abre com a conta guardada; aviso no log e "Offline" no topo |
| **2. Mod MVP** (repositório privado) | menus e cosméticos, painel do Right Shift, editor de HUD, módulos de PvP, depois a camada Fabric 26.x | ✅ na 1.8.9 (HUD, painel, PvP, visual, utilidades, Boost FPS, cosméticos, telas minimalistas); falta a camada Fabric |
| **3. Distribuição** | API no Railway; o launcher baixa o mod fechado com versão e hash; atualização automática assinada; site de download; builds de Linux, Windows e macOS na CI | código pronto (09/12, decisão 0020): download obrigatório do client, updater, CI de release nos 3 sistemas, API e CI do mod (repositório privado), site (`ligeirinho-site`). Falta subir no Railway e cadastrar os segredos |
| **4. Launcher completo** | configurações salvas (RAM, resolução, JVM), tela Instâncias, jogo independente do launcher, inglês, relatório de crash opcional e página de privacidade (LGPD); primeira execução guiada, "continuar jogando", bandeja e atalhos, Ctrl+K; downloads paralelos com retomada e cache compartilhado, flags de JVM por versão e GPU dedicada em notebooks, visualizador de logs com link, verificar e reparar | |
| **5. Conteúdo** | Modrinth, Boost de desempenho, mods do usuário na 1.8.9; instâncias próprias (criar, duplicar, ícone), backup de mundos antes de atualizar, exportar e compartilhar (.mrpack ou código), verificação de mods contra malware conhecido | tela Mods e conteúdo ✅ (08/12): busca no Modrinth com dependências, Boost equilibrado (7 mods que não mudam o visual + G1 ajustado + simulação 8 e biomas 1), ligar/desligar/remover, arrastar arquivos; shaders com Iris. Instâncias próprias ✅ (criar Fabric/Forge antigo/Vanilla, renomear, duplicar, apagar), modpacks ✅ (instalar do Modrinth, importar e exportar .mrpack; só Fabric). Faltam CurseForge (precisa de chave da API), atualizações em lote, ícone por instância, importar de outros launchers e a checagem de malware. Backup de mundos ✅ (09/12: automático no JOGAR, manual, restaurar) |
| **6. Social e servidores** | amigos online no launcher e no jogo, convite para party e servidor, Discord Rich Presence; lista curada de servidores BR com ping, entrar com um clique e regras de mods por servidor | amigos (pedido, lista, online e o que jogam) ✅, Discord Rich Presence ✅ e presença pelo estado do mod ✅ (09/12, decisão 0021). Faltam amigos dentro do jogo, convites e a lista de servidores |
| **7. Treino e competição** | treino de CPS e de mira offline, estatísticas de combo e reach, torneios e ranking entre amigos | |
| **8. Ligeirinho+ e loja** | assinatura mensal e loja de cosméticos avulsos, Pix + cartão, presentes, cargo no Discord. Todo o PvP e a HUD seguem grátis; sem vantagem no jogo e dentro das Usage Guidelines da Mojang | |
| **9. Launcher+** | gerenciador de skins, galeria de prints, benchmark, preset para PC fraco e assistente de crash em português | |
| **10. Comunidade** | chat entre amigos (launcher e jogo), aba de notícias e eventos com drops temáticos | |
| **11. Extras** | minimapa, plugin de regras para servidores | |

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

- **Client ID do Azure:** você ainda não me passou. Ele entra no build pela variável `LIGEIRINHO_MSA_CLIENT_ID` do GitHub Actions.
- **Aprovação da Mojang:** pedido de 07/12/2026. Depois dela vem o teste real do login.
- **Teste no Windows:** um amigo testa o `.exe` da CI.
- **Assinatura de código** no Windows e conta Apple Developer: só depois do MVP.
- **Modo streamer e clipes:** fora do plano por enquanto (escolha de 07/12/2026).

## 9. Planos futuros

- **Entrar no servidor do Discord nos primeiros passos** (pedido de 10/12/2026): ✅ feito na 0.0.24. Passo "Comunidade" em `GuiaInicial.vue`, com o convite `discord.gg/S6rpXw4njK` (fixo no núcleo, comando `abrir_discord`); o "Próximo" só libera depois de abrir o convite. O convite também está no menu lateral, em Configurações → Discord e amigos e em Servidores. Para saber se a pessoa entrou mesmo, só com login pelo Discord (fica para depois).
