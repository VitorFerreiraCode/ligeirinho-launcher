# Fluxo de testes

## Acesso dos testers

No servidor do Discord, atribua o cargo **Tester** (ID `1581995054573162576`).
Os avisos aparecem no canal de testes (`1582409033325875310`) e a API envia
uma DM para cada tester. O bot precisa ter permissão para escrever no canal e
enviar DMs. Ative **Server Members Intent** no Discord Developer Portal para
que a API consiga listar os membros.

## Keys de teste

O dono gera um lote no repositório da API, com `API_URL` e `ADMIN_TOKEN`
configurados no ambiente:

```sh
API_URL="https://<url-da-api>" ADMIN_TOKEN="<token-admin>" node api/scripts/gerar-keys.mjs
```

Envie cada key ao tester por DM. No launcher, a pessoa informa a key na tela
de ativação e confirma. Para revogar uma key, use o fluxo administrativo de
revogação da API com o identificador da key. Guarde as keys fora do
repositório; não as inclua em issues ou logs.

## Publicar uma versão de teste

Use tags para iniciar cada pipeline:

- Launcher: `v1.0.3-tester.1` (incrementando o número a cada rodada).
- Mod: `mod-v1.0.3-tester.1`.

O launcher publica uma pré-release de teste e atualiza o `latest.json` da
release `canal-tester`. O mod publica seus arquivos e `manifesto-teste.json`
em uma pré-release própria. Cada fluxo chama `POST /v1/admin/testes`: a API
manda o anúncio ao canal e envia DMs aos testers. Um teste que exige entrar
no jogo deve ir pelos dois caminhos, canal e DM, para alcançar também quem não
acompanha o canal.

Para um aviso sem nova versão, abra **Actions → Aviso no canal de testes** no
repositório `ligeirinho-client`, escolha **Run workflow** e informe a mensagem.

## Aprovar ou reportar

Depois de instalar e testar a versão no jogo, responda à DM ou ao tópico do
canal informando a versão, o sistema operacional, o resultado e os passos para
reproduzir qualquer problema. O dono registra a aprovação ou mantém a rodada
aberta enquanto houver problemas.

Publique a tag estável (`v1.0.3` ou `mod-v1.0.3`) somente depois que o dono
avisar que a rodada foi aprovada. A tag estável segue os workflows normais e
gera o anúncio público.

## Secrets e variáveis do GitHub Actions

| Repositório | Configuração |
|---|---|
| `ligeirinho-launcher` | Secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` e `ADMIN_TOKEN`. Use as variáveis existentes do build, incluindo `LIGEIRINHO_API_URL`. O token `GITHUB_TOKEN` é fornecido pelo Actions. |
| Repositório privado `ligeirinho-client` | Secret `ADMIN_TOKEN` e `LAUNCHER_RELEASES_TOKEN` (fine-grained, Contents: read/write no `ligeirinho-launcher`). Variável `API_URL`. `GITHUB_TOKEN` é fornecido pelo Actions. |

O `ADMIN_TOKEN` deve ser o token administrativo da API em cada repositório.
O Discord exige **Server Members Intent** ligado e o bot com permissão no
canal de testes.
