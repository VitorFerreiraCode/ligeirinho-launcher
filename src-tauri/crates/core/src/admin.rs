//! Painel de admin: a sessão sai do vínculo do Discord e fica cifrada pelo mesmo cofre das contas
//! (`<dados>/admin.json`, nunca em texto puro).
//!
//! Liga em [`entrar`] (grava o arquivo) e desliga em [`sair`] (apaga o arquivo), também quando
//! qualquer rota de admin responde 401/403.

use std::path::PathBuf;
use std::time::Duration;

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::config::VinculoDiscord;
use crate::contas::cofre;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

const AVISO_MAX: usize = 1800;
const NOTA_MAX: usize = 200;
const TEMPO_MAX: Duration = Duration::from_secs(30);

/// O que fica no disco: a sessão só cifrada.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guardado {
    sessao: String,
    nome: String,
    #[serde(default)]
    expira_em: Option<String>,
}

/// O que a tela vê: nunca a sessão.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Acesso {
    pub nome: String,
    pub expira_em: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaSessao {
    sessao: String,
    #[serde(default, deserialize_with = "data")]
    expira_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    nome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Membro {
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default)]
    pub apelido: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub tester: bool,
    #[serde(default, deserialize_with = "nulo")]
    pub tem_key_ativa: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pessoa {
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub discord_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nota: String,
    #[serde(default, deserialize_with = "data")]
    pub criada_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub revogada: bool,
    #[serde(default)]
    pub convidado: Option<Pessoa>,
    #[serde(default, deserialize_with = "data")]
    pub resgatada_em: Option<String>,
    #[serde(default)]
    pub resgatada_por: Option<Pessoa>,
    #[serde(default, deserialize_with = "data")]
    pub ultimo_acesso: Option<String>,
}

#[derive(Deserialize)]
struct KeysNovas {
    keys: Vec<KeyNova>,
}

#[derive(Deserialize)]
struct KeyNova {
    key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Online {
    #[serde(default, deserialize_with = "nulo")]
    pub launcher_aberto: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub jogando: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub usuarios: Vec<Usuario>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usuario {
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub uuid: String,
    #[serde(default, deserialize_with = "nulo")]
    pub estado: String,
    #[serde(default)]
    pub versao_minecraft: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    /// Versão do client ou só sim/não: a tela mostra os dois.
    #[serde(default)]
    pub ligeirinho: Option<Value>,
    #[serde(default)]
    pub servidor: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Teste {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub produto: String,
    pub versao: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "data")]
    pub criado_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub aprovadas: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub bugadas: u32,
    /// Quando o aviso foi mandado no canal de testes. `None` = ainda não avisado.
    #[serde(default, deserialize_with = "data")]
    pub avisado_em: Option<String>,
    /// Só no detalhe.
    #[serde(default, deserialize_with = "nulo")]
    pub vereditos: Vec<Veredito>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Veredito {
    #[serde(deserialize_with = "texto")]
    pub tester: String,
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub mensagem: String,
    #[serde(default, deserialize_with = "data")]
    pub em: Option<String>,
}

/// Item da fila do Discord. A API manda em snake_case; a tela recebe em camelCase.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ItemFila {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tentativas: u32,
    #[serde(default)]
    pub ultimo_erro: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub criado_em: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publicacao {
    #[serde(default)]
    pub acompanhar_url: Option<String>,
}

/// Resultado de mandar o aviso no canal.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AvisoTeste {
    /// Mensagem da API quando o teste já tinha sido avisado (409): nada foi mandado.
    pub ja_avisado: Option<String>,
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
    /// Motivo técnico curto; a tela mostra na linha de baixo.
    detalhe: Option<String>,
}

/// `null` vira o valor padrão.
fn nulo<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Texto que pode vir como número (ids do banco) ou como `{nome}`.
fn texto<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        Value::Object(o) if o.get("nome").is_some_and(Value::is_string) => Ok(o["nome"].as_str().unwrap_or_default().to_string()),
        _ => Err(serde::de::Error::custom("esperava um texto")),
    }
}

/// Data em texto (ISO) ou em milissegundos; a tela recebe sempre texto.
fn data<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::String(s)) if !s.is_empty() => Some(s),
        Some(Value::Number(n)) => n.as_i64().and_then(chrono::DateTime::from_timestamp_millis).map(|t| t.to_rfc3339()),
        _ => None,
    })
}

fn caminho(pastas: &Pastas) -> PathBuf {
    pastas.raiz.join("admin.json")
}

fn ler(pastas: &Pastas) -> Option<Guardado> {
    crate::arquivos::ler_json::<Guardado>(&caminho(pastas)).filter(|g| !g.sessao.is_empty())
}

/// Nome e validade da sessão guardada, sem tocar na rede. `None` = painel desligado.
pub fn acesso(pastas: &Pastas) -> Option<Acesso> {
    ler(pastas).map(|g| Acesso { nome: g.nome, expira_em: g.expira_em })
}

fn guardar(pastas: &Pastas, sessao: &str, acesso: &Acesso) -> Resultado<()> {
    let g = Guardado { sessao: cofre::proteger(sessao)?, nome: acesso.nome.clone(), expira_em: acesso.expira_em.clone() };
    crate::arquivos::gravar_json(&caminho(pastas), &g)
}

fn apagar(pastas: &Pastas) {
    let _ = std::fs::remove_file(caminho(pastas));
}

/// Garante a chave do cofre (o chaveiro bloqueia, então roda fora do runtime).
async fn garantir_cofre(pastas: &Pastas) {
    if cofre::protecao().is_none() {
        let raiz = pastas.raiz.clone();
        let _ = tokio::task::spawn_blocking(move || cofre::iniciar(&raiz)).await;
    }
}

/// Sessão em claro, só para o cabeçalho Authorization.
async fn sessao(pastas: &Pastas) -> Option<String> {
    let g = ler(pastas)?;
    garantir_cofre(pastas).await;
    cofre::abrir(&g.sessao).ok()
}

fn url(api: &str, caminho: &str) -> String {
    format!("{}{caminho}", api.trim_end_matches('/'))
}

fn sem_conexao(e: reqwest::Error) -> Erro {
    Erro::Api(format!("Não consegui falar com o servidor do Ligeirinho: {e}"))
}

async fn erro_da_api(resp: reqwest::Response) -> Option<String> {
    let e = resp.json::<ErroApi>().await.ok()?;
    let erro = e.erro.filter(|t| !t.is_empty())?;
    Some(match e.detalhe.filter(|t| !t.is_empty()) {
        Some(detalhe) => format!("{erro}\n{detalhe}"),
        None => erro,
    })
}

async fn corpo<T: DeserializeOwned>(resp: reqwest::Response) -> Resultado<T> {
    resp.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
}

/// Abre a sessão de admin com o vínculo do Discord guardado no launcher.
pub async fn entrar(http: &reqwest::Client, api: &str, pastas: &Pastas, vinculo: Option<&VinculoDiscord>) -> Resultado<Acesso> {
    let vinculo = vinculo.ok_or_else(|| Erro::Validacao("Vincule o seu Discord primeiro".into()))?;
    garantir_cofre(pastas).await;
    let token = vinculo
        .token_vinculo
        .as_deref()
        .and_then(|c| cofre::abrir(c).ok())
        .ok_or_else(|| Erro::Validacao("O seu vínculo do Discord precisa ser refeito: desvincule e vincule de novo.".into()))?;
    let resp = http
        .post(url(api, "/v1/admin/sessao"))
        .timeout(TEMPO_MAX)
        .json(&json!({ "discordId": vinculo.id, "tokenVinculo": token }))
        .send()
        .await
        .map_err(sem_conexao)?;
    match resp.status().as_u16() {
        401 => return Err(Erro::Api("O seu vínculo do Discord não vale mais: desvincule e vincule de novo.".into())),
        403 => return Err(Erro::Api("Sua conta do Discord não tem permissão de administrador no servidor.".into())),
        _ if !resp.status().is_success() => {
            let status = resp.status();
            return Err(Erro::Api(erro_da_api(resp).await.unwrap_or_else(|| format!("O servidor respondeu {status}."))));
        }
        _ => {}
    }
    let r: RespostaSessao = corpo(resp).await?;
    if r.sessao.is_empty() {
        return Err(Erro::Api("Resposta inválida do servidor: veio sem sessão.".into()));
    }
    let nome = if r.nome.is_empty() { vinculo.nome_exibicao.clone() } else { r.nome };
    let acesso = Acesso { nome, expira_em: r.expira_em };
    guardar(pastas, &r.sessao, &acesso)?;
    Ok(acesso)
}

/// Sai do painel: apaga a sessão daqui e avisa a API (se ela não responder, tudo bem).
pub async fn sair(http: &reqwest::Client, api: &str, pastas: &Pastas) {
    let sessao = sessao(pastas).await;
    apagar(pastas);
    if let Some(s) = sessao {
        let _ = http.delete(url(api, "/v1/admin/sessao")).bearer_auth(s).timeout(Duration::from_secs(10)).send().await;
    }
}

/// Pedido autenticado, com a resposta ainda sem conferir (ver [`conferir`]).
async fn enviar(http: &reqwest::Client, api: &str, pastas: &Pastas, metodo: Method, caminho: &str, dados: Option<Value>) -> Resultado<reqwest::Response> {
    let Some(s) = sessao(pastas).await else {
        apagar(pastas);
        return Err(Erro::Api("Entre no painel de admin de novo.".into()));
    };
    let mut req = http.request(metodo, url(api, caminho)).bearer_auth(s).timeout(TEMPO_MAX);
    if let Some(d) = dados {
        req = req.json(&d);
    }
    req.send().await.map_err(sem_conexao)
}

/// Deixa passar só o sucesso. 401/403 encerram a sessão guardada e devolvem o motivo.
async fn conferir(pastas: &Pastas, resp: reqwest::Response) -> Resultado<reqwest::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let padrao = match status.as_u16() {
        401 => "A sua sessão de admin acabou. Entre de novo.".to_string(),
        403 => "Sua conta do Discord não tem permissão de administrador no servidor.".to_string(),
        _ => format!("O servidor respondeu {status}."),
    };
    if matches!(status.as_u16(), 401 | 403) {
        apagar(pastas);
    }
    Err(Erro::Api(erro_da_api(resp).await.unwrap_or(padrao)))
}

/// Id que vai no caminho da URL.
fn conferir_id(id: &str) -> Resultado<&str> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(Erro::Validacao("Identificador inválido.".into()));
    }
    Ok(id)
}

fn conferir_nota(nota: &str) -> Resultado<&str> {
    let nota = nota.trim();
    if nota.chars().count() > NOTA_MAX {
        return Err(Erro::Validacao(format!("A nota passou de {NOTA_MAX} caracteres.")));
    }
    Ok(nota)
}

/// Acesso de quem está no painel: os dados da conexão para cada pedido.
pub struct Painel<'a> {
    pub http: &'a reqwest::Client,
    pub api: &'a str,
    pub pastas: &'a Pastas,
}

impl Painel<'_> {
    async fn ler<T: DeserializeOwned>(&self, caminho: &str) -> Resultado<T> {
        corpo(self.mandar(Method::GET, caminho, None).await?).await
    }

    async fn mandar(&self, metodo: Method, caminho: &str, dados: Option<Value>) -> Resultado<reqwest::Response> {
        conferir(self.pastas, enviar(self.http, self.api, self.pastas, metodo, caminho, dados).await?).await
    }

    /// Confere a sessão na API.
    pub async fn eu(&self) -> Resultado<()> {
        self.mandar(Method::GET, "/v1/admin/eu", None).await.map(drop)
    }

    pub async fn membros(&self, busca: &str, so_testers: bool) -> Resultado<Vec<Membro>> {
        let busca: String = url::form_urlencoded::byte_serialize(busca.trim().as_bytes()).collect();
        let filtro = if so_testers { "&soTesters=1" } else { "" };
        self.ler(&format!("/v1/admin/discord/membros?busca={busca}{filtro}")).await
    }

    /// Cria a key e põe a DM na fila do Discord.
    pub async fn convidar(&self, discord_id: &str, nota: &str) -> Resultado<()> {
        let mut dados = json!({ "discordId": conferir_id(discord_id)? });
        let nota = conferir_nota(nota)?;
        if !nota.is_empty() {
            dados["nota"] = nota.into();
        }
        self.mandar(Method::POST, "/v1/admin/tester/convidar", Some(dados)).await.map(drop)
    }

    pub async fn keys(&self) -> Resultado<Vec<Key>> {
        self.ler("/v1/admin/tester/keys").await
    }

    /// Gera uma key para copiar. É a única vez em que ela aparece em claro.
    pub async fn gerar_key(&self, nota: &str) -> Resultado<String> {
        let dados = json!({ "quantidade": 1, "nota": conferir_nota(nota)? });
        let r: KeysNovas = corpo(self.mandar(Method::POST, "/v1/admin/tester/keys", Some(dados)).await?).await?;
        r.keys.into_iter().next().map(|k| k.key).ok_or_else(|| Erro::Api("Resposta inválida do servidor: veio sem key.".into()))
    }

    pub async fn revogar_key(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::DELETE, &format!("/v1/admin/tester/keys/{}", conferir_id(id)?), None).await.map(drop)
    }

    pub async fn online(&self) -> Resultado<Online> {
        self.ler("/v1/admin/online").await
    }

    pub async fn testes(&self) -> Resultado<Vec<Teste>> {
        self.ler("/v1/admin/testes").await
    }

    /// Teste com os vereditos, no mesmo objeto ou separado em `{teste, vereditos}`.
    pub async fn teste(&self, id: &str) -> Resultado<Teste> {
        let mut v: Value = self.ler(&format!("/v1/admin/testes/{}", conferir_id(id)?)).await?;
        if v["teste"].is_object() {
            let mut teste = v["teste"].take();
            if v["vereditos"].is_array() {
                teste["vereditos"] = v["vereditos"].take();
            }
            v = teste;
        }
        serde_json::from_value(v).map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
    }

    pub async fn encerrar_teste(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::PATCH, &format!("/v1/admin/testes/{}", conferir_id(id)?), Some(json!({ "status": "encerrado" }))).await.map(drop)
    }

    pub async fn publicar_teste(&self, id: &str, versao: &str) -> Resultado<Publicacao> {
        let dados = json!({ "confirmarVersao": versao.trim() });
        corpo(self.mandar(Method::POST, &format!("/v1/admin/testes/{}/publicar", conferir_id(id)?), Some(dados)).await?).await
    }

    /// Manda o aviso do teste no canal. Se ele já foi avisado, só manda de novo com `forcar`.
    pub async fn avisar_teste(&self, id: &str, forcar: bool) -> Resultado<AvisoTeste> {
        let caminho = format!("/v1/admin/testes/{}/avisar", conferir_id(id)?);
        let resp = enviar(self.http, self.api, self.pastas, Method::POST, &caminho, Some(json!({ "forcar": forcar }))).await?;
        if resp.status() == reqwest::StatusCode::CONFLICT {
            let motivo = erro_da_api(resp).await.unwrap_or_else(|| "Este teste já foi avisado no canal.".into());
            return Ok(AvisoTeste { ja_avisado: Some(motivo) });
        }
        conferir(self.pastas, resp).await?;
        Ok(AvisoTeste { ja_avisado: None })
    }

    pub async fn fila(&self, status: &str) -> Resultado<Vec<ItemFila>> {
        if !matches!(status, "pendente" | "falhou" | "enviado") {
            return Err(Erro::Validacao("Filtro da fila inválido.".into()));
        }
        self.ler(&format!("/v1/admin/discord/fila?status={status}")).await
    }

    pub async fn reenviar(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::POST, &format!("/v1/admin/discord/fila/{}/reenviar", conferir_id(id)?), None).await.map(drop)
    }

    pub async fn aviso(&self, mensagem: &str) -> Resultado<()> {
        let mensagem = mensagem.trim();
        if mensagem.is_empty() {
            return Err(Erro::Validacao("Escreva o aviso antes de mandar.".into()));
        }
        if mensagem.chars().count() > AVISO_MAX {
            return Err(Erro::Validacao(format!("O aviso passou de {AVISO_MAX} caracteres.")));
        }
        self.mandar(Method::POST, "/v1/admin/testes/aviso", Some(json!({ "mensagem": mensagem }))).await.map(drop)
    }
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
            let mut recebido = Vec::new();
            let mut buf = [0u8; 4096];
            // Cabeçalho e corpo podem chegar em pacotes separados.
            loop {
                let n = s.read(&mut buf).await.unwrap();
                recebido.extend_from_slice(&buf[..n]);
                let texto = String::from_utf8_lossy(&recebido).to_lowercase();
                let completo = texto.split_once("\r\n\r\n").is_some_and(|(cab, corpo)| {
                    let tamanho = cab.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0usize);
                    corpo.len() >= tamanho
                });
                if n == 0 || completo {
                    break;
                }
            }
            let r = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}", corpo.len());
            let _ = s.write_all(r.as_bytes()).await;
            String::from_utf8_lossy(&recebido).into_owned()
        });
        (base, h)
    }

    fn com_sessao() -> (tempfile::TempDir, Pastas) {
        cofre::chave_de_teste();
        let (d, p) = Pastas::temporarias();
        guardar(&p, "sessao-secreta", &Acesso { nome: "Ana".into(), expira_em: None }).unwrap();
        (d, p)
    }

    fn vinculo() -> VinculoDiscord {
        cofre::chave_de_teste();
        VinculoDiscord { id: "42".into(), nome_exibicao: "Ana".into(), token_vinculo: Some(cofre::proteger("tok-vinculo").unwrap()), ..Default::default() }
    }

    #[tokio::test]
    async fn entrar_guarda_a_sessao_cifrada_e_os_pedidos_usam_bearer() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let http = reqwest::Client::new();
        let (api, h) = servidor("200 OK", r#"{"sessao":"sessao-secreta","expiraEm":"2026-12-16T00:00:00Z","nome":"Ana"}"#).await;
        let a = entrar(&http, &api, &p, Some(&v)).await.unwrap();
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/sessao "), "{req}");
        assert!(req.contains(r#""discordId":"42""#) && req.contains(r#""tokenVinculo":"tok-vinculo""#), "{req}");
        assert_eq!(acesso(&p), Some(a.clone()));
        assert_eq!(a.expira_em.as_deref(), Some("2026-12-16T00:00:00Z"));
        assert!(!std::fs::read_to_string(caminho(&p)).unwrap().contains("sessao-secreta"));
        assert!(!serde_json::to_string(&a).unwrap().contains("secreta"));

        let (api, h) = servidor("200 OK", "[]").await;
        assert!(Painel { http: &http, api: &api, pastas: &p }.membros("José & cia", true).await.unwrap().is_empty());
        let req = h.await.unwrap();
        assert!(req.starts_with("GET /v1/admin/discord/membros?busca=Jos%C3%A9+%26+cia&soTesters=1 "), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer sessao-secreta"), "{req}");
    }

    #[tokio::test]
    async fn entrar_recusado_nao_guarda_nada() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let http = reqwest::Client::new();
        let e = entrar(&http, "http://127.0.0.1:9", &p, None).await.unwrap_err();
        assert_eq!(e.to_string(), "Vincule o seu Discord primeiro");
        let antigo = VinculoDiscord { token_vinculo: None, ..v.clone() };
        let e = entrar(&http, "http://127.0.0.1:9", &p, Some(&antigo)).await.unwrap_err();
        assert!(e.to_string().contains("precisa ser refeito"), "{e}");
        for (status, texto) in [("401 Unauthorized", "não vale mais"), ("403 Forbidden", "não tem permissão de administrador")] {
            let (api, _h) = servidor(status, "{}").await;
            let e = entrar(&http, &api, &p, Some(&v)).await.unwrap_err();
            assert!(e.to_string().contains(texto), "{e}");
        }
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn sair_apaga_a_sessao_e_avisa_a_api() {
        let (_d, p) = com_sessao();
        let (api, h) = servidor("204 No Content", "").await;
        sair(&reqwest::Client::new(), &api, &p).await;
        assert!(acesso(&p).is_none() && !caminho(&p).exists());
        let req = h.await.unwrap();
        assert!(req.starts_with("DELETE /v1/admin/sessao "), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer sessao-secreta"), "{req}");

        // API fora do ar: a sessão some daqui do mesmo jeito.
        let (_d, p) = com_sessao();
        sair(&reqwest::Client::new(), "http://127.0.0.1:9", &p).await;
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn recusa_401_e_403_derrubam_a_sessao_com_o_motivo() {
        let http = reqwest::Client::new();
        for (status, corpo, motivo) in [
            ("401 Unauthorized", "{}", "A sua sessão de admin acabou. Entre de novo."),
            ("403 Forbidden", r#"{"erro":"Você não é mais admin."}"#, "Você não é mais admin."),
        ] {
            let (_d, p) = com_sessao();
            let (api, _h) = servidor(status, corpo).await;
            let e = Painel { http: &http, api: &api, pastas: &p }.online().await.unwrap_err();
            assert_eq!(e.to_string(), motivo);
            assert!(acesso(&p).is_none(), "{status} devia derrubar a sessão");
        }
    }

    #[tokio::test]
    async fn outros_erros_mantem_a_sessao() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, _h) = servidor("503 Service Unavailable", r#"{"erro":"Falta configurar o GitHub."}"#).await;
        let e = Painel { http: &http, api: &api, pastas: &p }.publicar_teste("t1", "1.0.3").await.unwrap_err();
        assert_eq!(e.to_string(), "Falta configurar o GitHub.");
        assert!(Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p }.eu().await.is_err());
        assert!(acesso(&p).is_some());
    }

    #[test]
    fn id_em_numero_ou_texto_e_data_em_iso_ou_ms() {
        let fila: Vec<ItemFila> = serde_json::from_str(
            r#"[{"id":7,"tipo":"dm","teste_id":null,"tentativas":3,"ultimo_erro":"DM fechada","criado_em":1764547200000},
                {"id":"f-8","tipo":"canal","tentativas":null,"ultimo_erro":null,"criado_em":"2025-12-01T00:00:00Z"}]"#,
        )
        .unwrap();
        assert_eq!((fila[0].id.as_str(), fila[1].id.as_str()), ("7", "f-8"));
        assert_eq!(fila[0].criado_em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert_eq!(fila[1].criado_em.as_deref(), Some("2025-12-01T00:00:00Z"));
        assert_eq!(fila[1].tentativas, 0);
        let tela = serde_json::to_string(&fila[0]).unwrap();
        assert!(tela.contains("\"ultimoErro\"") && tela.contains("\"criadoEm\""), "{tela}");
        assert!(serde_json::from_str::<ItemFila>(r#"{"id":null}"#).is_err());
    }

    #[test]
    fn le_membros_keys_e_online() {
        let m: Membro = serde_json::from_str(r#"{"id":"1","nome":"ana","apelido":null,"avatarUrl":null,"tester":true,"temKeyAtiva":false}"#).unwrap();
        assert!(m.tester && !m.tem_key_ativa && m.apelido.is_none());

        let k: Vec<Key> = serde_json::from_str(
            r#"[{"id":1,"nota":null,"criadaEm":1764547200000,"revogada":false,"convidado":{"discordId":"42","nome":"Ana"},
                 "resgatadaEm":"2025-12-02T00:00:00Z","resgatadaPor":{"nome":"AnaMC","uuid":"abc","discordId":null},"ultimoAcesso":null},
                {"id":"k2","nota":"amigo","criadaEm":"2025-12-01T00:00:00Z","revogada":true}]"#,
        )
        .unwrap();
        assert_eq!((k[0].id.as_str(), k[0].nota.as_str()), ("1", ""));
        assert_eq!(k[0].convidado.as_ref().unwrap().discord_id.as_deref(), Some("42"));
        assert_eq!(k[0].resgatada_por.as_ref().unwrap().nome, "AnaMC");
        assert!(k[0].ultimo_acesso.is_none() && k[1].revogada && k[1].convidado.is_none());

        let o: Online = serde_json::from_str(
            r#"{"launcherAberto":2,"jogando":1,"usuarios":[{"nome":"Ana","uuid":"abc","estado":"jogando","versaoMinecraft":"1.8.9","ligeirinho":true,"desde":1764547200000}]}"#,
        )
        .unwrap();
        assert_eq!((o.launcher_aberto, o.jogando, o.usuarios.len()), (2, 1, 1));
        assert!(o.usuarios[0].desde.is_some() && o.usuarios[0].servidor.is_none());
    }

    #[test]
    fn le_quando_o_teste_foi_avisado() {
        let t: Vec<Teste> = serde_json::from_str(
            r#"[{"id":1,"versao":"1.0.0","avisadoEm":null},{"id":2,"versao":"1.0.1"},
                {"id":3,"versao":"1.0.2","avisadoEm":"2025-12-01T00:00:00Z"},{"id":4,"versao":"1.0.3","avisadoEm":1764547200000}]"#,
        )
        .unwrap();
        assert!(t[0].avisado_em.is_none() && t[1].avisado_em.is_none());
        assert_eq!(t[2].avisado_em.as_deref(), Some("2025-12-01T00:00:00Z"));
        assert_eq!(t[3].avisado_em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert!(serde_json::to_string(&t[2]).unwrap().contains(r#""avisadoEm":"2025-12-01T00:00:00Z""#));
    }

    #[tokio::test]
    async fn avisar_teste_devolve_o_409_e_forca_o_reenvio() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor("409 Conflict", r#"{"erro":"Este teste já foi avisado."}"#).await;
        let r = Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", false).await.unwrap();
        assert_eq!(r.ja_avisado.as_deref(), Some("Este teste já foi avisado."));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/testes/5/avisar ") && req.contains(r#""forcar":false"#), "{req}");
        assert!(acesso(&p).is_some());

        let (api, h) = servidor("200 OK", r#"{"fila":7}"#).await;
        let r = Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", true).await.unwrap();
        assert!(r.ja_avisado.is_none());
        assert!(h.await.unwrap().contains(r#""forcar":true"#));

        let (api, _h) = servidor("401 Unauthorized", "{}").await;
        assert!(Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", false).await.is_err());
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn le_o_detalhe_do_teste_nos_dois_formatos() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        for corpo in [
            r#"{"id":5,"produto":"mod","versao":"1.2.0","titulo":null,"status":"aberto","criadoEm":1764547200000,"aprovadas":1,"bugadas":0,"vereditos":[{"tester":"Ana","status":"aprovada","mensagem":null,"em":1764547200000}]}"#,
            r#"{"teste":{"id":"5","produto":"mod","versao":"1.2.0","status":"aberto","aprovadas":1,"bugadas":0},"vereditos":[{"tester":{"nome":"Ana"},"status":"aprovada","mensagem":"","em":"2025-12-01T00:00:00Z"}]}"#,
        ] {
            let (api, h) = servidor("200 OK", corpo).await;
            let t = Painel { http: &http, api: &api, pastas: &p }.teste("5").await.unwrap();
            assert!(h.await.unwrap().starts_with("GET /v1/admin/testes/5 "));
            assert_eq!((t.id.as_str(), t.aprovadas, t.vereditos.len()), ("5", 1, 1));
            assert_eq!(t.vereditos[0].tester, "Ana");
            assert!(t.vereditos[0].em.is_some());
        }
    }
}
