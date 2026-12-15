//! Modo tester: key resgatada uma vez, token guardado cifrado pelo mesmo cofre das contas
//! (`<dados>/tester.json`, nunca em texto puro), lista de testes abertos e vereditos.
//!
//! Liga em [`resgatar`] (grava o arquivo) e desliga em [`sair`] (apaga o arquivo), também
//! quando a API responde 401/403 (acesso removido). Com o arquivo presente, o updater usa o
//! endpoint do canal tester ([`endpoint_atualizacao`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::contas::cofre;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

/// Tag fixa da release que guarda o `latest.json` do canal tester.
pub const TAG_CANAL_TESTER: &str = "canal-tester";
/// Endpoint estável (o mesmo do `tauri.conf.json`), para quando a config não traz um.
pub const ENDPOINT_ESTAVEL: &str = "https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases/latest/download/latest.json";
const MENSAGEM_MAX: usize = 2000;

/// O que fica no disco: o token só cifrado.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Guardado {
    token: String,
    nome: String,
    #[serde(default)]
    desde: Option<String>,
}

/// O que a tela vê: nunca o token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Acesso {
    pub nome: String,
    #[serde(default)]
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Downloads {
    #[serde(default)]
    pub release_url: Option<String>,
    #[serde(default)]
    pub manifesto_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Veredito {
    pub status: String,
    #[serde(default)]
    pub mensagem: String,
    #[serde(default)]
    pub em: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Teste {
    pub id: String,
    pub produto: String,
    pub versao: String,
    #[serde(default)]
    pub titulo: String,
    #[serde(default)]
    pub notas: String,
    #[serde(default)]
    pub instrucoes: String,
    #[serde(default)]
    pub criado_em: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default = "sem_downloads")]
    pub downloads: Downloads,
    #[serde(default)]
    pub meu_veredito: Option<Veredito>,
}

fn sem_downloads() -> Downloads {
    Downloads { release_url: None, manifesto_url: None }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaResgate {
    tester_token: String,
    nome: String,
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
}

fn caminho(pastas: &Pastas) -> PathBuf {
    pastas.raiz.join("tester.json")
}

/// Garante a chave do cofre (o chaveiro bloqueia, então roda fora do runtime).
async fn garantir_cofre(raiz: &Path) {
    if cofre::protecao().is_none() {
        let raiz = raiz.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || cofre::iniciar(&raiz)).await;
    }
}

fn ler(pastas: &Pastas) -> Option<Guardado> {
    crate::arquivos::ler_json::<Guardado>(&caminho(pastas)).filter(|g| !g.token.is_empty())
}

/// Modo tester ligado (há um token guardado).
pub fn ativo(pastas: &Pastas) -> bool {
    ler(pastas).is_some()
}

/// Nome e data do acesso guardado, sem tocar na rede.
pub fn acesso(pastas: &Pastas) -> Option<Acesso> {
    ler(pastas).map(|g| Acesso { nome: g.nome, desde: g.desde })
}

/// Cifra o token e grava (liga o modo tester).
fn guardar(pastas: &Pastas, token: &str, acesso: &Acesso) -> Resultado<()> {
    let g = Guardado { token: cofre::proteger(token)?, nome: acesso.nome.clone(), desde: acesso.desde.clone() };
    crate::arquivos::gravar_json(&caminho(pastas), &g)
}

/// Token em claro (só para o cabeçalho Authorization). Ilegível = sem modo tester.
fn token(pastas: &Pastas) -> Option<String> {
    ler(pastas).and_then(|g| cofre::abrir(&g.token).ok())
}

/// Desliga o modo tester (apaga o token guardado).
pub fn sair(pastas: &Pastas) {
    let _ = std::fs::remove_file(caminho(pastas));
}

/// Endpoint do updater: o do canal tester (mesmo repositório, release de tag fixa `canal-tester`)
/// com o modo tester ligado; senão o estável.
pub fn endpoint_atualizacao(estavel: &str, tester: bool) -> String {
    if !tester {
        return estavel.to_string();
    }
    match repositorio_github(estavel) {
        Some(repo) => format!("{repo}/releases/download/{TAG_CANAL_TESTER}/latest.json"),
        None => estavel.to_string(),
    }
}

/// `https://github.com/<dono>/<repo>` de uma URL de release do GitHub.
fn repositorio_github(url: &str) -> Option<String> {
    let resto = url.strip_prefix("https://github.com/")?;
    let mut p = resto.split('/');
    let (dono, repo) = (p.next()?, p.next()?);
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (ok(dono) && ok(repo)).then(|| format!("https://github.com/{dono}/{repo}"))
}

/// Manifesto de teste só por https (ou pela própria API, que em desenvolvimento é http local).
pub fn manifesto_permitido(url: &str, api: &str) -> bool {
    let api = api.trim_end_matches('/');
    url.starts_with("https://") || (!api.is_empty() && url.starts_with(&format!("{api}/")))
}

fn base(api: &str) -> &str {
    api.trim_end_matches('/')
}

async fn mensagem_de_erro(resp: reqwest::Response) -> String {
    let status = resp.status();
    resp.json::<ErroApi>().await.ok().and_then(|e| e.erro).unwrap_or_else(|| format!("O servidor respondeu {status}."))
}

fn sem_conexao(e: reqwest::Error) -> Erro {
    Erro::Api(format!("Não consegui falar com o servidor do Ligeirinho: {e}"))
}

fn acesso_removido() -> Erro {
    Erro::Api("Seu acesso de tester foi removido. Se achar que é engano, fale com a equipe no Discord.".into())
}

/// Erro do resgate pelo status da API.
fn erro_resgate(status: u16) -> Option<&'static str> {
    match status {
        404 => Some("Essa key não existe"),
        409 => Some("Essa key já foi usada"),
        403 => Some("Essa key foi revogada"),
        _ => None,
    }
}

/// Resgata a key e liga o modo tester. `nome`/`uuid` da conta do Minecraft ativa.
pub async fn resgatar(http: &reqwest::Client, api: &str, pastas: &Pastas, key: &str, nome: &str, uuid: &str, discord_id: Option<&str>) -> Resultado<Acesso> {
    let key = key.trim();
    if key.is_empty() || key.len() > 128 {
        return Err(Erro::Api("Essa key não existe".into()));
    }
    let mut corpo = serde_json::json!({ "key": key, "nome": nome, "uuid": uuid });
    if let Some(d) = discord_id.filter(|d| !d.is_empty()) {
        corpo["discordId"] = d.into();
    }
    let resp = http
        .post(format!("{}/v1/tester/resgatar", base(api)))
        .timeout(Duration::from_secs(20))
        .json(&corpo)
        .send()
        .await
        .map_err(sem_conexao)?;
    if let Some(m) = erro_resgate(resp.status().as_u16()) {
        return Err(Erro::Api(m.into()));
    }
    if !resp.status().is_success() {
        return Err(Erro::Api(mensagem_de_erro(resp).await));
    }
    let r: RespostaResgate = resp.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))?;
    if r.tester_token.is_empty() {
        return Err(Erro::Api("Resposta inválida do servidor: veio sem token.".into()));
    }
    garantir_cofre(&pastas.raiz).await;
    let acesso = Acesso { nome: r.nome, desde: Some(chrono::Utc::now().to_rfc3339()) };
    guardar(pastas, &r.tester_token, &acesso)?;
    Ok(acesso)
}

/// Pedido autenticado do tester. 401/403 desligam o modo tester.
async fn pedido(http: &reqwest::Client, api: &str, pastas: &Pastas, metodo: reqwest::Method, caminho: &str, corpo: Option<serde_json::Value>) -> Resultado<reqwest::Response> {
    garantir_cofre(&pastas.raiz).await;
    let Some(token) = token(pastas) else {
        sair(pastas);
        return Err(Erro::Api("O modo tester não está ativo.".into()));
    };
    let mut req = http.request(metodo, format!("{}{caminho}", base(api))).bearer_auth(token).timeout(Duration::from_secs(20));
    if let Some(c) = corpo {
        req = req.json(&c);
    }
    let resp = req.send().await.map_err(sem_conexao)?;
    if matches!(resp.status().as_u16(), 401 | 403) {
        sair(pastas);
        return Err(acesso_removido());
    }
    if !resp.status().is_success() {
        return Err(Erro::Api(mensagem_de_erro(resp).await));
    }
    Ok(resp)
}

/// Confere o acesso na API. `None` = acesso removido (o modo tester já foi desligado).
pub async fn eu(http: &reqwest::Client, api: &str, pastas: &Pastas) -> Resultado<Option<Acesso>> {
    if !ativo(pastas) {
        return Ok(None);
    }
    match pedido(http, api, pastas, reqwest::Method::GET, "/v1/tester/eu", None).await {
        Ok(r) => {
            let a: Acesso = r.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))?;
            Ok(Some(a))
        }
        Err(_) if !ativo(pastas) => Ok(None),
        Err(e) => Err(e),
    }
}

pub async fn testes(http: &reqwest::Client, api: &str, pastas: &Pastas) -> Resultado<Vec<Teste>> {
    let r = pedido(http, api, pastas, reqwest::Method::GET, "/v1/tester/testes", None).await?;
    let bytes = r.bytes().await.map_err(sem_conexao)?;
    ler_testes(&bytes)
}

fn ler_testes(bytes: &[u8]) -> Resultado<Vec<Teste>> {
    serde_json::from_slice(bytes).map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
}

/// Confere o veredito antes de mandar (mesmas regras da API).
pub fn validar_veredito(status: &str, mensagem: &str) -> Resultado<String> {
    let mensagem = mensagem.trim();
    if !matches!(status, "aprovada" | "bugada") {
        return Err(Erro::Validacao("Veredito inválido.".into()));
    }
    if status == "bugada" && mensagem.is_empty() {
        return Err(Erro::Validacao("Conte o que deu errado para reportar o bug.".into()));
    }
    if mensagem.chars().count() > MENSAGEM_MAX {
        return Err(Erro::Validacao(format!("A mensagem passou de {MENSAGEM_MAX} caracteres.")));
    }
    Ok(mensagem.to_string())
}

pub async fn veredito(http: &reqwest::Client, api: &str, pastas: &Pastas, id: &str, status: &str, mensagem: &str) -> Resultado<()> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(Erro::Validacao("Teste inválido.".into()));
    }
    let mensagem = validar_veredito(status, mensagem)?;
    let corpo = serde_json::json!({ "status": status, "mensagem": mensagem });
    pedido(http, api, pastas, reqwest::Method::POST, &format!("/v1/tester/testes/{id}/veredito"), Some(corpo)).await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Servidor que responde uma vez com `status` e `corpo` e devolve a requisição recebida.
    async fn servidor(status: &'static str, corpo: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap();
            let r = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}", corpo.len());
            let _ = s.write_all(r.as_bytes()).await;
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (base, h)
    }

    #[test]
    fn token_fica_cifrado_e_sai_apaga() {
        cofre::chave_de_teste();
        let (_d, p) = Pastas::temporarias();
        assert!(!ativo(&p));
        guardar(&p, "segredo-tester-123", &Acesso { nome: "Ana".into(), desde: None }).unwrap();
        let no_disco = std::fs::read_to_string(caminho(&p)).unwrap();
        assert!(!no_disco.contains("segredo-tester-123"), "{no_disco}");
        assert!(ativo(&p));
        assert_eq!(token(&p).as_deref(), Some("segredo-tester-123"));
        assert_eq!(acesso(&p).unwrap().nome, "Ana");
        assert!(!serde_json::to_string(&acesso(&p).unwrap()).unwrap().contains("segredo"));
        sair(&p);
        assert!(!ativo(&p) && token(&p).is_none());
    }

    #[test]
    fn endpoint_do_updater() {
        assert_eq!(endpoint_atualizacao(ENDPOINT_ESTAVEL, false), ENDPOINT_ESTAVEL);
        assert_eq!(
            endpoint_atualizacao(ENDPOINT_ESTAVEL, true),
            "https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases/download/canal-tester/latest.json"
        );
        // Fora do GitHub não inventa endereço: fica no estável.
        assert_eq!(endpoint_atualizacao("https://exemplo.com/latest.json", true), "https://exemplo.com/latest.json");
    }

    #[test]
    fn manifesto_so_https_ou_da_api() {
        assert!(manifesto_permitido("https://x/m.json", "http://127.0.0.1:8790"));
        assert!(manifesto_permitido("http://127.0.0.1:8790/v1/mod/teste.json", "http://127.0.0.1:8790/"));
        assert!(!manifesto_permitido("http://malicioso/m.json", "http://127.0.0.1:8790"));
        assert!(!manifesto_permitido("file:///etc/passwd", "http://127.0.0.1:8790"));
    }

    #[test]
    fn le_a_lista_de_testes() {
        let l = ler_testes(
            br#"[{"id":"t1","produto":"mod","versao":"1.2.0-beta.1","titulo":"Novo HUD","notas":"n","instrucoes":"i","criadoEm":"2026-12-01T00:00:00Z","status":"aberto","downloads":{"manifestoUrl":"https://x/m.json"},"meuVeredito":{"status":"bugada","mensagem":"caiu","em":"2026-12-02T00:00:00Z"}},
                 {"id":"t2","produto":"launcher","versao":"1.0.3","titulo":"","notas":"","instrucoes":"","criadoEm":"2026-12-01T00:00:00Z","status":"aberto","downloads":{"releaseUrl":"https://x/r"}}]"#,
        )
        .unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].downloads.manifesto_url.as_deref(), Some("https://x/m.json"));
        assert_eq!(l[0].meu_veredito.as_ref().unwrap().status, "bugada");
        assert!(l[1].meu_veredito.is_none() && l[1].produto == "launcher");
        let tela = serde_json::to_string(&l[0]).unwrap();
        assert!(tela.contains("\"meuVeredito\"") && tela.contains("\"manifestoUrl\""));
        assert!(ler_testes(b"{}").is_err());
    }

    #[test]
    fn regras_do_veredito() {
        assert_eq!(validar_veredito("aprovada", "  ").unwrap(), "");
        assert!(validar_veredito("bugada", " ").is_err());
        assert_eq!(validar_veredito("bugada", " travou ").unwrap(), "travou");
        assert!(validar_veredito("talvez", "x").is_err());
        assert!(validar_veredito("bugada", &"a".repeat(2001)).is_err());
        assert!(validar_veredito("bugada", &"ã".repeat(2000)).is_ok());
    }

    #[test]
    fn erros_do_resgate() {
        assert_eq!(erro_resgate(404), Some("Essa key não existe"));
        assert_eq!(erro_resgate(409), Some("Essa key já foi usada"));
        assert_eq!(erro_resgate(403), Some("Essa key foi revogada"));
        assert_eq!(erro_resgate(500), None);
    }

    #[tokio::test]
    async fn resgate_grava_e_pedidos_usam_bearer() {
        cofre::chave_de_teste();
        let (_d, p) = Pastas::temporarias();
        let (api, h) = servidor("200 OK", r#"{"testerToken":"tok-xyz","nome":"Ana"}"#).await;
        let a = resgatar(&reqwest::Client::new(), &api, &p, "KEY-1", "Ana", "abc", Some("42")).await.unwrap();
        assert_eq!(a.nome, "Ana");
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/tester/resgatar "), "{req}");
        assert!(req.contains(r#""discordId":"42""#), "{req}");
        assert_eq!(token(&p).as_deref(), Some("tok-xyz"));

        let (api, h) = servidor("200 OK", "[]").await;
        assert!(testes(&reqwest::Client::new(), &api, &p).await.unwrap().is_empty());
        assert!(h.await.unwrap().to_lowercase().contains("authorization: bearer tok-xyz"));

        // 403 em /eu: acesso removido, o modo tester desliga.
        let (api, _h) = servidor("403 Forbidden", r#"{"erro":"revogado"}"#).await;
        assert_eq!(eu(&reqwest::Client::new(), &api, &p).await.unwrap(), None);
        assert!(!ativo(&p));
    }

    #[tokio::test]
    async fn resgate_com_key_usada() {
        let (_d, p) = Pastas::temporarias();
        let (api, _h) = servidor("409 Conflict", r#"{"erro":"usada"}"#).await;
        let e = resgatar(&reqwest::Client::new(), &api, &p, "KEY-1", "Ana", "abc", None).await.unwrap_err();
        assert!(e.to_string().contains("Essa key já foi usada"), "{e}");
        assert!(!ativo(&p));
    }
}
