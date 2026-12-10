# Etapas e versões

Cada etapa concluída sobe a versão do projeto que mudou (pedido de 10/12/2026). No pré-alpha a versão é `0.0.N` (decisão 0007 do client). O launcher e o mod têm cada um a sua contagem.

Etapas que dependem de contas e segredos (Railway, client ID do Azure, id do Discord) ou da aprovação da Mojang ficam no fim, em "Depende do Vitor".

| Etapa | Entrega | Fase | Launcher | Situação |
|---|---|---|---|---|
| E0 | versão por etapa, estágio ao lado da versão em Configurações | — | 0.0.2 | ✅ 10/12 |
| E1 | offline permitido estilo Prism | 1.5 | 0.0.3 | ✅ 10/12 |
| E2 | asas articuladas na prévia do boneco | 2 | 0.0.4 | ✅ 10/12 |
| E3 | continuar jogando e Ctrl+K | 4 | 0.0.5 | ✅ 10/12 |
| E4 | bandeja e atalhos | 4 | 0.0.6 | ✅ 10/12 |
| E5 | primeira execução guiada | 4 | 0.0.7 | ✅ 10/12 |
| E6 | visualizador de logs, verificar e reparar | 4 | 0.0.8 | ✅ 10/12 |
| E7 | downloads com retomada e cache compartilhado | 4 | 0.0.9 | ✅ 10/12 |
| E8 | Java por versão, GPU dedicada e jogo independente do launcher | 4 | 0.0.10 | ✅ 10/12 |
| E9 | relatório de crash opcional e página de privacidade | 4 | 0.0.11 | ✅ 10/12 |
| E10 | inglês | 4 | 0.0.12 | ✅ 10/12 |
| E11 | atualizar mods em lote, importar de outros launchers, checagem de malware | 5 | 0.0.13 | ✅ 10/12 |
| E12 | servidores BR com ping e entrar com um clique | 6 | 0.0.14 | ✅ 10/12 |
| E13 | ajustes do teste de 10/12: aviso duplicado, selects no visual do launcher, memória com barra de arrastar, Configurações com submenu de categorias | 4 | 0.0.15 | ✅ 10/12 |
| E14 | primeiros passos com a escolha PvP clássico, Mais recente ou montar um modpack | 4 | 0.0.16 | ✅ 10/12 |
| E15 | Mundos com foto, última instância jogada e filtro (todas por padrão); último servidor jogado; Início com ícone dos servidores e cabeça da skin dos amigos | 4 | 0.0.17 | ✅ 10/12 |
| E16 | atualização automática do launcher | 4 | 0.0.18 | ✅ 10/12 |
| E17 | Premium por keys (beta, vitalícia, dev, admin, owner), trocar por uma melhor, vínculo com e-mail, em Configurações | 7 | 0.0.19 | ✅ 10/12 |
| E18 | conta em até 2 computadores e um ativo por vez, key presa à conta do Minecraft (e-mail opcional), skin do personagem trocada na conta oficial, placa de vídeo sempre automática | 4 | 0.0.20 | ✅ 10/12 |
| E19 | launcher mais leve (memória, CPU e disco medidos antes e depois) | 4 | 0.0.21 | ✅ 10/12 |
| E20 | preparo do beta: instaladores sem certificado (macOS ad-hoc), roteiro de release, site com Como instalar, privacidade e termos atualizados | 4 | 0.0.22 | ✅ 10/12 |
| E21 | atualização automática também no macOS (alvo `app` no bundle) | 4 | 0.0.23 | ✅ 10/12 |

## Depende do Vitor

Situação em 10/12/2026 (noite). Detalhes dos comandos em `docs/release.md`.

**Já feito**
- Aprovação da Mojang chegou em 10/12 (app ID na allow list).
- Client ID do Azure: `0fcdd087-49fe-4aad-8b07-1d15a25009c5` (único app da conta, criado 07/12; não é segredo).
- GitHub do launcher: variáveis `LIGEIRINHO_MSA_CLIENT_ID` e `LIGEIRINHO_CANAL=beta`; secret `TAURI_SIGNING_PRIVATE_KEY`.

**Falta, em ordem**
1. [ ] Secret da senha da chave do updater (sem ela a release falha ao gerar o `latest.json`). O comando pede a senha escondida:
   `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R VitorFerreiraCode/ligeirinho-launcher`
   Em outro computador: a chave cifrada já está no GitHub; só a senha precisa ser digitada.
2. [ ] Teste real do login Microsoft. No primeiro teste (10/12) Microsoft e Xbox passaram, mas `login_with_xbox` ainda respondeu 403 (liberação da Mojang não propagada). Tentar de novo mais tarde com
   `LIGEIRINHO_MSA_CLIENT_ID=0fcdd087-49fe-4aad-8b07-1d15a25009c5 pnpm app:dev`
   e conferir: perfil e skin carregam, posse do Minecraft Java confirmada, jogo abre logado. Se após 24–48 h ainda der 403, falar com a Mojang.
3. [ ] Railway: projeto, API, Postgres, bucket e segredos (`client/docs/nuvem.md`). Depois:
   `gh variable set LIGEIRINHO_API_URL -R VitorFerreiraCode/ligeirinho-launcher --body "https://<api>"` e
   `gh variable set LIGEIRINHO_SITE_URL -R VitorFerreiraCode/ligeirinho-launcher --body "https://<site>"`.
   Sem a API, amigos, cosméticos e Premium só funcionam na máquina de desenvolvimento.
4. [ ] `LIGEIRINHO_DISCORD_ID`: criar o app no Discord Developer Portal (imagem `logo`) e
   `gh variable set LIGEIRINHO_DISCORD_ID -R VitorFerreiraCode/ligeirinho-launcher --body "<Application ID>"`.
5. [ ] Primeira release beta: com o item 1 feito já dá (sem 3 e 4 sai sem recursos online):
   `git tag v0.0.23 && git push origin v0.0.23`, conferir o rascunho e o `latest.json` (4 plataformas) e publicar.
6. [ ] Testes na mão: HUD e telas novas, OptiFine pelo launcher, `.exe` com um amigo, atualização automática N → N+1.

## Mod (chat dos mods)

Fica no plano do client (`client/docs/planejamento.md`): amigos dentro do jogo e convites, camada Fabric 26.x (beta, decisão 0007).
