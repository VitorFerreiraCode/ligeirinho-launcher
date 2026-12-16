//! Envio ao suporte do Ligeirinho: um `json` e arquivos no mesmo multipart, com a recusa da API
//! virando uma mensagem pronta para a tela.

use serde::Deserialize;

use crate::tester::{Arquivo, TEMPO_ENVIO, formulario};
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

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

pub(crate) async fn enviar(http: &reqwest::Client, api: &str, caminho: &str, token: Option<String>, json: &serde_json::Value, arquivos: &[Arquivo]) -> Resultado<()> {
    let mut pedido = http.post(format!("{}{caminho}", api.trim_end_matches('/'))).timeout(TEMPO_ENVIO).multipart(formulario(&json.to_string(), arquivos));
    if let Some(t) = token {
        pedido = pedido.bearer_auth(t);
    }
    let resp = pedido.enviar_api().await.map_err(|_| Erro::Api("Não consegui falar com o servidor do Ligeirinho. Confira a internet e tente de novo.".into()))?;
    let status = resp.status();
    if status.is_success() {
        return Ok(());
    }
    Err(Erro::Api(mensagem(status.as_u16(), &resp.bytes().await.unwrap_or_default())))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_vira_mensagem() {
        assert_eq!(mensagem(429, r#"{"erro":"Espere um pouco.","esperarSegundos":90}"#.as_bytes()), "Espere um pouco. Tente de novo em 2 min.");
        assert_eq!(mensagem(429, br#"{"esperarSegundos":30}"#), "Você já enviou há pouco tempo. Tente de novo em 30 s.");
        assert_eq!(mensagem(403, r#"{"erro":"suspensa","mensagem":"Conta suspensa até amanhã."}"#.as_bytes()), "Conta suspensa até amanhã.");
        assert!(mensagem(500, b"<html>").contains("500"));
    }
}
