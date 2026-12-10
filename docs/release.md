# Como soltar uma versão do launcher

Decisão 0025: no beta, **nenhum instalador é assinado por certificado**. Windows mostra o SmartScreen e o
macOS pede "Abrir Mesmo Assim"; o site explica em `/instalar`. O macOS recebe só assinatura ad-hoc
(`bundle.macOS.signingIdentity = "-"`), sem a qual os Macs com chip Apple dizem que o app "está danificado".
As **atualizações** são sempre conferidas pela chave própria do updater (`~/.tauri/ligeirinho-updater.key`).

## Uma vez só: configurar o GitHub

No terminal, na pasta do projeto (o `gh` já está logado como VitorFerreiraCode):

```sh
# Chave do updater (a chave é cifrada: o segundo comando pede a senha dela)
gh secret set TAURI_SIGNING_PRIVATE_KEY -R VitorFerreiraCode/ligeirinho-launcher < ~/.tauri/ligeirinho-updater.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R VitorFerreiraCode/ligeirinho-launcher

# Variáveis do build (públicas, vão dentro do executável)
gh variable set LIGEIRINHO_CANAL -R VitorFerreiraCode/ligeirinho-launcher --body beta
gh variable set LIGEIRINHO_MSA_CLIENT_ID -R VitorFerreiraCode/ligeirinho-launcher --body "<Client ID do app na Azure>"
gh variable set LIGEIRINHO_API_URL -R VitorFerreiraCode/ligeirinho-launcher --body "https://<api no Railway>"
gh variable set LIGEIRINHO_SITE_URL -R VitorFerreiraCode/ligeirinho-launcher --body "https://<site>"
gh variable set LIGEIRINHO_DISCORD_ID -R VitorFerreiraCode/ligeirinho-launcher --body "<Application ID do Discord>"
```

Sem `LIGEIRINHO_API_URL`, o build aponta para `127.0.0.1` (amigos, cosméticos e Premium não funcionam fora
da sua máquina). Sem a chave do updater, o CI falha ao gerar o `latest.json`.

## A cada versão

1. A versão já sobe a cada etapa (`0.0.N` em package.json, tauri.conf.json, Cargo.toml).
2. `git push origin main`, depois `git tag v0.0.N && git push origin v0.0.N`.
3. O workflow `release.yml` compila Windows, Linux e macOS (Intel e Apple) e cria um **rascunho** de release.
4. Confira os arquivos no rascunho: o `latest.json` precisa ter `windows-x86_64`, `linux-x86_64`,
   `darwin-x86_64` e `darwin-aarch64`. O macOS só entra com o alvo `app` em `bundle.targets` (é dele que sai o
   `.app.tar.gz` de atualização; só `dmg` não basta). Depois confira e clique em **Publish release**. Só release publicada (não rascunho, não
   pré-release) entra em `releases/latest/download/latest.json`, que é onde o launcher procura atualização.

## Primeiro teste da atualização automática

1. Solte a versão N e instale ela num computador (o `.exe` num Windows de teste é o melhor).
2. Solte a versão N+1.
3. Abra o launcher instalado: em até 4 horas (ou na próxima abertura) aparece "O launcher vai se atualizar
   para a N+1 em 15 s", e ele baixa, instala e reabre sozinho. Com o jogo aberto, espera ele fechar.
