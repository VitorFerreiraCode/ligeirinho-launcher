# Fase 1 — Launcher MVP

Objetivo: abrir o Ligeirinho, entrar com a conta Microsoft e jogar **1.8.9 Forge** e **26.x Fabric** com um clique, em Linux, Windows e macOS.

Base: núcleo Rust do Cubiq (GPL-3.0), portado **módulo a módulo** para o crate `ligeirinho-core`, e não copiado inteiro. O núcleo do Cubiq tem cerca de 110 mil linhas e os módulos dependem muito uns dos outros (instâncias puxam sincronização, hooks, clips…). Trazemos só o necessário, mantendo os avisos de copyright no topo de cada arquivo portado e no `NOTICE`.

## Marcos

| Marco | Entrega | Base no Cubiq |
|---|---|---|
| ✅ **M1. Esqueleto** | Tauri 2 + Nuxt 4 SPA, workspace Rust com `ligeirinho-core`, menu lateral e tela Início do layout aprovado, ícones do app, comando IPC de teste | `nuxt.config.ts`, `tauri.conf.json`, capabilities |
| ✅ **M2. Instalar e iniciar vanilla** | pastas de dados, downloads com hash e em paralelo, manifest e JSON de versão (regras por SO), assets, libraries e natives, Java da Mojang, linha de comando, processo do jogo com log | `paths`, `download`, `net`, `meta/*`, `java`, `prepare`, `launch`, `process` |
| ✅ **M3. Loaders** | Fabric para 26.x (API de metadados) e Forge 1.8.9 (instalador antigo, `install_profile` + universal) | `loaders`, `forge` |
| ✅ **M4. Login Microsoft** | código de dispositivo e navegador (PKCE), Xbox, XSTS, Minecraft, checagem de posse do jogo, tokens no chaveiro do SO | `auth/*` |
| ✅ **M5. Fluxo de jogar** | Início ligado ao núcleo: escolher versão, barra de progresso, log, jogo independente do launcher | `commands/*` |

Até a Mojang aprovar o app (pedido de 07/12/2026), os testes do M2 e do M3 usam uma **sessão de desenvolvimento offline**, disponível só em builds de debug. Builds de release exigem conta Microsoft com o jogo.

## Andamento

- **M1 (07/12/2026):** app Tauri abre com o layout aprovado; `info_app` mostra sistema, memória e pasta de dados.
- **M2 (07/12/2026):** `ligeirinho-core` baixa versão, bibliotecas, natives, assets, configuração de log e Java da Mojang, e inicia o jogo. Testado no Linux com a sessão offline de desenvolvimento:
  - **1.8.9:** 35 bibliotecas, 734 assets, Java 8 (`jre-legacy`), preparo em 8,5 s; abre até o menu principal.
  - **26.3:** 68 bibliotecas, 5142 assets, Java 25 (`java-runtime-epsilon`), preparo em 22 s; abre até a tela de boas-vindas.
  - Teste manual: `cargo run -p ligeirinho-core --example jogar -- 1.8.9` (com `--so-preparar` só baixa e mostra o comando).
- **M3 (07/12/2026):** `loaders.rs` instala o Fabric pela API de metadados (loader estável mais novo) e o Forge antigo pelo instalador (jar universal + bibliotecas com repositórios corrigidos e SHA-1 conferido). Testado:
  - **Forge 1.8.9** (11.15.1.2318, recomendado): FML carregou 3 mods e iniciou um mundo.
  - **Fabric 26.3** (Loader 0.20.1): 4 mods carregados, menu "Minecraft 26.3 (Modded)".
  - Teste manual: `cargo run -p ligeirinho-core --example jogar -- 1.8.9 forge` ou `-- 26.3 fabric`.
- **M5 (07/12/2026, feito antes do M4):** a tela Início chama o comando `jogar`; o núcleo envia os eventos `jogo-progresso`, `jogo-log` e `jogo-estado`, e o plugin `jogo.client.ts` guarda o estado para ele sobreviver à troca de tela. A tela mostra a porcentagem no botão, a etapa, a barra, o log (o XML do log4j vira texto em `log4j.rs`), o botão "Fechar o jogo" e o código de saída quando o jogo fecha com erro. Testado:
  - o núcleo abriu o Forge 1.8.9 pelo app;
  - a interface foi testada no Chromium headless com o Tauri simulado: progresso, log, fechar e erro, sem erros no console;
  - em debug, `LIGEIRINHO_AUTOJOGAR=pvp-classico` abre o jogo sozinho 4 s depois de iniciar o app.
- **M4 (07/12/2026):** módulo `contas` no núcleo (veja docs/login-microsoft.md, seção 4) e tela Contas: entrar pelo navegador ou por código, várias contas, trocar a conta em uso, remover com confirmação, rosto da skin no cabeçalho. O jogo abre com a conta ativa e renova o token antes. Testado:
  - 18 testes do núcleo: PKCE, redirecionamento (estado errado, favicon, recusa), cofre (ida e volta, lixo, arquivo 0600), várias contas, um login por vez, renovação;
  - tela Contas no Chromium headless com o Tauri simulado: lista, troca, código, cancelar, erro "não aprovado", remover e recorte da skin;
  - **falta o teste real**, que precisa do client ID e, para chegar até o fim, da aprovação da Mojang.
- **Pendências:** o jogo ainda depende do pipe do launcher para o log, então fechar o launcher pode derrubá-lo; Windows e macOS ainda não testados.

## Pastas de dados

| SO | Pasta |
|---|---|
| Linux | `~/.local/share/ligeirinho` |
| Windows | `%APPDATA%\Ligeirinho` |
| macOS | `~/Library/Application Support/Ligeirinho` |

## Fora da Fase 1

Modrinth, cosméticos, amigos, atualização automática e instaladores assinados (Fases 3 a 5).
