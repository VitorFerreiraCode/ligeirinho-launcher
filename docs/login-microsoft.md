# Login Microsoft: registro no Azure e aprovação da Mojang

Para um launcher de terceiros entrar com conta Microsoft, ele precisa de **um app próprio no Azure** e da **aprovação da Mojang** para esse app. Sem aprovação, o login para em `login_with_xbox` com erro 403.

Baseado em `referencias/Cubiq-launcher/docs/microsoft-sign-in.md` e no README do ezclient.

## 1. Diretório (tenant) no Azure

- Abra https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade com a sua conta Microsoft.
- Se aparecer o aviso *"The ability to create applications outside of a directory has been deprecated"*, crie a conta gratuita do Azure em https://azure.microsoft.com/free. Ela pede telefone e cartão só para confirmar identidade e não cobra nada. Registrar apps é gratuito.
- Use a **mesma conta Microsoft** cujo e-mail vai no formulário da Mojang.

## 2. Registrar o app

1. https://portal.azure.com → **Microsoft Entra ID** → **App registrations** → **New registration**.
2. Nome: **Ligeirinho Launcher**. O nome não pode conter Mojang, Minecraft, Microsoft, Live, Xbox, Discord nem Hypixel.
   Supported account types: **Personal Microsoft accounts only**. Deixe o redirect vazio → **Register**.
3. **Authentication** → **Add a platform** → **Mobile and desktop applications** → redirect personalizado `http://localhost/login` → **Configure**.
4. **Authentication** → **Settings** → **Allow public client flows** → **Yes** (habilita o device code) → **Save**.
5. Opcional, mas ajuda na revisão: **Branding & properties** → logo e página inicial (o repositório no GitHub).
6. Em **Overview**, copie o **Application (client) ID** e o **Directory (tenant) ID**.

Não é preciso adicionar permissões de API: o escopo `XboxLive.signin` é pedido na hora do login.

## 3. Formulário de aprovação da Mojang

https://aka.ms/mce-reviewappid

- **Um formulário por app**, revisado semanalmente. Enviar duas vezes não acelera.
- A revisão leva **uma semana ou mais**. Depois de aprovado, pode levar até um dia para funcionar.
- O primeiro pedido do Cubiq foi **recusado** e o segundo foi aprovado. Por isso vale ter o repositório público e a justificativa bem escrita antes de enviar.

| Pergunta | Resposta |
|---|---|
| 1. Leu o EULA e as Usage Guidelines | **Yes**, depois de ler https://aka.ms/mcusageguidelines e o EULA do Minecraft |
| 2. Contato | e-mail da conta Microsoft dona do app no Azure |
| 3. Tipo | **New AppID for Approval** |
| 4. Nome da aplicação | `Ligeirinho Launcher` |
| 5. Application ID | Application (client) ID do passo 2.6 |
| 6. Tenant ID | Directory (tenant) ID do passo 2.6 |
| 7. Site | URL do repositório público no GitHub |
| 8. Justificativa | texto abaixo |
| 9. Outras informações | texto abaixo |

### 8. Justificativa (enviar em inglês)

> Ligeirinho Launcher is a free, open-source (GPL-3.0) launcher for Minecraft: Java Edition on Windows, Linux and macOS, with an optional client-side mod for HUD and quality-of-life features (no gameplay advantages). It downloads the official game files from Mojang and manages game instances. We need this AppID so players can sign in with their own Microsoft account: Microsoft identity platform (consumers) with Authorization Code + PKCE on a loopback redirect and device code as fallback, scope XboxLive.signin offline_access, then Xbox Live, XSTS and api.minecraftservices.com (login_with_xbox, entitlements/mcstore, minecraft/profile). The launcher verifies game ownership before every launch: only signed-in accounts that own Minecraft: Java Edition can play, there are no offline or cracked accounts, and authentication, ownership and license checks are never bypassed or disabled.

### 9. Outras informações (enviar em inglês)

> Passwords are only entered on Microsoft's own sign-in page. Refresh tokens are stored encrypted on the player's device using the operating system's credential store; access tokens are passed to the game like the official launcher does and are never sent to our servers. Our optional online features (cosmetics) verify players through Mojang's session server (join/hasJoined). Source code: <URL do repositório>

## 4. No código

- O client ID entra por variável de ambiente no build (ex.: `LIGEIRINHO_MSA_CLIENT_ID`), não fixo no código.
- O client ID **não é segredo** (aparece em todo link de login). Client secret não é usado no launcher.
- Uma aprovação vale para um client ID. Trocar de app exige nova aprovação e novo build.

## Erros comuns

| Mensagem | Causa |
|---|---|
| `AADSTS70002` | **Allow public client flows** não está em Yes (passo 2.4) |
| 403 em `login_with_xbox` | Mojang ainda não aprovou o app |
| Conta sem perfil Xbox | o jogador precisa entrar uma vez em minecraft.net |
| Conta não possui Minecraft: Java Edition | o jogador precisa comprar o jogo |
