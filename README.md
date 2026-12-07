# Ligeirinho Launcher

Launcher de Minecraft: Java Edition para Linux, Windows e macOS, com client PvP próprio (mod dentro do jogo), no estilo Lunar/Badlion.

## Rodar em desenvolvimento

Requisitos: Rust (rustup), Node.js 22+ e pnpm. No Linux, também WebKitGTK 4.1.

```sh
pnpm install
pnpm app:dev      # abre o launcher com recarregamento automático
pnpm app:build    # gera o instalador do sistema atual
```

## Estrutura

- `app/` — interface do launcher (Nuxt 4 SPA, Vue 3)
- `src-tauri/` — app Tauri 2 e o núcleo Rust (`crates/core`)
- `branding/` — mascote, ícone e propostas de layout
- `docs/analise/` — análise dos repositórios de referência e pesquisa sobre Lunar e Badlion
- `docs/planejamento.md` — planejamento do Ligeirinho (escopo, stack, fases)
- `docs/fase-1.md` — marcos da Fase 1 (launcher MVP)
- `docs/decisoes.md` — decisões tomadas, com data
- `referencias/` — clones dos repositórios estudados (somente leitura, não executar; fora do git)

## Repositórios de referência

| Repositório | Licença | O que é |
|---|---|---|
| [PwiePixel/Cubiq-launcher](https://github.com/PwiePixel/Cubiq-launcher) | GPL-3.0 | Launcher Tauri 2 + Nuxt 4 + client mod multi-loader |
| [ezclient/ezclient](https://github.com/ezclient/ezclient) | MIT | Launcher + client PvP para 17 versões, self-hosted |
| [XonistReal/coolclient](https://github.com/XonistReal/coolclient) | GPL-3.0 | Client Fabric 1.8.9/1.21.4 com UI em shaders |
| [PablixYT3/FrostClient](https://github.com/PablixYT3/FrostClient) | GPL-3.0 | Client Forge 1.8.9 (fork do CloudClient) |
