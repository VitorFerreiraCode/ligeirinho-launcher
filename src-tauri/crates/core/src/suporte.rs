//! Envio ao suporte do Ligeirinho: um `json` e arquivos no mesmo multipart, com a recusa da API
//! virando uma mensagem pronta para a tela.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::paths::Pastas;
use crate::tester::{Arquivo, TEMPO_ENVIO, escolher_log, formulario, ler_print, preparar_log};
use crate::versao::EnviarApi;
use crate::{Erro, Resultado, conta, dispositivo};

const TITULO_MAX: usize = 120;
const DESCRICAO_MAX: usize = 4000;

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
    let descricao = campo(&bug.descricao, DESCRICAO_MAX, "Conte o que aconteceu.", "A descrição passou de 4000 caracteres.")?;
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
        for ruim in [Bug { titulo: " ".into(), ..bug() }, Bug { descricao: "x".repeat(4001), ..bug() }, Bug { onde: "site".into(), ..bug() }, Bug { print: Some("data:image/png;base64,AAAA".into()), ..bug() }] {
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

    #[test]
    fn recusa_vira_mensagem() {
        assert_eq!(mensagem(429, r#"{"erro":"Espere um pouco.","esperarSegundos":90}"#.as_bytes()), "Espere um pouco. Tente de novo em 2 min.");
        assert_eq!(mensagem(429, br#"{"esperarSegundos":30}"#), "Você já enviou há pouco tempo. Tente de novo em 30 s.");
        assert_eq!(mensagem(403, r#"{"erro":"suspensa","mensagem":"Conta suspensa até amanhã."}"#.as_bytes()), "Conta suspensa até amanhã.");
        assert!(mensagem(500, b"<html>").contains("500"));
    }
}
