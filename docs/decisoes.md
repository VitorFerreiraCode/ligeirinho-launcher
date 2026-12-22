# Decisões — Ligeirinho Launcher

## 0001 — Versões do Minecraft (07/12/2026)
Lançamento com **1.8.9** (PvP clássico) **+ uma versão moderna** (1.21.x, a definir qual).

## 0002 — Público (07/12/2026)
Uso **privado/comunitário: o Vitor e os amigos**. Sem loja nem monetização por enquanto. Backend leve (estilo self-hosted do ezclient).

## 0003 — Licença (07/12/2026)
Código **aberto, GPL-3.0**. Com isso podemos reaproveitar código das referências GPL (Cubiq, coolclient, FrostClient), mantendo os avisos de copyright, e do ezclient (MIT), mantendo o aviso MIT. Nomes e logos das referências não são usados.

## 0004 — Stack do launcher (07/12/2026)
**Tauri 2 + Rust** no núcleo, interface web (framework a definir).

## 0005 — Pedido de aprovação do login Microsoft (07/12/2026)
App **Ligeirinho Launcher** registrado no Azure (conta pessoal, contas pessoais Microsoft, redirect `http://localhost/login`, fluxos de cliente público ativados) e formulário https://aka.ms/mce-reviewappid **enviado em 07/12/2026**. Revisão semanal, prazo de uma semana ou mais. Não reenviar. Passo a passo em `docs/login-microsoft.md`.

## 0006 — Versão moderna (07/12/2026)
A versão moderna é **a mais recente (26.x)**, com Fabric, acompanhando cada lançamento da Mojang.

## 0007 — Base do mod 1.8.9 (07/12/2026)
**Forge 1.8.9**, para rodar junto com os mods Forge clássicos de PvP (lacuna da Lunar). Build moderno como o do Cubiq (`client-mod/legacy`: architectury-loom da Essential + Java 8), sem ForgeGradle 2.

## 0008 — Framework da interface (07/12/2026)
**Vue 3 / Nuxt 4** (SPA dentro do Tauri), como o Cubiq, para reaproveitar telas e componentes.

## 0009 — Repositório público (07/12/2026)
Repositório público `VitorFerreiraCode/ligeirinho-launcher` (GPL-3.0), usado como site no pedido à Mojang. `referencias/` fica fora do git.

## 0010 — Identidade visual: direção inicial (07/12/2026)
- Estilo: **esportivo veloz** (linhas inclinadas, rastros de movimento, tipografia itálica forte).
- Cores: **preto + roxo**.
- Símbolo: **gato preto "minecraftizado"** (em blocos/pixel), mascote original. Evitar qualquer referência ao Speedy Gonzales (o nome "Ligeirinho" é o dele no Brasil): nada de rato nem sombrero.
- Tema: **só escuro**.

## 0011 — Identidade visual: escolhas da rodada 1 (07/12/2026)
- Logotipo: **esportivo** — "LIGEIRINHO" em Saira itálica 900 com três faixas de velocidade inclinadas (roxo, lilás, quase branco).
- Paleta: **Roxo elétrico** — fundo #0B0912 · superfície #15121F · roxo #7C3AED · lilás #A78BFA · claro #EDE9FE.
- Tipografia: Saira itálica (títulos) + Inter (texto).
- Mascote: **gato preto 3D em blocos** (estilo Minecraft, isométrico) — em desenvolvimento na rodada 2.
- A tela inicial da rodada 1 agradou como direção.

## 0012 — Mascote aprovado (07/12/2026)
**Gato preto 3D em blocos** (isométrico, estilo mob do Minecraft): olhos lilás com pupila em fenda, orelhas roxas por dentro, nariz lilás, rabo em pé. Ícone do app = cabeça 3D sobre roxo #7C3AED. Gerador em `branding/rodada-2/gerar-gato-3d.py`. Próximo: telas do launcher (instâncias, conteúdo, cosméticos, contas, configurações).

## 0013 — Mod in-game fechado, em repositório privado (07/12/2026)
O mod Ligeirinho (HUD de PvP, menus e cosméticos dentro do jogo) **não é open source**. Ele fica no repositório privado `VitorFerreiraCode/ligeirinho-client`, clonado em `client/` (fora do git deste repositório). O launcher continua GPL-3.0 e baixa o mod como qualquer outro arquivo do modpack. Consequências:
- No mod só entra código nosso ou com licença permissiva (o ezclient, MIT, com o aviso de copyright mantido).
- O client do Cubiq e o coolclient (GPL-3.0) e o FrostClient (LGPL/GPL) servem só de referência de ideias e de comportamento, nunca de código.
- `mod/` e `backend/` saem do monorepo descrito em `planejamento.md` e vão para o repositório privado.

## 0014 — Cosméticos visíveis entre usuários do Ligeirinho (07/12/2026)
Os cosméticos ficam visíveis para todos que usam o Ligeirinho, por meio de um backend em **Cloudflare Workers** (D1 + R2), que fica no repositório privado. Por enquanto tudo é grátis, mas cada item já nasce com dono, para dar ou vender depois. A aba **Cosméticos** do launcher usa o mesmo editor do jogo, com preview 3D do boneco e a skin do jogador.

## 0015 — Modo offline permitido (07/12/2026)
Não há contas offline nem modo pirata em builds distribuídos. Jogar sem internet só vale depois que a pessoa entrou uma vez com uma conta Microsoft que tem o Minecraft, como no Prism Launcher. A sessão offline de desenvolvimento existe só em builds de debug.
- **Feito (10/12/2026, 0.0.3):** `Contas::sessao` usa o token guardado quando a renovação falha por falta de rede ou por serviço fora do ar (`Erro::ServicoFora`, 5xx e 429). A sessão sai com `offline: true` se o token já venceu; o launcher avisa no log, e o topo mostra "Offline" sem internet. Login expirado de verdade (refresh recusado) continua pedindo para entrar de novo.

## 0016 — Próximos passos e escopo extra (07/12/2026)
- **Ordem:** offline permitido → painel do mod e HUD (C3/C4) → distribuição → launcher completo.
- **Extras no plano:** social (amigos, party, Discord RPC), servidores BR, treino e competição.
- **Fora do plano por enquanto:** modo streamer e clipes.
- **Endereços:** grátis por enquanto, com a API em `*.workers.dev` e o site no GitHub Pages. Dá para trocar por domínio próprio sem refazer nada.
- **Monetização:** assinatura apoiador mensal paga com Pix, com cosméticos exclusivos e destaque no nick, sem vantagem no jogo.

## 0017 — Mais funcionalidades no plano (07/12/2026)
- **Jogo:** ajustes visuais, sons e hit marker, ajudas de minigame (Bedwars e Skywars). Detalhes no plano do mod (decisão 0005 de lá).
- **Cosméticos:** emotes, pets, capa própria (com moderação) e insígnias no nick.
- **Launcher:** gerenciador de skins, galeria de prints, desempenho e ajuda (benchmark, preset para PC fraco, assistente de crash em português). Fase 9.
- **Online:** chat entre amigos e aba de notícias e eventos. Fase 10.
- **Fora do plano por enquanto:** waypoints, packs de PvP, voice chat e perfil público.

## 0018 — Melhorias do launcher (07/12/2026)
- **Uso:** continuar jogando, primeira execução guiada, bandeja e atalhos, Ctrl+K. Fase 4.
- **Técnico:** downloads mais rápidos, Java e GPU certos, visualizador de logs, verificar e reparar. Fase 4.
- **Instâncias:** instâncias próprias, backup de mundos, exportar e compartilhar, verificação de mods. Fase 5.
- **Fora por enquanto:** canal beta, espanhol, controle/Steam Deck e opções extras de acessibilidade.

## 0019 — Grátis e premium (07/12/2026)
O launcher e todas as funções do mod (HUD, PvP, utilidades, desempenho) são grátis para sempre. O premium é só visual, nuvem e conveniência: assinatura **Ligeirinho+** e loja de cosméticos avulsos, pagos com Pix ou cartão. Há coleções grátis e itens de eventos grátis. Sem moedas virtuais e sem caixas de sorte. Os detalhes comerciais ficam no repositório privado do client.

## 0020 — Client obrigatório, atualização automática e nuvem (09/12/2026)
Escolha inicial: a nuvem iria para o Railway. A hospedagem atual usa Render (API) e Neon (banco), conforme `client/docs/nuvem.md`; o mod é baixado pelo launcher por código, em segundo plano e de forma obrigatória; os instaladores ficam nos releases do GitHub.
- **Ligeirinho Client:** `crates/core/src/client_mod.rs`. Ao abrir o launcher e no JOGAR do PvP clássico, lê o manifesto da API (`LIGEIRINHO_API_URL`), baixa o jar do canal (`LIGEIRINHO_CANAL`, padrão `alpha`), confere o SHA-256 e copia para `mods/ligeirinho.jar`, apagando outros jars do Ligeirinho. Sem internet, usa o último jar conferido.
- **Atualização do launcher:** plugin updater do Tauri, assinado (chave pública no `tauri.conf.json`; a privada fica fora do repositório e no segredo `TAURI_SIGNING_PRIVATE_KEY`). O aviso aparece no topo do launcher; os comandos ficam no núcleo, sem dar permissão de plugin ao webview.
- **Release:** `.github/workflows/release.yml`, tag `v*` → rascunho de release com Windows, Linux (AppImage e .deb) e macOS (Intel e Apple Silicon) e o `latest.json`. Não marca pré-release, porque o updater lê `/releases/latest`.
- **Configurações:** memória (automática ou fixa), resolução, tela cheia, o que fazer quando o jogo abre (manter, minimizar, esconder) e argumentos do Java (`<dados>/config.json`, `crates/core/src/config.rs`).
- Plano da nuvem no repositório privado (`client/docs/nuvem.md`).

## 0021 — Backup de mundos, amigos e Discord Rich Presence (09/12/2026)
- **Backup de mundos:** `crates/core/src/backup.rs`. Zip em `<dados>/backups/<instância>/<mundo>/<AAAAMMDD-HHMMSS>-<motivo>.zip`, fora da instância. Automático no JOGAR (é quando client e mods se atualizam): só mundos que mudaram desde o último backup, no máximo um por dia, ficam os 10 últimos automáticos; os manuais nunca somem sozinhos. Restaurar extrai ao lado e troca no fim, guardando antes o mundo atual num backup "antes-de-restaurar"; também recupera mundo apagado. Recusado com o jogo aberto. Tela **Mundos** e opção em Configurações.
- **Amigos:** rotas na API do Render (`client/api`, contrato em `client/docs/api.md`, "Amigos e presença"), com o mesmo login do desafio da Mojang que os cosméticos usam (`Cosmeticos::chamar`). Pedido pelo nick de quem já entrou no Ligeirinho; aceitar, recusar, remover. Tela **Amigos** e painel "Amigos online" no Início (atualiza a cada 30 s). Sem avatar de serviço de terceiros: a inicial do nick.
- **Presença:** a cada 5 s o launcher junta "no launcher" ou "jogando <instância>" com `<instância>/ligeirinho/estado.json` do mod (menu, um jogador ou servidor). Vai para os amigos (`PUT /v1/eu/presenca` a cada 30 s ou quando muda; offline depois de 90 s sem sinal) e para o Discord.
- **Discord Rich Presence:** crate `discord-rich-presence` (MIT), IPC local numa thread própria, reconecta a cada 20 s se o Discord não estiver aberto. Id do aplicativo em `LIGEIRINHO_DISCORD_ID` (compilação; sem ele fica desligado), imagem `logo` cadastrada no portal do Discord, botão "Baixar o Ligeirinho" (`LIGEIRINHO_SITE_URL`). Opções em Configurações: mostrar no Discord e mostrar o servidor (vale também para os amigos).

## 0022 — Versão por etapa e launcher completo, parte 1 (10/12/2026)
- **Versões:** cada etapa concluída sobe a versão do projeto que mudou (`0.0.N` no pré-alpha). Lista em `docs/etapas.md`.
- **Offline permitido (0.0.3):** ver decisão 0015.
- **Continuar jogando (0.0.5):** `instancias::registrar_inicio`/`registrar_tempo` gravam `jogado-ligeirinho.json` na pasta da instância (última vez e tempo total). O Início mostra as 4 jogadas por último, já com a mais recente escolhida, e "há 2 h · 1 h 15 min"; o resto fica em Instâncias. A cópia de uma instância começa sem histórico.
- **Ctrl+K (0.0.5):** paleta com jogar qualquer instância, ir para qualquer tela, fechar o jogo e buscar no Modrinth (`/conteudo?busca=`). Também abre pelo botão "Ir para…" do menu.
- **Bandeja e atalhos (0.0.6):** `src-tauri/src/bandeja.rs`. Ícone na bandeja com Abrir, Jogar (continuar), Fechar o jogo e Sair; clique esquerdo abre a janela. Fechar a janela esconde na bandeja (opção `bandeja`, ligada por padrão). "Criar atalho na área de trabalho" no menu de cada instância: `.desktop` no Linux (com `$APPIMAGE` quando é AppImage e ícone copiado para a pasta de dados), `.lnk` por PowerShell no Windows, `.command` no macOS. O atalho chama `--jogar <id>`; com o launcher já aberto, o plugin single-instance entrega o pedido para ele.
- **Primeira execução guiada (0.0.7):** `GuiaInicial.vue`, quatro passos (boas-vindas com o aviso da Mojang, conta Microsoft, opções principais, onde jogar). Aparece até `guiaConcluido` ficar verdadeiro na config; "Pular" também conta.
- **Logs (0.0.8):** tela `/logs` (Ctrl+K, menu da instância e link no log do Início). Sessão ao vivo, `logs/*.log`, `logs/*.log.gz` e `crash-reports/*.txt` (`crates/core/src/logs.rs`), filtro, "só erros e avisos", copiar. "Gerar link" publica no mclo.gs só depois de confirmar num modal; antes, o núcleo tira o token (`--accessToken`), troca a pasta pessoal por `~` e esconde IPv4. Lê no máximo os últimos 2 MB.
- **Verificar e reparar (0.0.8):** `iniciar::reparar`. Refaz os natives, confere o SHA-1 de todos os assets do índice (o preparo normal só olha o tamanho) e força a conferência do Java (sem o marcador, o download pula os arquivos bons); bibliotecas e jar já são conferidos a cada início. Testado estragando um asset da 1.8: voltou com o hash certo. Recusa com o jogo aberto.
- **Downloads (0.0.9):** já eram 16 em paralelo com 3 tentativas. Agora continuam de onde pararam (`.baixando` + `Range`, SHA-1 do arquivo inteiro; servidor sem `Range` ou parcial estragado recomeça) e arquivos de instâncias com SHA-1 (mods, modpacks) ficam em `<dados>/cache/sha1/` por hardlink: a segunda instância com o mesmo mod não baixa nem ocupa espaço. "Limpar o que não é usado" em Configurações tira do cache o que não tem outro link (Linux e macOS; no Windows não apaga nada).
- **Java por versão, GPU e jogo independente (0.0.10):** Java 8 (até a 1.16) sem Boost e sem coletor escolhido pelo jogador abre com G1 ajustado (`iniciar::flags_por_versao`); do Java 17 em diante o G1 já é o padrão. Notebook com duas placas (`crates/core/src/gpu.rs`): no Linux, PRIME offload por variável de ambiente (NVIDIA proprietário ou `DRI_PRIME=1`); no Windows, preferência "alto desempenho" para o java(w).exe em `UserGpuPreferences`; opção `gpuDedicada`, ligada por padrão. "Sair" pela bandeja com o jogo aberto esconde tudo e só encerra quando o jogo fechar.
- **Crash e privacidade (0.0.11):** ao fechar com código de erro ou com crash report novo, o Início mostra "O jogo fechou com erro" com a causa em uma linha (`crates/core/src/crash.rs`: "Description" + exceção do relatório, ou a última exceção do log), abrir o arquivo e "Enviar relatório anônimo". Com `relatorioCrash` (desligado por padrão) vai sozinho para `POST /v1/crash` da API (sem nick nem UUID, log limpo, 90 dias). Tela `/privacidade`: o que vai para cada serviço, opções `online` e `relatorioCrash`, "Ver meus dados" (`GET /v1/eu/dados`, com download .json) e "Apagar meus dados da nuvem" (`DELETE /v1/eu`, desliga o `online` para a presença não recriar a conta). Rotas da API no repositório do client (docs/api.md).
- **Inglês (0.0.12):** tradução no estilo gettext, sem biblioteca: `t('texto em português')` (`app/composables/useIdioma.ts`) com a chave sendo o próprio português, `{nome}` para as partes que mudam e `_t()` para marcar textos guardados em dados. Dicionários por tela em `app/i18n/en/*.ts` (as chaves usadas em mais de uma tela ficam em `comum.ts`); o que faltar aparece em português em vez de quebrar. `pnpm i18n` (`scripts/i18n-faltando.mjs`) lista o que está sem tradução e as traduções sem uso. Idioma em Configurações (troca na hora, salvo no navegador do app); na primeira vez segue o sistema. As duas instâncias prontas têm nome traduzido (`nomeInstancia`); as do jogador ficam como ele escreveu. Ficam em português por enquanto: mensagens de erro do núcleo (Rust) e o menu da bandeja.
- **Mods em lote, importar e malware (0.0.13):** (1) `conteudo::atualizacoes` manda os SHA-1 do que veio do Modrinth numa chamada só (`POST /v2/version_files/update`, com loader e versão da instância) e a aba Instalados mostra "Nova: x" e "Atualizar tudo (N)" (`atualizar_todos` reaproveita o `instalar`, que já troca o arquivo antigo). Testado contra o Modrinth real (`--example atualizacoes`). (2) `crates/core/src/importar.rs` acha instâncias do Prism Launcher (inclusive Flatpak), MultiMC, CurseForge e do launcher oficial (`launcher_profiles.json`), cria uma instância do Ligeirinho com a mesma versão e loader e **copia** (sem hardlink, sem symlink) mods, resource packs, shaders, mundos, config, opções e servidores; a origem não muda. Quilt e NeoForge aparecem, mas com o motivo de não dar para importar. O webview só manda a pasta, que é procurada de novo no núcleo. (3) `crates/core/src/verificacao.rs`: "Verificar mods" procura a assinatura do estágio 0 do fractureiser em todas as classes (inclusive jar-in-jar), os arquivos que ele deixa no sistema, e marca o que o Modrinth conhece pelo hash ("Conferido no Modrinth") e o que não ("Origem desconhecida", não quer dizer perigoso). Sem falso positivo nos 158 jars baixados nesta máquina (`--example verificar`).
- **Servidores (0.0.14):** tela `/servidores` (no menu, na paleta e com cartão no Início). `crates/core/src/servidores.rs` faz o Server List Ping do próprio jogo (handshake + status: jogadores, versão, MOTD sem cores, ícone e latência, 5 s de limite) e segue o SRV `_minecraft._tcp` como o jogo (dependência `hickory-resolver`, só DNS do sistema). Lista = destaques do Ligeirinho (por enquanto só o Mush, testado: SRV → root.br.mush.com.br, 17 ms) + os que o jogador salva (`servidores-ligeirinho.json`). Só entra em destaque servidor que aceita conta original; a lista oficial deve vir da nuvem depois. "Entrar" abre a instância sugerida (1.8.x → PvP clássico, senão a de mesma versão ou a mais recente; o jogador troca no seletor) já conectando: `--quickPlayMultiplayer` quando o JSON da versão traz o Quick Play (1.20+), senão `--server/--port` (1.8.9). O endereço é validado no núcleo antes de virar argumento.
- **Ajustes do teste de 10/12 (0.0.15):** (1) o aviso "Duplicated imports Atualizacao" era o tipo da E11 com o mesmo nome do da atualização do launcher: virou `AtualizacaoMod`. (2) Todo `<select>` virou `components/Seletor.vue` (botão + lista no visual do launcher, teclado como num select): o select nativo abre com o visual do sistema (GTK no Linux) e não dá para estilizar. Não usar `<select>` em telas novas. (3) Memória em `components/BarraMemoria.vue`: barra de arrastar com marcas por GB, linha verde no recomendado e "Voltar para o automático"; o texto de argumentos do Java virou "Perfil do Java" (Padrão do Ligeirinho / Desempenho / Personalizado), e só o personalizado mostra o campo de texto. (4) Configurações com submenu de categorias (Geral, Jogo, Java e memória, Discord e amigos, Downloads e client, Privacidade, Sobre), uma por vez em `?secao=`. Obs.: não rodar `nuxt generate` com o `pnpm app:dev` aberto, os dois usam a pasta `.nuxt`.
- **Primeiros passos com três caminhos (0.0.16):** o passo "Onde jogar" tem PvP clássico, Mais recente e **Montar o meu modpack** (abre `/instancias?criar=1` e, ao criar, segue para `/conteudo?instancia=<nova>`), mais o link "Instalar um modpack do Modrinth". Configurações > Geral ganhou "Primeiros passos · Rever".
- **Mundos, último servidor e ícones (0.0.17):** Mundos lista os de **todas** as instâncias por padrão (`backup_mundos_todos`, filtro pelo `Seletor`, `?instancia=` também filtra), o jogado por último primeiro com o selo "Jogado por último", o nome de dentro do `level.dat` (`LevelName`, lido no gzip sem parser de NBT) e a foto `icon.png` (o jogo grava ao sair do mundo; sem ela, o ícone da instância). Último servidor: gravado em `ultimo-servidor-ligeirinho.json` ao "Entrar" pelo launcher ou quando o mod avisa (estado.json) que entrou num servidor; a tela Servidores mostra "Último servidor · Entrar de novo" na mesma instância. Início: ícone de cada servidor (favicon do ping) e cabeça da skin dos amigos; a tela Amigos também. Skin de outro jogador: `crates/core/src/skins.rs` pelo sessionserver da Mojang (só aceita textures.minecraft.net), cache de 6 h.
- **Atualização automática (0.0.18):** continua o updater assinado da decisão 0020 (GitHub Releases + `latest.json`, chave em `~/.tauri/ligeirinho-updater.key`), agora sem clique: procura ao abrir e a cada 4 h; achou e o jogo está fechado → aviso com contagem de 15 s ("Atualizar agora" / "Mais tarde") e depois baixa, instala e reabre; com o jogo aberto, espera o `jogo-estado` sair de rodando. "Mais tarde" vale só até a próxima abertura. No Windows o instalador roda em modo `passive`. Em desenvolvimento (`debug_assertions`) não procura.
- **Premium por keys (0.0.19, decisão 0023):** o Premium só vem de key `LIGE-XXXX-XXXX-XXXX-XXXX` (alfabeto sem 0/O/1/I/L). Níveis `beta` < `vitalicia` < `dev` < `admin` < `owner`; quem já tem só troca por uma de nível maior e a antiga fica "substituída". Ativar exige e-mail (fica ligado à key). A API (client/api, `src/premium.ts`, migração 0004) guarda só o SHA-256; admin gera/revoga até `dev`, admin e owner só o owner; a primeira de owner sai por `scripts/gerar-key.ts`. Tentativas de ativar contam no limite do login por IP. LGPD: aparece em `/v1/eu/dados`; apagar a conta tira o e-mail. No launcher, Configurações › Premium (`PainelPremium.vue`). Ainda não há benefício ligado ao nível: fica para quando os recursos Premium existirem.
- **Computadores, skin e placa de vídeo (0.0.20, decisão 0024):** a key Premium fica presa à conta do Minecraft (uuid do login); o e-mail virou opcional, só para contato. A conta do Ligeirinho fica em **até 2 computadores e um ativo por vez**: o token carrega o computador (`uuid.dispositivo.expira.assinatura`), entrar num derruba o outro (`401 sessao_em_outro_computador`) e o derrubado **não reentra sozinho** (senão os dois se derrubariam): mostra "Usar neste computador". No terceiro computador, a API responde `409 limite_dispositivos` e o launcher pergunta qual desconectar. Id do computador aleatório em `dispositivo-ligeirinho.json`, nome = hostname, também passado ao mod (`-Dligeirinho.dispositivo`, pedido ao chat dos mods no contrato). Vale para toda conta, não só Premium. Skin: Contas › "Skin do personagem" troca a skin pela API de perfil da Mojang (`api.minecraftservices.com/minecraft/profile/skins`), com aviso de que muda na conta oficial (minecraft.net); só funciona quando o login Microsoft estiver liberado. Placa de vídeo: sem caixa para marcar, sempre automático (Linux detecta pelas placas em /sys; Windows marca o Java para alto desempenho); Configurações › Jogo só mostra o que foi detectado.
- **Launcher mais leve (0.0.21):** medido no build de release (Linux, PSS, que divide as bibliotecas compartilhadas): **aberto e parado 274 MB e 0,1–0,2% de CPU; na bandeja 151 MB e 0,03%**. A maior parte é o WebKit e o GTK, não o nosso código (memória própria do processo: ~42 MB). Mudanças: (1) ir para a bandeja ou "esconder ao jogar" **destrói** a janela em vez de esconder (o processo de desenho do WebKit sai da memória) e ela é recriada ao voltar; o estado da partida e as últimas 1000 linhas do log ficam no núcleo (`jogo_agora`); o app só encerra por "Sair" (`RunEvent::ExitRequested` com código); (2) "Esconder o launcher" virou o padrão de "ao jogar" em instalações novas; (3) tokio com 2 threads de trabalho em vez de uma por núcleo (37 → 22 threads); (4) o cache HTTP do WebKit (ícones, skins) é apagado ao sair se passar de 64 MB. Já estavam bons: perfil de release (`opt-level = "s"`, LTO, `strip`, `panic = "abort"`, binário de 16 MB), frontend de 1,7 MB com o three.js só nas telas Cosméticos e Contas. No disco, o grosso é do próprio Minecraft (Java 337 MB, assets 587 MB, compartilhados entre instâncias).
- **Assinatura dos instaladores no beta (0.0.22, decisão 0025):** escolha do Vitor em 10/12: **Windows sem assinatura** (SmartScreen aparece até o arquivo ganhar reputação; SignPath grátis para open source ou certificado ficam para depois) e **macOS publicado sem conta da Apple**, só com assinatura ad-hoc (`signingIdentity: "-"`), com tutorial no site (`/instalar`: "Abrir Mesmo Assim" ou `xattr`). As atualizações seguem conferidas pela chave própria do updater. Roteiro de release e configuração do GitHub em `docs/release.md`. Site (a499077): página Como instalar, privacidade e termos atualizados (computadores, Premium por key, skin oficial, relatórios de erro).
- **Atualização no macOS (0.0.23):** a release v0.0.22 saiu sem `darwin-*` no `latest.json`, porque `bundle.targets` tinha `dmg` e não `app` (o pacote de atualização `.app.tar.gz` sai do alvo `app`). Quem instalou a 0.0.22 no Mac precisa baixar a 0.0.23 à mão uma vez; dali em diante atualiza sozinho.

## 0026 — Natal no launcher (22/12/2026)
- **Época:** de 1º/12 a 06/01, todo ano, pela data do computador (`app/lib/temporada.ts`, o mesmo período do menu do mod). Fora dela nada aparece, nem a opção.
- **Enfeites leves:** neve no destaque do Início, pisca-pisca na barra lateral e gorro de blocos no gato. A neve é CSS (só `transform`), para com o jogo aberto e com movimento reduzido no sistema. Desliga em Configurações, Geral (guardado no navegador do app, como o idioma).
- **Cartão do evento:** sai do catálogo da API, não da época. Mostra só os itens livres ou que a pessoa já tem, e some quando o evento acaba. Um evento novo aparece sem versão nova do launcher.
