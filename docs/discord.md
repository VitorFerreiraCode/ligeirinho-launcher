# Anúncio das releases no Discord

Cada release publicada é anunciada automaticamente por `.github/workflows/discord-anuncio.yml`, sem bot
hospedado: o workflow roda `scripts/discord/anunciar.mjs`, que só usa Node e a API do Discord.

- **Canal de atualizações**: uma mensagem com `@everyone` e um embed "Ligeirinho Launcher vX" com as notas
  (Adicionado / Alterado / Corrigido, lidas da seção da versão em `CHANGELOG.md`) e o link da release.
  Só esta mensagem marca `@everyone`; a do canal do launcher não marca ninguém.
- **Canal do launcher**: uma mensagem com botões de download por plataforma (Windows, macOS Apple Silicon,
  macOS Intel, Linux AppImage e Linux .deb), tirados dos assets da release.

Pré-releases não são anunciadas. Para anunciar outra vez, rode o workflow à mão (`workflow_dispatch`) com a
versão, sem o `v`. Com `dry_run` marcado, ele só imprime os payloads.

Teste local, sem enviar nada:

```sh
node scripts/discord/anunciar.mjs --versao 1.0.0-beta.3 --dry-run
```

## Uma vez só: criar o bot

1. Use o **mesmo aplicativo** do Discord que já tem o Rich Presence (Discord Developer Portal), na aba **Bot**.
   Crie o bot ali e copie o token.
2. Convide o bot ao servidor (OAuth2 → URL Generator, escopo `bot`) com as permissões: **View Channel**,
   **Send Messages**, **Embed Links**, **Mention @everyone, @here and All Roles** (para o `@everyone` do canal
   de atualizações), **Create Instant Invite** e **Manage Roles**.
3. No GitHub, em Settings → Secrets and variables → Actions:
   - Segredo `DISCORD_BOT_TOKEN`: o token do bot.
   - Variável `DISCORD_CANAL_ATUALIZACOES`: ID do canal de atualizações.
   - Variável `DISCORD_CANAL_LAUNCHER`: ID do canal do launcher.

Para copiar um ID de canal, ative o Modo de desenvolvedor no Discord e use "Copiar ID do canal".
