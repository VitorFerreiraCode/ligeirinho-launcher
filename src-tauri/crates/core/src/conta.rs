//! Conta do jogador na API do Ligeirinho: cargos, premium, selos e keys.
//!
//! Entra com o token do Minecraft da conta ativa ([`entrar`]) e guarda o token da API cifrado pelo
//! mesmo cofre das contas (`<dados>/conta.json`, nunca em texto puro), com a última resposta da API
//! para mostrar os selos sem internet.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::contas::cofre;
use crate::dispositivo;
use crate::sessao::Sessao;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

const TEMPO_MAX: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Premium {
    #[serde(default, deserialize_with = "nulo")]
    pub ativo: bool,
    #[serde(default, deserialize_with = "nulo")]
    pub vitalicio: bool,
    #[serde(default, deserialize_with = "data")]
    pub ate: Option<String>,
}

/// Situação deste computador na lista da conta.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DispositivoConta {
    /// `false` = saiu da lista porque a conta entrou em computadores demais.
    #[serde(default = "sim")]
    pub ativo: bool,
    #[serde(default, deserialize_with = "data")]
    pub removido_em: Option<String>,
}

fn sim() -> bool {
    true
}

/// O que a tela vê: nunca o token.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conta {
    pub uuid: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub cargos: Vec<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub premium: Premium,
    #[serde(default, deserialize_with = "nulo")]
    pub selos: Vec<String>,
    #[serde(default)]
    pub discord_id: Option<String>,
    /// Maior nível da conta (ausente em API antiga).
    #[serde(default)]
    pub nivel: Option<String>,
    #[serde(default)]
    pub dispositivo: Option<DispositivoConta>,
}

impl Conta {
    pub fn tem_cargo(&self, cargo: &str) -> bool {
        self.cargos.iter().any(|c| c == cargo)
    }
}

/// Resposta de ativar uma key: o que ela liberou e a conta já atualizada.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ativacao {
    pub tipo: String,
    pub conta: Conta,
}

/// O que fica no disco: o token só cifrado.
#[derive(Serialize, Deserialize)]
struct Guardado {
    token: String,
    conta: Conta,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaEntrar {
    conta_token: String,
    conta: Conta,
}

/// `/v1/conta/eu` responde a conta direto ou dentro de `{conta}`.
#[derive(Deserialize)]
#[serde(untagged)]
enum RespostaEu {
    Dentro { conta: Conta },
    Direto(Conta),
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
}

/// `null` vira o valor padrão.
pub(crate) fn nulo<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Data em texto (ISO) ou em milissegundos; a tela recebe sempre texto.
pub(crate) fn data<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::String(s)) if !s.is_empty() => Some(s),
        Some(Value::Number(n)) => n.as_i64().and_then(chrono::DateTime::from_timestamp_millis).map(|t| t.to_rfc3339()),
        _ => None,
    })
}

fn caminho(dados: &Path) -> PathBuf {
    dados.join(crate::client_mod::arquivo_de_acesso("conta"))
}

fn ler(dados: &Path) -> Option<Guardado> {
    crate::arquivos::ler_json::<Guardado>(&caminho(dados)).filter(|g| !g.token.is_empty())
}

/// Última conta conhecida, sem tocar na rede. `None` = ninguém entrou na API.
pub fn atual(dados: &Path) -> Option<Conta> {
    ler(dados).map(|g| g.conta)
}

/// Token da conta em claro, só para o cabeçalho Authorization. Ilegível = sem conta.
pub fn token(dados: &Path) -> Option<String> {
    let g = ler(dados)?;
    if cofre::protecao().is_none() {
        // O chaveiro bloqueia: abre numa thread própria, fora do runtime de quem chamou.
        let raiz = dados.to_path_buf();
        let _ = std::thread::spawn(move || cofre::iniciar(&raiz)).join();
    }
    cofre::abrir(&g.token).ok()
}

pub(crate) fn guardar(dados: &Path, token: &str, conta: &Conta) -> Resultado<()> {
    crate::salvos::marcar(false);
    crate::arquivos::gravar_json(&caminho(dados), &Guardado { token: cofre::proteger(token)?, conta: conta.clone() })
}

/// Troca só os dados da conta, sem mexer no token cifrado.
fn atualizar(dados: &Path, conta: &Conta) -> Resultado<()> {
    crate::salvos::marcar(false);
    match ler(dados) {
        Some(g) => crate::arquivos::gravar_json(&caminho(dados), &Guardado { token: g.token, conta: conta.clone() }),
        None => Ok(()),
    }
}

/// Esquece a conta da API (apaga o token guardado).
pub fn sair(dados: &Path) {
    let _ = std::fs::remove_file(caminho(dados));
}

/// Esquece a conta guardada se ela não for a do jogador `uuid` (trocou de conta no launcher).
pub fn manter_so(dados: &Path, uuid: &str) {
    let limpo = |u: &str| u.replace('-', "").to_lowercase();
    if atual(dados).is_some_and(|c| limpo(&c.uuid) != limpo(uuid)) {
        sair(dados);
    }
}

fn url(api: &str, caminho: &str) -> String {
    format!("{}{caminho}", api.trim_end_matches('/'))
}

fn sem_conexao(e: reqwest::Error) -> Erro {
    crate::salvos::marcar(true);
    Erro::ForaDoAr(format!("Não consegui falar com o servidor do Ligeirinho: {e}"))
}

fn invalida(e: reqwest::Error) -> Erro {
    Erro::Api(format!("Resposta inválida do servidor: {e}"))
}

async fn erro_da_api(resp: reqwest::Response) -> Erro {
    let status = resp.status();
    let erro = resp.json::<ErroApi>().await.ok().and_then(|e| e.erro).filter(|e| !e.is_empty());
    Erro::Api(match erro.as_deref() {
        Some("token_minecraft_invalido" | "perfil_minecraft_invalido") => "O servidor não confirmou a sua conta do Minecraft. Entre de novo em Contas.".into(),
        Some("minecraft_indisponivel") => "O Minecraft não respondeu agora. Tente de novo daqui a pouco.".into(),
        Some(e) => e.to_string(),
        // 5xx sem explicação da API: ela caiu (ou o proxy na frente dela respondeu).
        None if status.is_server_error() => {
            crate::salvos::marcar(true);
            return Erro::ForaDoAr(format!("O servidor respondeu {status}."));
        }
        None => format!("O servidor respondeu {status}."),
    })
}

/// Entra na API com a sessão do Minecraft e guarda o token da conta.
pub async fn entrar(http: &reqwest::Client, api: &str, dados: &Path, sessao: &Sessao) -> Resultado<Conta> {
    let resp = http
        .post(url(api, "/v1/conta/entrar"))
        .header(dispositivo::CABECALHO, dispositivo::deste(dados).id)
        .timeout(TEMPO_MAX)
        .json(&json!({ "minecraftToken": sessao.token }))
        .enviar_api()
        .await
        .map_err(sem_conexao)?;
    if !resp.status().is_success() {
        return Err(erro_da_api(resp).await);
    }
    let r: RespostaEntrar = resp.json().await.map_err(invalida)?;
    if r.conta_token.is_empty() {
        return Err(Erro::Api("Resposta inválida do servidor: veio sem token.".into()));
    }
    if cofre::protecao().is_none() {
        let raiz = dados.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || cofre::iniciar(&raiz)).await;
    }
    guardar(dados, &r.conta_token, &r.conta)?;
    Ok(r.conta)
}

/// Confere a conta na API e guarda a resposta. Só o 401 (token vencido) esquece a conta.
pub async fn eu(http: &reqwest::Client, api: &str, dados: &Path) -> Resultado<Option<Conta>> {
    let Some(token) = token(dados) else { return Ok(None) };
    let resp = http.get(url(api, "/v1/conta/eu")).header(dispositivo::CABECALHO, dispositivo::deste(dados).id).bearer_auth(token).timeout(TEMPO_MAX).enviar_api().await.map_err(sem_conexao)?;
    if resp.status().as_u16() == 401 {
        sair(dados);
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(erro_da_api(resp).await);
    }
    let conta = match resp.json::<RespostaEu>().await.map_err(invalida)? {
        RespostaEu::Dentro { conta } | RespostaEu::Direto(conta) => conta,
    };
    atualizar(dados, &conta)?;
    Ok(Some(conta))
}

/// Ativa uma key de qualquer tipo. `Ok(None)` = o token da conta venceu: entre de novo e repita.
pub async fn ativar(http: &reqwest::Client, api: &str, dados: &Path, key: &str, discord_id: Option<&str>) -> Resultado<Option<Ativacao>> {
    let key = key.trim();
    if key.is_empty() || key.len() > 128 {
        return Err(Erro::Validacao("Essa key não existe".into()));
    }
    let Some(token) = token(dados) else { return Ok(None) };
    let mut corpo = json!({ "key": key });
    if let Some(d) = discord_id.filter(|d| !d.is_empty()) {
        corpo["discordId"] = d.into();
    }
    let resp = http.post(url(api, "/v1/keys/ativar")).header(dispositivo::CABECALHO, dispositivo::deste(dados).id).bearer_auth(token).timeout(TEMPO_MAX).json(&corpo).enviar_api().await.map_err(sem_conexao)?;
    if resp.status().as_u16() == 401 {
        sair(dados);
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(erro_da_api(resp).await);
    }
    let r: Ativacao = resp.json().await.map_err(invalida)?;
    atualizar(dados, &r.conta)?;
    Ok(Some(r))
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A requisição inteira: cabeçalhos e o corpo do tamanho do `Content-Length`.
    pub(crate) async fn ler_requisicao(s: &mut tokio::net::TcpStream) -> Vec<u8> {
        let mut req = Vec::new();
        loop {
            let n = s.read_buf(&mut req).await.unwrap();
            let fim = req.windows(4).position(|j| j == b"\r\n\r\n");
            let completa = fim.is_some_and(|f| {
                let cabecalhos = String::from_utf8_lossy(&req[..f]).to_lowercase();
                let tamanho = cabecalhos.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
                req.len() >= f + 4 + tamanho
            });
            if n == 0 || completa {
                return req;
            }
        }
    }

    pub(crate) async fn responder(s: &mut tokio::net::TcpStream, status: &str, corpo: &str) {
        let r = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}", corpo.len());
        let _ = s.write_all(r.as_bytes()).await;
    }

    /// Servidor que responde uma vez com `status` e `corpo` e devolve a requisição.
    pub(crate) async fn servidor(status: &'static str, corpo: &'static str) -> (String, tokio::task::JoinHandle<Vec<u8>>) {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let req = ler_requisicao(&mut s).await;
            responder(&mut s, status, corpo).await;
            req
        });
        (base, h)
    }

    fn conta(uuid: &str, cargos: &[&str]) -> Conta {
        Conta { uuid: uuid.into(), nome: "Ana".into(), cargos: cargos.iter().map(|c| c.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn token_fica_cifrado_e_sair_limpa() {
        cofre::chave_de_teste();
        let d = tempfile::tempdir().unwrap();
        assert!(token(d.path()).is_none() && atual(d.path()).is_none());
        guardar(d.path(), "segredo-conta-123", &conta("abc", &["tester"])).unwrap();
        let no_disco = std::fs::read_to_string(caminho(d.path())).unwrap();
        assert!(!no_disco.contains("segredo-conta-123"), "{no_disco}");
        assert_eq!(token(d.path()).as_deref(), Some("segredo-conta-123"));
        assert!(atual(d.path()).unwrap().tem_cargo("tester"));

        // Atualizar a conta não perde o token.
        atualizar(d.path(), &conta("abc", &[])).unwrap();
        assert_eq!(token(d.path()).as_deref(), Some("segredo-conta-123"));
        assert!(!atual(d.path()).unwrap().tem_cargo("tester"));

        // A mesma conta (com hífens e maiúsculas) fica; outra conta limpa.
        manter_so(d.path(), "A-BC");
        assert!(token(d.path()).is_some());
        manter_so(d.path(), "outra");
        assert!(token(d.path()).is_none() && !caminho(d.path()).exists());
    }

    #[test]
    fn le_conta_e_selos_nos_dois_formatos() {
        let direto = r#"{"uuid":"abc","nome":"Ana","cargos":["tester","dev"],"premium":{"ativo":true,"vitalicio":false,"ate":"2027-01-01T00:00:00.000Z"},"selos":["beta","premium","tester","dev"],"discordId":"42"}"#;
        for corpo in [direto.to_string(), format!(r#"{{"conta":{direto}}}"#)] {
            let c = match serde_json::from_str::<RespostaEu>(&corpo).unwrap() {
                RespostaEu::Dentro { conta } | RespostaEu::Direto(conta) => conta,
            };
            assert_eq!(c.selos, ["beta", "premium", "tester", "dev"]);
            assert!(c.tem_cargo("dev") && !c.tem_cargo("owner"));
            assert_eq!(c.premium, Premium { ativo: true, vitalicio: false, ate: Some("2027-01-01T00:00:00.000Z".into()) });
            assert_eq!(c.discord_id.as_deref(), Some("42"));
        }
        let vazia: Conta = serde_json::from_str(r#"{"uuid":"abc","nome":null,"cargos":null,"premium":{"ativo":true,"vitalicio":true,"ate":null},"selos":null}"#).unwrap();
        assert!(vazia.selos.is_empty() && vazia.premium.vitalicio && vazia.premium.ate.is_none());
        assert!(serde_json::from_str::<RespostaEu>(r#"{"erro":"x"}"#).is_err());
    }

    #[tokio::test]
    async fn entra_ativa_key_e_401_esquece() {
        cofre::chave_de_teste();
        let d = tempfile::tempdir().unwrap();
        let http = reqwest::Client::new();
        let sessao = Sessao { nome: "Ana".into(), uuid: "abc".into(), token: "mc-tok".into(), tipo: "msa".into(), xuid: None, offline: false };

        let (api, h) = servidor("200 OK", r#"{"contaToken":"tok-conta","conta":{"uuid":"abc","nome":"Ana","selos":["beta"]}}"#).await;
        assert_eq!(entrar(&http, &api, d.path(), &sessao).await.unwrap().selos, ["beta"]);
        let req = String::from_utf8(h.await.unwrap()).unwrap();
        assert!(req.starts_with("POST /v1/conta/entrar ") && req.contains(r#""minecraftToken":"mc-tok""#), "{req}");
        assert_eq!(token(d.path()).as_deref(), Some("tok-conta"));

        let (api, h) = servidor("200 OK", r#"{"tipo":"tester","conta":{"uuid":"abc","nome":"Ana","cargos":["tester"]}}"#).await;
        assert_eq!(ativar(&http, &api, d.path(), " LIG-1 ", Some("42")).await.unwrap().unwrap().tipo, "tester");
        let req = String::from_utf8(h.await.unwrap()).unwrap();
        assert!(req.to_lowercase().contains("authorization: bearer tok-conta"), "{req}");
        assert!(req.contains(r#""key":"LIG-1""#) && req.contains(r#""discordId":"42""#), "{req}");
        assert!(atual(d.path()).unwrap().tem_cargo("tester"));

        // Key recusada mostra o erro da API e não mexe na conta.
        let (api, _h) = servidor("410 Gone", r#"{"erro":"Essa key expirou"}"#).await;
        assert_eq!(ativar(&http, &api, d.path(), "LIG-2", None).await.unwrap_err().to_string(), "Essa key expirou");
        assert!(token(d.path()).is_some());

        let (api, _h) = servidor("401 Unauthorized", r#"{"erro":"não autorizado"}"#).await;
        assert!(eu(&http, &api, d.path()).await.unwrap().is_none());
        assert!(token(d.path()).is_none());
    }
}
