# Fase 1 — Launcher MVP

Objetivo: abrir o Ligeirinho, entrar com a conta Microsoft e jogar **1.8.9 Forge** e **26.x Fabric** com um clique, em Linux, Windows e macOS.

Base: núcleo Rust do Cubiq (GPL-3.0), portado **módulo a módulo** para o crate `ligeirinho-core`, e não copiado inteiro. O núcleo do Cubiq tem cerca de 110 mil linhas e os módulos dependem muito uns dos outros (instâncias puxam sincronização, hooks, clips…). Trazemos só o necessário, mantendo os avisos de copyright no topo de cada arquivo portado e no `NOTICE`.

## Marcos

| Marco | Entrega | Base no Cubiq |
|---|---|---|
| **M1. Esqueleto** | Tauri 2 + Nuxt 4 SPA, workspace Rust com `ligeirinho-core`, menu lateral e tela Início do layout aprovado, ícones do app, comando IPC de teste | `nuxt.config.ts`, `tauri.conf.json`, capabilities |
| **M2. Instalar e iniciar vanilla** | pastas de dados, downloads com hash e em paralelo, manifest e JSON de versão (regras por SO), assets, libraries e natives, Java da Mojang, linha de comando, processo do jogo com log | `paths`, `download`, `net`, `meta/*`, `java`, `prepare`, `launch`, `process` |
| **M3. Loaders** | Fabric para 26.x (API de metadados) e Forge 1.8.9 (instalador antigo, `install_profile` + universal) | `loaders`, `forge` |
| **M4. Login Microsoft** | código de dispositivo e navegador (PKCE), Xbox, XSTS, Minecraft, checagem de posse do jogo, tokens no chaveiro do SO | `auth/*` |
| **M5. Fluxo de jogar** | Início ligado ao núcleo: escolher versão, barra de progresso, log, jogo independente do launcher | `commands/*` |

Até a Mojang aprovar o app (pedido de 07/12/2026), os testes do M2 e do M3 usam uma **sessão de desenvolvimento offline**, disponível só em builds de debug. Builds de release exigem conta Microsoft com o jogo.

## Pastas de dados

| SO | Pasta |
|---|---|
| Linux | `~/.local/share/ligeirinho` |
| Windows | `%APPDATA%\Ligeirinho` |
| macOS | `~/Library/Application Support/Ligeirinho` |

## Fora da Fase 1

Modrinth, cosméticos, amigos, atualização automática e instaladores assinados (Fases 3 a 5).
