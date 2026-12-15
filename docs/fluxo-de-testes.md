# Fluxo de testes

## Administrar pelo launcher

O painel de testes fica na área de administração do launcher. Acessa essa
área quem é administrador do servidor e tem o Discord vinculado à conta.
Pelo painel, envie uma key de teste por DM, acompanhe quem está online e
consulte os vereditos recebidos. Quando a rodada estiver aprovada, use
**Aprovar** e publique a versão estável pelo próprio painel.

## Preparar o Discord uma vez

No Discord Developer Portal, ative **Server Members Intent** para o bot.
No servidor, dê ao bot permissão para ver e enviar mensagens no canal de
testes, além de enviar DMs. Dê também permissão para gerenciar cargos e
atribuir/remover o cargo **Tester** (`1581995054573162576`). Os avisos de
versão aparecem no canal de testes (`1582409033325875310`).

## Preparar o GitHub uma vez

Configure `GITHUB_PUBLICAR_TOKEN` no Render. O token precisa de **Actions:
write** nos repositórios `ligeirinho-launcher` e `ligeirinho-client`, pois o
painel inicia os workflows de promoção e publicação.

## Publicar uma versão de teste

Crie uma tag anotada no repositório correspondente: `v1.0.3-tester.2` para o
launcher ou `mod-v1.0.3-tester.2` para o mod. Escreva o corpo da tag neste
formato:

```text
Correções na tela de login e no carregamento do mundo.
Minecraft: 1.21.11, 1.20.1
- Entrar no servidor e trocar de mundo
- Conferir se a tela de login mantém a sessão
```

A primeira linha é o resumo. A linha `Minecraft:` lista as versões atendidas.
Cada linha iniciada por `- ` vira um item em **O que testar**. Sem corpo de
tag anotada, o aviso usa a seção da versão no `CHANGELOG.md`.

Os workflows publicam a pré-release e registram o teste, sem avisar ninguém. O
launcher atualiza também o `latest.json` do canal de testes; o mod publica o
`manifesto-teste.json`.

## Avisar os testers

O aviso sai só no canal de testes e só quando o dono manda: no painel, abra o
teste e use **Avisar no canal**. A lista mostra quais testes ainda estão com o
aviso pendente. Se o teste já foi avisado, o painel mostra a mensagem e oferece
**Avisar de novo**. Testes não mandam DM: a DM existe só no envio da key. Os
testers enviam o veredito pelo launcher.

## Aprovar e promover

Revise os vereditos no painel. Se a rodada estiver aprovada, selecione
**Aprovar** e publique pelo painel. A promoção cria uma tag estável no mesmo
commit da tag de teste, executa a publicação estável e anuncia a versão.
