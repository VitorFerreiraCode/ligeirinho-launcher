//! Microsoft → Xbox Live → XSTS → Minecraft. Dois jeitos de obter o token da Microsoft:
//! código de autorização + PKCE com redirecionamento para o próprio PC (padrão) e
//! código de dispositivo (para quando o navegador não volta para o app).
//!
//! Portado de `auth/microsoft.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel).

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::{Erro, Resultado};

/// Client ID do app no Azure (docs/login-microsoft.md). Não é segredo: aparece em todo link de
/// login. Entra no build por `LIGEIRINHO_MSA_CLIENT_ID`; em debug também vale a variável na hora.
const CLIENT_ID_DO_BUILD: Option<&str> = option_env!("LIGEIRINHO_MSA_CLIENT_ID");

fn client_id() -> Resultado<String> {
    let do_build = CLIENT_ID_DO_BUILD.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    #[cfg(debug_assertions)]
    let do_build = do_build.or_else(|| std::env::var("LIGEIRINHO_MSA_CLIENT_ID").ok().filter(|s| !s.trim().is_empty()));
    do_build.ok_or_else(|| {
        Erro::login("O login Microsoft não está configurado neste build (falta LIGEIRINHO_MSA_CLIENT_ID).")
    })
}

const ESCOPO: &str = "XboxLive.signin offline_access";
// O login do Xbox só existe para contas pessoais: tenant `consumers` fixo.
const URL_AUTORIZAR: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const URL_TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const URL_CODIGO_DISPOSITIVO: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";

const URL_XBL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const URL_XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const URL_MC_LOGIN: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const URL_MC_POSSE: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const URL_MC_PERFIL: &str = "https://api.minecraftservices.com/minecraft/profile";

const TEMPO_LOGIN_NAVEGADOR: Duration = Duration::from_secs(5 * 60);

/// No Azure o redirecionamento está como `http://localhost/login`. Com `localhost` a Microsoft
/// ignora a porta, mas o caminho precisa ser exatamente esse.
const PORTA_REDIRECIONAMENTO: u16 = 28443;
const CAMINHO_REDIRECIONAMENTO: &str = "/login";

#[derive(Debug, Deserialize)]
pub struct TokensMs {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct ErroOAuth {
    error: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct CodigoDispositivo {
    #[serde(skip_serializing)]
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(skip_serializing)]
    pub interval: u64,
}

pub struct SessaoMinecraft {
    pub token: String,
    pub expira_em: DateTime<Utc>,
    pub uuid: String,
    pub nome: String,
    pub skin: Option<String>,
    pub xuid: String,
}

fn recusado() -> Erro {
    Erro::login("A Microsoft recusou o login.")
}

/// Falha de conexão (DNS, tempo esgotado): vale tentar de novo, ao contrário de uma recusa.
pub(crate) fn passageiro(erro: &Erro) -> bool {
    matches!(erro, Erro::Conexao(e) if e.is_connect() || e.is_timeout() || e.is_request())
}

/// Sem rede ou com o serviço da Microsoft/Mojang fora do ar: dá para jogar offline com a conta
/// que já provou ter o jogo (decisão 0015), em vez de travar o JOGAR.
pub(crate) fn sem_servico(erro: &Erro) -> bool {
    passageiro(erro) || matches!(erro, Erro::ServicoFora(_))
}

/// `send` que transforma 5xx e 429 em [`Erro::ServicoFora`], para não virarem "login expirou".
trait Enviar {
    async fn enviar(self) -> Resultado<reqwest::Response>;
}

impl Enviar for reqwest::RequestBuilder {
    async fn enviar(self) -> Resultado<reqwest::Response> {
        let resposta = self.send().await?;
        let status = resposta.status();
        if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let host = resposta.url().host_str().unwrap_or_default().to_string();
            eprintln!("[contas] {host} respondeu {status}");
            return Err(Erro::ServicoFora(host));
        }
        Ok(resposta)
    }
}

/// Repete `trabalho` enquanto falhar por conexão, por no máximo `janela`.
pub(crate) async fn repetir_sem_rede<T, F, Fut>(janela: Duration, pausa: Duration, mut trabalho: F) -> Resultado<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Resultado<T>>,
{
    let limite = tokio::time::Instant::now() + janela;
    loop {
        match trabalho().await {
            Err(e) if passageiro(&e) && tokio::time::Instant::now() + pausa < limite => {
                eprintln!("[contas] sem rede, tentando de novo: {e}");
                tokio::time::sleep(pausa).await;
            }
            resultado => return resultado,
        }
    }
}

async fn pedir_token(http: &reqwest::Client, form: &[(&str, &str)]) -> Resultado<Result<TokensMs, String>> {
    let resposta = http.post(URL_TOKEN).form(form).enviar().await?;
    if resposta.status().is_success() {
        return Ok(Ok(resposta.json().await?));
    }
    let erro: ErroOAuth = resposta.json().await.map_err(|_| recusado())?;
    Ok(Err(erro.error))
}

// --- Código de dispositivo ----------------------------------------------

pub async fn codigo_iniciar(http: &reqwest::Client) -> Resultado<CodigoDispositivo> {
    let id = client_id()?;
    let resposta = http.post(URL_CODIGO_DISPOSITIVO).form(&[("client_id", id.as_str()), ("scope", ESCOPO)]).enviar().await?;
    if !resposta.status().is_success() {
        eprintln!("[contas] devicecode falhou: {}", resposta.status());
        return Err(recusado());
    }
    Ok(resposta.json().await?)
}

pub async fn codigo_aguardar(http: &reqwest::Client, codigo: &CodigoDispositivo) -> Resultado<TokensMs> {
    let id = client_id()?;
    let expirou = || Erro::login("O código expirou. Tente de novo.");
    let mut intervalo = codigo.interval.clamp(1, 30);
    let limite = tokio::time::Instant::now() + Duration::from_secs(codigo.expires_in.min(30 * 60));
    loop {
        tokio::time::sleep(Duration::from_secs(intervalo)).await;
        if tokio::time::Instant::now() >= limite {
            return Err(expirou());
        }
        let form = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", id.as_str()),
            ("device_code", codigo.device_code.as_str()),
        ];
        let resposta = match pedir_token(http, &form).await {
            Err(e) if passageiro(&e) => continue,
            outra => outra?,
        };
        match resposta.as_ref().map_err(String::as_str) {
            Ok(_) => return Ok(resposta.unwrap()),
            Err("authorization_pending") => {}
            Err("slow_down") => intervalo += 5,
            Err("authorization_declined") => return Err(Erro::Cancelado),
            Err("expired_token") => return Err(expirou()),
            Err(e) => {
                eprintln!("[contas] token por código falhou: {e}");
                return Err(recusado());
            }
        }
    }
}

// --- Código de autorização + PKCE ---------------------------------------

fn token_aleatorio() -> String {
    // Dois UUID v4 ≈ 244 bits; 64 caracteres [0-9a-f] servem de verificador PKCE.
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

fn desafio_pkce(verificador: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes()))
}

fn pagina(titulo: &str, texto: &str) -> String {
    format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\"><title>Ligeirinho Launcher</title>\
<body style=\"font-family:Inter,system-ui,sans-serif;background:#0b0912;color:#ede9fe;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=\"text-align:center\"><h1 style=\"font-size:22px;font-style:italic;letter-spacing:.5px\">{titulo}</h1>\
<p style=\"color:#a78bfa\">{texto}</p></div>"
    )
}

async fn responder(stream: &mut tokio::net::TcpStream, status: &str, corpo: &str) {
    let resposta = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nConnection: close\r\n\r\n{corpo}",
        corpo.len()
    );
    let _ = stream.write_all(resposta.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Abre o navegador (por `abrir`) e espera a Microsoft redirecionar para o PC.
pub async fn login_navegador(http: &reqwest::Client, abrir: &(dyn Fn(&str) + Sync)) -> Resultado<TokensMs> {
    let id = client_id()?;
    // Só loopback: a porta não fica acessível de fora.
    let ouvinte = match TcpListener::bind(("127.0.0.1", PORTA_REDIRECIONAMENTO)).await {
        Ok(o) => o,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| Erro::io("127.0.0.1", e))?,
    };
    let porta = ouvinte.local_addr().map_err(|e| Erro::io("127.0.0.1", e))?.port();
    let redirecionamento = format!("http://localhost:{porta}{CAMINHO_REDIRECIONAMENTO}");

    let estado = token_aleatorio();
    let verificador = token_aleatorio();
    let desafio = desafio_pkce(&verificador);
    let url = url::Url::parse_with_params(
        URL_AUTORIZAR,
        &[
            ("client_id", id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &redirecionamento),
            ("response_mode", "query"),
            ("scope", ESCOPO),
            ("state", &estado),
            ("code_challenge", &desafio),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ],
    )
    .expect("URL de autorização");
    abrir(url.as_str());

    let codigo = tokio::time::timeout(TEMPO_LOGIN_NAVEGADOR, esperar_redirecionamento(&ouvinte, &estado))
        .await
        .map_err(|_| Erro::login("O login demorou demais. Tente de novo."))??;

    let form = [
        ("grant_type", "authorization_code"),
        ("client_id", id.as_str()),
        ("code", codigo.as_str()),
        ("redirect_uri", redirecionamento.as_str()),
        ("code_verifier", verificador.as_str()),
        ("scope", ESCOPO),
    ];
    repetir_sem_rede(Duration::from_secs(60), Duration::from_secs(3), || pedir_token(http, &form)).await?.map_err(|e| {
        eprintln!("[contas] troca do código falhou: {e}");
        recusado()
    })
}

async fn esperar_redirecionamento(ouvinte: &TcpListener, estado_esperado: &str) -> Resultado<String> {
    let falhou = pagina("O login não deu certo", "Volte ao Ligeirinho e tente de novo.");
    loop {
        let (mut stream, _) = ouvinte.accept().await.map_err(|e| Erro::io("127.0.0.1", e))?;
        let mut buf = vec![0u8; 8192];
        let mut lidos = 0;
        // Só a primeira linha do pedido interessa; no máximo 8 KB.
        while lidos < buf.len() {
            match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf[lidos..])).await {
                Ok(Ok(n)) if n > 0 => {
                    lidos += n;
                    if buf[..lidos].windows(2).any(|w| w == b"\r\n") {
                        break;
                    }
                }
                _ => break,
            }
        }
        let cabeca = String::from_utf8_lossy(&buf[..lidos]);
        let alvo = cabeca.lines().next().and_then(|l| l.strip_prefix("GET ")).and_then(|l| l.split(' ').next());
        let Some(url) = alvo.and_then(|a| url::Url::parse(&format!("http://localhost{a}")).ok()) else {
            responder(&mut stream, "400 Bad Request", &falhou).await;
            continue;
        };
        // Navegadores costumam pedir /favicon.ico junto.
        if url.path() != CAMINHO_REDIRECIONAMENTO {
            responder(&mut stream, "404 Not Found", "").await;
            continue;
        }
        let param = |nome: &str| url.query_pairs().find(|(k, _)| k == nome).map(|(_, v)| v.into_owned());
        if param("state").as_deref() != Some(estado_esperado) {
            responder(&mut stream, "400 Bad Request", &falhou).await;
            continue;
        }
        if let Some(erro) = param("error") {
            responder(&mut stream, "200 OK", &falhou).await;
            if erro == "access_denied" {
                return Err(Erro::Cancelado);
            }
            eprintln!("[contas] erro na autorização: {erro}");
            return Err(recusado());
        }
        if let Some(codigo) = param("code") {
            let ok = pagina("Login feito!", "Pode fechar esta aba e voltar ao Ligeirinho.");
            responder(&mut stream, "200 OK", &ok).await;
            return Ok(codigo);
        }
        responder(&mut stream, "400 Bad Request", &falhou).await;
    }
}

// --- Renovação -----------------------------------------------------------

pub async fn renovar(http: &reqwest::Client, refresh_token: &str) -> Resultado<TokensMs> {
    let id = client_id()?;
    let form = [
        ("grant_type", "refresh_token"),
        ("client_id", id.as_str()),
        ("refresh_token", refresh_token),
        ("scope", ESCOPO),
    ];
    pedir_token(http, &form).await?.map_err(|e| {
        eprintln!("[contas] renovação falhou: {e}");
        Erro::login("O login desta conta expirou. Entre de novo.")
    })
}

// --- Xbox Live → Minecraft ----------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RespostaXbox {
    token: String,
    display_claims: Declaracoes,
}

#[derive(Deserialize)]
struct Declaracoes {
    xui: Vec<Xui>,
}

#[derive(Deserialize)]
struct Xui {
    uhs: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ErroXsts {
    x_err: u64,
}

#[derive(Deserialize)]
struct LoginMc {
    access_token: String,
    expires_in: i64,
}

#[derive(Deserialize)]
struct Posse {
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Perfil {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<Skin>,
}

#[derive(Deserialize)]
struct Skin {
    state: String,
    url: String,
}

fn mensagem_xsts(x_err: u64) -> &'static str {
    match x_err {
        2_148_916_227 => "Esta conta Xbox está banida.",
        2_148_916_233 => "Esta conta Microsoft ainda não tem perfil Xbox. Entre uma vez em xbox.com para criar um.",
        2_148_916_235 => "O Xbox Live não está disponível no seu país.",
        2_148_916_236 | 2_148_916_237 => "O Xbox pede verificação de idade para esta conta.",
        2_148_916_238 => "Esta conta é de menor de idade e precisa ser adicionada a uma família Microsoft por um adulto.",
        _ => "O login no Xbox Live falhou.",
    }
}

pub async fn login_minecraft(http: &reqwest::Client, token_ms: &str) -> Resultado<SessaoMinecraft> {
    let falha_xbox = || Erro::login("O login no Xbox Live falhou.");
    let xbl: RespostaXbox = http
        .post(URL_XBL)
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={token_ms}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }))
        .enviar()
        .await?
        .error_for_status()
        .map_err(|e| {
            eprintln!("[contas] XBL falhou: {}", e.without_url());
            falha_xbox()
        })?
        .json()
        .await?;
    let uhs = xbl.display_claims.xui.first().map(|x| x.uhs.clone()).unwrap_or_default();

    let resposta = http
        .post(URL_XSTS)
        .json(&serde_json::json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }))
        .enviar()
        .await?;
    if resposta.status() == reqwest::StatusCode::UNAUTHORIZED {
        let x_err = resposta.json::<ErroXsts>().await.map(|e| e.x_err).unwrap_or_default();
        return Err(Erro::login(mensagem_xsts(x_err)));
    }
    let xsts: RespostaXbox = resposta.error_for_status().map_err(|_| falha_xbox())?.json().await?;

    let resposta = http
        .post(URL_MC_LOGIN)
        .json(&serde_json::json!({ "identityToken": format!("XBL3.0 x={uhs};{}", xsts.token) }))
        .enviar()
        .await?;
    // App novo só funciona depois que a Mojang libera o client ID.
    if resposta.status() == reqwest::StatusCode::FORBIDDEN {
        return Err(Erro::LoginNaoAprovado);
    }
    let mc: LoginMc = resposta
        .error_for_status()
        .map_err(|e| {
            eprintln!("[contas] login_with_xbox falhou: {}", e.without_url());
            Erro::login("O login nos serviços do Minecraft falhou.")
        })?
        .json()
        .await?;

    let posse: Posse = http
        .get(URL_MC_POSSE)
        .bearer_auth(&mc.access_token)
        .enviar()
        .await?
        .error_for_status()
        .map_err(|_| Erro::login("Não deu para conferir se a conta tem o Minecraft."))?
        .json()
        .await?;
    if posse.items.is_empty() {
        return Err(Erro::login("Esta conta não tem o Minecraft: Java Edition."));
    }

    let resposta = http.get(URL_MC_PERFIL).bearer_auth(&mc.access_token).enviar().await?;
    if resposta.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(Erro::login(
            "Esta conta ainda não tem perfil no Minecraft. Entre uma vez no launcher oficial e escolha um nome.",
        ));
    }
    let perfil: Perfil = resposta
        .error_for_status()
        .map_err(|_| Erro::login("Não deu para carregar o perfil do Minecraft."))?
        .json()
        .await?;
    if !(perfil.id.len() == 32 && perfil.id.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(Erro::login("O perfil do Minecraft veio com dados inválidos."));
    }

    Ok(SessaoMinecraft {
        xuid: xuid_do_jwt(&mc.access_token).unwrap_or_default(),
        expira_em: Utc::now() + chrono::Duration::seconds(mc.expires_in.clamp(60, 7 * 86_400)),
        token: mc.access_token,
        uuid: perfil.id.to_ascii_lowercase(),
        nome: perfil.name,
        skin: perfil.skins.into_iter().find(|s| s.state == "ACTIVE").and_then(|s| skin_segura(&s.url)),
    })
}

/// A Mojang manda `http://textures.minecraft.net/...`; aceita só esse host e devolve em HTTPS.
pub(crate) fn skin_segura(url: &str) -> Option<String> {
    let resto = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"))?;
    let (host, caminho) = resto.split_once('/')?;
    let caminho_ok = caminho.chars().all(|c| c.is_ascii_alphanumeric() || c == '/');
    (host == "textures.minecraft.net" && caminho_ok).then(|| format!("https://{host}/{caminho}"))
}

/// O XUID vem como claim no token do Minecraft (para `--xuid`). Só lido, não verificado:
/// o token chega direto da Mojang por TLS.
fn xuid_do_jwt(token: &str) -> Option<String> {
    let corpo = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(corpo.trim_end_matches('=')).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let xuid = json.get("xuid")?.as_str()?;
    xuid.bytes().all(|b| b.is_ascii_digit()).then(|| xuid.to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pkce_bate_com_o_exemplo_da_rfc7636() {
        assert_eq!(
            desafio_pkce("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let v = token_aleatorio();
        assert_eq!(v.len(), 64);
        assert_ne!(v, token_aleatorio());
    }

    #[test]
    fn urls_de_skin() {
        assert_eq!(
            skin_segura("http://textures.minecraft.net/texture/abc123").as_deref(),
            Some("https://textures.minecraft.net/texture/abc123")
        );
        assert!(skin_segura("https://malicioso.example/texture/abc").is_none());
        assert!(skin_segura("javascript:alert(1)").is_none());
        assert!(skin_segura("https://textures.minecraft.net/texture/a?x=<script>").is_none());
    }

    #[test]
    fn le_o_xuid() {
        let corpo = URL_SAFE_NO_PAD.encode(br#"{"xuid":"2535412345678901","sub":"x"}"#);
        assert_eq!(xuid_do_jwt(&format!("h.{corpo}.s")).as_deref(), Some("2535412345678901"));
        assert!(xuid_do_jwt("nao-e-jwt").is_none());
    }

    #[tokio::test]
    async fn repete_so_falha_de_rede() {
        let sem_rede = || async { Err::<(), _>(Erro::from(reqwest::get("http://127.0.0.1:1/").await.unwrap_err())) };
        assert!(passageiro(&sem_rede().await.unwrap_err()));
        assert!(!passageiro(&Erro::Cancelado));

        let tentativas = std::sync::atomic::AtomicU32::new(0);
        let r = repetir_sem_rede(Duration::from_secs(5), Duration::from_millis(1), || async {
            if tentativas.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 2 { sem_rede().await.map(|_| 0) } else { Ok(7) }
        })
        .await
        .unwrap();
        assert_eq!((r, tentativas.load(std::sync::atomic::Ordering::Relaxed)), (7, 3));

        let r: Resultado<()> = repetir_sem_rede(Duration::from_secs(5), Duration::from_millis(1), || async { Err(Erro::Cancelado) }).await;
        assert!(matches!(r, Err(Erro::Cancelado)));
    }

    #[tokio::test]
    async fn redirecionamento_confere_o_estado() {
        let ouvinte = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let cliente = tokio::spawn(async move {
            let http = reqwest::Client::new();
            let base = format!("http://127.0.0.1:{porta}");
            // Estado errado e favicon não podem encerrar o login.
            assert_eq!(http.get(format!("{base}/login?code=mau&state=errado")).send().await.unwrap().status(), 400);
            assert_eq!(http.get(format!("{base}/favicon.ico")).send().await.unwrap().status(), 404);
            let ok = http.get(format!("{base}/login?code=M.C5_abc%2Bdef&state=certo")).send().await.unwrap();
            assert_eq!(ok.status(), 200);
            assert!(ok.text().await.unwrap().contains("Login feito"));
        });
        assert_eq!(esperar_redirecionamento(&ouvinte, "certo").await.unwrap(), "M.C5_abc+def");
        cliente.await.unwrap();
    }

    #[tokio::test]
    async fn negar_vira_cancelado() {
        let ouvinte = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _ = reqwest::get(format!("http://127.0.0.1:{porta}/login?error=access_denied&state=s")).await;
        });
        assert!(matches!(esperar_redirecionamento(&ouvinte, "s").await, Err(Erro::Cancelado)));
    }
}
