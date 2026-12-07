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
