//! Envio ao suporte do Ligeirinho: um `json` e arquivos no mesmo multipart, com a recusa da API
//! virando uma mensagem pronta para a tela.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::paths::Pastas;
use crate::tester::{Arquivo, TEMPO_ENVIO, escolher_log, formulario, ler_print, preparar_log};
use crate::versao::EnviarApi;
use crate::{Erro, Resultado, conta, dispositivo};

const TITULO_MAX: usize = 120;
/// O mesmo limite da API: acima dele, ela recusa o relato.
const DESCRICAO_MAX: usize = 2000;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Recusa {
    #[serde(deserialize_with = "crate::conta::nulo")]
    erro: String,
    #[serde(deserialize_with = "crate::conta::nulo")]
    mensagem: String,
    esperar_segundos: Option<u64>,
}

/// O que a API disse; no 429, com quanto falta para tentar de novo.
fn mensagem(status: u16, corpo: &[u8]) -> String {
    let r: Recusa = serde_json::from_slice(corpo).unwrap_or_default();
    let dita = [r.mensagem, r.erro].into_iter().find(|t| !t.trim().is_empty());
    let texto = dita.unwrap_or_else(|| match status {
        403 => "A sua conta não pode enviar relatos agora.".into(),
        413 => "O envio ficou grande demais. Tire o print ou o log e tente de novo.".into(),
        429 => "Você já enviou há pouco tempo.".into(),
        _ => format!("O servidor respondeu com erro {status}. Tente de novo daqui a pouco."),
    });
    match r.esperar_segundos.filter(|s| status == 429 && *s > 0) {
        Some(s) if s < 60 => format!("{texto} Tente de novo em {s} s."),
        Some(s) => format!("{texto} Tente de novo em {} min.", s.div_ceil(60)),
        None => texto,
    }
}

/// `dados` é a pasta do launcher, para ir com a conta e o computador; `None` manda anônimo.
pub(crate) async fn enviar(http: &reqwest::Client, api: &str, caminho: &str, dados: Option<&Path>, json: &serde_json::Value, arquivos: &[Arquivo]) -> Resultado<()> {
    let url = format!("{}{caminho}", api.trim_end_matches('/'));
    let pedido = |token: Option<&str>| {
        let mut p = http.post(&url).timeout(TEMPO_ENVIO).multipart(formulario(&json.to_string(), arquivos));
        if let Some(d) = dados {
            p = p.header(dispositivo::CABECALHO, dispositivo::deste(d).id);
        }
        if let Some(t) = token {
            p = p.bearer_auth(t);
        }
        p.enviar_api()
    };
    let sem_conexao = |_| Erro::Api("Não consegui falar com o servidor do Ligeirinho. Confira a internet e tente de novo.".into());
    let token = dados.and_then(conta::token);
    let mut resp = pedido(token.as_deref()).await.map_err(sem_conexao)?;
    // Login vencido não impede o relato: vai sem a conta.
    if token.is_some() && resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        resp = pedido(None).await.map_err(sem_conexao)?;
    }
    let status = resp.status();
    if status.is_success() {
        return Ok(());
    }
    Err(Erro::Api(mensagem(status.as_u16(), &resp.bytes().await.unwrap_or_default())))
}

/// O que o jogador preencheu em "Relatar um bug".
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bug {
    pub titulo: String,
    pub descricao: String,
    /// `launcher` ou `jogo`.
    pub onde: String,
    /// Imagem em data URL.
    #[serde(default)]
    pub print: Option<String>,
    pub enviar_log: bool,
}

/// O que o launcher acrescenta ao relato.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ambiente {
    pub versao_launcher: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versao_minecraft: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loader: Option<String>,
    pub so: String,
}

fn campo(texto: &str, max: usize, vazio: &str, longo: &str) -> Resultado<String> {
    let t = texto.trim();
    match t.chars().count() {
        0 => Err(Erro::Validacao(vazio.into())),
        n if n > max => Err(Erro::Validacao(longo.into())),
        _ => Ok(t.to_string()),
    }
}

/// O campo `json` e os arquivos, já conferidos. `log` só é lido se o jogador deixou a caixa marcada.
fn montar(bug: &Bug, ambiente: &Ambiente, log: impl FnOnce() -> Option<String>) -> Resultado<(serde_json::Value, Vec<Arquivo>)> {
    let titulo = campo(&bug.titulo, TITULO_MAX, "Escreva um título.", "O título passou de 120 caracteres.")?;
    let descricao = campo(&bug.descricao, DESCRICAO_MAX, "Conte o que aconteceu.", "A descrição passou de 2000 caracteres.")?;
    if !matches!(bug.onde.as_str(), "launcher" | "jogo") {
        return Err(Erro::Validacao("Escolha onde o bug acontece.".into()));
    }
    let mut json = serde_json::to_value(ambiente).unwrap_or_default();
    json["titulo"] = titulo.into();
    json["descricao"] = descricao.into();
    json["onde"] = bug.onde.clone().into();
    let mut arquivos = Vec::new();
    if let Some(p) = &bug.print {
        let print = ler_print("bug", p)?;
        arquivos.push(Arquivo { campo: "print".into(), ..print });
    }
    if bug.enviar_log {
        arquivos.extend(log().map(|t| preparar_log(&t)));
    }
    Ok((json, arquivos))
}

/// Manda o relato de bug. Funciona sem login; com ele, vai com a conta.
pub async fn relatar_bug(http: &reqwest::Client, api: &str, pastas: &Pastas, bug: Bug, ambiente: Ambiente, instancia: Option<String>, log_launcher: String) -> Resultado<()> {
    let p = pastas.clone();
    // Ler, limpar e comprimir o log pode demorar: fora do runtime.
    let (json, arquivos) = tokio::task::spawn_blocking(move || montar(&bug, &ambiente, || escolher_log(&p, instancia.as_deref(), &log_launcher)))
        .await
        .map_err(|e| Erro::Validacao(format!("Não deu para montar o relato: {e}")))??;
    enviar(http, api, "/v1/bugs", Some(&pastas.raiz), &json, &arquivos).await
}

#[cfg(test)]
mod testes {
    use super::*;

    fn bug() -> Bug {
        Bug { titulo: " Trava ".into(), descricao: "ao abrir".into(), onde: "jogo".into(), print: Some("data:image/png;base64,iVBORw0KGgo=".into()), enviar_log: true }
    }

    fn ambiente() -> Ambiente {
        Ambiente { versao_launcher: "1.0.3".into(), versao_minecraft: Some("1.8.9".into()), loader: None, so: "Linux".into() }
    }

    #[test]
    fn relato_leva_print_e_log_so_se_marcado() {
        let (json, arquivos) = montar(&bug(), &ambiente(), || Some("linha".into())).unwrap();
        assert_eq!(json, serde_json::json!({ "titulo": "Trava", "descricao": "ao abrir", "onde": "jogo", "versaoLauncher": "1.0.3", "versaoMinecraft": "1.8.9", "so": "Linux" }));
        assert_eq!(arquivos.iter().map(|a| a.campo.as_str()).collect::<Vec<_>>(), ["print", "log"]);
        let sem = Bug { print: None, enviar_log: false, ..bug() };
        assert!(montar(&sem, &ambiente(), || panic!("não pode ler o log")).unwrap().1.is_empty());
        for ruim in [Bug { titulo: " ".into(), ..bug() }, Bug { descricao: "x".repeat(2001), ..bug() }, Bug { onde: "site".into(), ..bug() }, Bug { print: Some("data:image/png;base64,AAAA".into()), ..bug() }] {
            assert!(montar(&ruim, &ambiente(), || None).is_err(), "{ruim:?}");
        }
    }

    #[tokio::test]
    async fn bug_vai_sem_login_e_mostra_a_recusa() {
        let (_dir, p) = Pastas::temporarias();
        let (api, h) = crate::conta::testes::servidor("429 Too Many Requests", r#"{"erro":"Espere um pouco.","esperarSegundos":90}"#).await;
        let e = relatar_bug(&reqwest::Client::new(), &api, &p, bug(), ambiente(), None, "linha do launcher".into()).await.unwrap_err();
        assert!(e.to_string().contains("Espere um pouco. Tente de novo em 2 min."), "{e}");
        let req = String::from_utf8_lossy(&h.await.unwrap()).to_lowercase();
        assert!(req.starts_with("post /v1/bugs ") && req.contains("x-ligeirinho-dispositivo") && !req.contains("authorization"), "{req}");
    }

    /// Parte do multipart: campo, nome do arquivo, tipo e conteúdo.
    type Parte = (String, Option<String>, Option<String>, Vec<u8>);

    fn partes(cabecalhos: &str, corpo: &[u8]) -> Vec<Parte> {
        let limite = cabecalhos.split("boundary=").nth(1).expect("multipart com boundary").lines().next().unwrap().trim_matches('"');
        let marca = format!("--{limite}").into_bytes();
        let inicios: Vec<usize> = corpo.windows(marca.len()).enumerate().filter(|(_, j)| *j == marca).map(|(i, _)| i).collect();
        let entre = |t: &str, a: &str| t.split_once(a).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| v.to_string());
        inicios
            .windows(2)
            .map(|p| {
                let parte = &corpo[p[0] + marca.len() + 2..p[1] - 2];
                let fim = parte.windows(4).position(|j| j == b"\r\n\r\n").unwrap();
                let topo = String::from_utf8_lossy(&parte[..fim]).into_owned();
                let tipo = topo.lines().find_map(|l| l.to_lowercase().strip_prefix("content-type: ").map(str::to_string));
                (entre(&topo, " name=\"").unwrap(), entre(&topo, "filename=\""), tipo, parte[fim + 4..].to_vec())
            })
            .collect()
    }

    /// As regras de `POST /v1/bugs` na API (api/src/bugs.ts e envios.ts): conta, campos, print e log.
    fn responder_como_a_api(req: &[u8]) -> (&'static str, String) {
        let fim = req.windows(4).position(|j| j == b"\r\n\r\n").unwrap();
        let cabecalhos = String::from_utf8_lossy(&req[..fim]).into_owned();
        let erro = |status, e: &str| (status, serde_json::json!({ "erro": e }).to_string());
        if !cabecalhos.starts_with("POST /v1/bugs ") {
            return erro("404 Not Found", "Rota desconhecida.");
        }
        if !cabecalhos.lines().any(|l| l.eq_ignore_ascii_case("authorization: Bearer token-da-conta")) {
            return erro("401 Unauthorized", "Entre na sua conta para relatar um bug.");
        }
        let partes = partes(&cabecalhos, &req[fim + 4..]);
        let achar = |campo: &str| partes.iter().find(|p| p.0 == campo);
        let dados: serde_json::Value = achar("json").and_then(|p| serde_json::from_slice(&p.3).ok()).unwrap_or_default();
        let texto = |campo: &str, max: usize| dados[campo].as_str().is_some_and(|t| (1..=max).contains(&t.trim().encode_utf16().count()));
        let opcional = |campo: &str, max: usize| dados[campo].is_null() || texto(campo, max);
        if !matches!(dados["onde"].as_str(), Some("launcher" | "jogo")) {
            return erro("400 Bad Request", "O campo onde deve ser launcher ou jogo.");
        }
        if !(texto("titulo", 120) && texto("descricao", 2000) && texto("so", 200) && opcional("versaoLauncher", 64) && opcional("versaoMinecraft", 64) && opcional("loader", 32)) {
            return erro("400 Bad Request", "Campo fora do tamanho.");
        }
        if achar("print").is_some_and(|p| p.1.is_none() || !matches!(p.2.as_deref(), Some("image/png" | "image/jpeg" | "image/webp")) || p.3.len() > 8 << 20) {
            return erro("400 Bad Request", "O print deve ser PNG, JPG ou WebP de até 8 MB.");
        }
        if achar("log").is_some_and(|p| p.1.is_none() || p.3.len() > 2 << 20) {
            return erro("400 Bad Request", "O log deve ter até 2 MB.");
        }
        ("201 Created", r#"{"id":"1"}"#.into())
    }

    /// Servidor espelho: responde cada pedido pelas regras da API e guarda o pedido e o status dado.
    async fn espelho() -> (String, std::sync::Arc<std::sync::Mutex<Vec<(Vec<u8>, &'static str)>>>) {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let pedidos = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let p = pedidos.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let req = crate::conta::testes::ler_requisicao(&mut s).await;
                let (status, corpo) = responder_como_a_api(&req);
                p.lock().unwrap().push((req, status));
                crate::conta::testes::responder(&mut s, status, &corpo).await;
            }
        });
        (base, pedidos)
    }

    #[tokio::test]
    async fn bug_passa_no_contrato_da_api() {
        crate::contas::cofre::chave_de_teste();
        let (_dir, p, inst) = crate::arquivos::instancia_de_teste("pvp");
        crate::arquivos::escrever(&inst, &[("logs/latest.log", b"[x] [main/ERROR]: falhou --accessToken abc123\n")]);
        let (api, pedidos) = espelho().await;
        let http = reqwest::Client::new();
        let mandar = |b: Bug| relatar_bug(&http, &api, &p, b, ambiente(), Some("pvp".into()), String::new());

        // Sem login, a API recusa e o jogador lê o motivo.
        let e = mandar(bug()).await.unwrap_err();
        assert!(e.to_string().contains("Entre na sua conta para relatar um bug."), "{e}");

        // Com a conta: json, print e log aceitos, inclusive na descrição do tamanho máximo.
        let conta = crate::conta::Conta { uuid: "abc".into(), ..Default::default() };
        crate::conta::guardar(&p.raiz, "token-da-conta", &conta).unwrap();
        mandar(Bug { descricao: "ç".repeat(DESCRICAO_MAX), ..bug() }).await.unwrap();
        // Sem print e sem log também.
        mandar(Bug { print: None, enviar_log: false, ..bug() }).await.unwrap();

        let pedidos = pedidos.lock().unwrap();
        assert_eq!(pedidos.iter().map(|p| p.1).collect::<Vec<_>>(), ["401 Unauthorized", "201 Created", "201 Created"]);
        let campos = |req: &[u8]| {
            let fim = req.windows(4).position(|j| j == b"\r\n\r\n").unwrap();
            partes(&String::from_utf8_lossy(&req[..fim]), &req[fim + 4..])
        };
        let completo = campos(&pedidos[1].0);
        assert_eq!(completo.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["json", "print", "log"]);
        assert_eq!(completo[1].3, b"\x89PNG\r\n\x1a\n");
        let log = String::from_utf8_lossy(&completo[2].3);
        assert!(log.contains("falhou") && !log.contains("abc123"), "{log}");
        assert_eq!(campos(&pedidos[2].0).len(), 1);
    }

    #[test]
    fn recusa_vira_mensagem() {
        assert_eq!(mensagem(429, r#"{"erro":"Espere um pouco.","esperarSegundos":90}"#.as_bytes()), "Espere um pouco. Tente de novo em 2 min.");
        assert_eq!(mensagem(429, br#"{"esperarSegundos":30}"#), "Você já enviou há pouco tempo. Tente de novo em 30 s.");
        assert_eq!(mensagem(403, r#"{"erro":"suspensa","mensagem":"Conta suspensa até amanhã."}"#.as_bytes()), "Conta suspensa até amanhã.");
        assert!(mensagem(500, b"<html>").contains("500"));
    }
}
