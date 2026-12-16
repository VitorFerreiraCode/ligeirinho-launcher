//! Vincular a conta do Discord: OAuth2 com redirecionamento para um servidor loopback que só
//! existe durante o fluxo. O launcher recebe o `code`, a API troca por dados da conta e (quando
//! pode) coloca a pessoa no servidor do Ligeirinho.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use url::Url;

use crate::config::VinculoDiscord;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

pub const PORTA: u16 = 47613;
const REDIRECT: &str = "http://127.0.0.1:47613/discord/callback";
const TEMPO_MAX: Duration = Duration::from_secs(180);

/// O que a tela recebe: o vínculo salvo e se a pessoa entrou no servidor agora.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoVinculo {
    pub vinculo: VinculoDiscord,
    /// Token em claro devolvido pela API: quem chama guarda cifrado no cofre e não manda para a tela.
    #[serde(skip)]
    pub token_vinculo: Option<String>,
    pub entrou_no_servidor: bool,
    pub ja_estava: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaApi {
    /// Ausente em servidores antigos.
    #[serde(default)]
    token_vinculo: Option<String>,
    id: String,
    usuario: String,
    #[serde(default)]
    nome_exibicao: Option<String>,
    #[serde(default)]
    avatar_url: Option<String>,
    #[serde(default)]
    entrou_no_servidor: bool,
    #[serde(default)]
    ja_estava: bool,
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
}

fn url_autorizacao(client_id: &str, state: &str) -> Resultado<String> {
    if client_id.is_empty() || !client_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(Erro::Login("Esta versão do Ligeirinho foi compilada sem o ID do Discord, então não dá para vincular.".into()));
    }
    let mut u = Url::parse("https://discord.com/oauth2/authorize").expect("url fixa");
    u.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("scope", "identify guilds.join")
        .append_pair("redirect_uri", REDIRECT)
        .append_pair("state", state)
        .append_pair("prompt", "consent");
    Ok(u.into())
}

fn novo_state() -> Resultado<String> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).map_err(|e| Erro::Validacao(format!("não foi possível gerar o código de segurança: {e}")))?;
    Ok(hex::encode(b))
}

fn pagina(titulo: &str, texto: &str) -> String {
    format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\"><title>Ligeirinho</title>\
         <body style=\"font-family:system-ui,sans-serif;background:#16121f;color:#f3effa;display:grid;place-items:center;min-height:100vh;margin:0\">\
         <main style=\"text-align:center;padding:24px\"><h1 style=\"margin:0 0 8px\">{titulo}</h1><p style=\"margin:0;opacity:.8\">{texto}</p></main></body></html>"
    )
}

async fn responder(s: &mut TcpStream, status: &str, corpo: &str) {
    let r = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{corpo}",
        corpo.len()
    );
    let _ = s.write_all(r.as_bytes()).await;
    let _ = s.shutdown().await;
}

/// Alvo (caminho + query) da primeira linha de um GET.
fn alvo_da_requisicao(texto: &str) -> Option<&str> {
    let linha = texto.lines().next()?;
    let mut p = linha.split_whitespace();
    (p.next()? == "GET").then_some(())?;
    p.next()
}

/// Espera o redirecionamento do Discord e devolve o `code` (já com o state conferido).
async fn esperar_codigo(listener: TcpListener, state: &str) -> Resultado<String> {
    loop {
        let (mut s, _) = listener.accept().await.map_err(|e| Erro::Validacao(format!("erro no servidor local: {e}")))?;
        let mut buf = vec![0u8; 8192];
        let n = match tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf)).await {
            Ok(Ok(n)) => n,
            _ => continue,
        };
        let texto = String::from_utf8_lossy(&buf[..n]).into_owned();
        let Some(url) = alvo_da_requisicao(&texto).and_then(|a| Url::parse(&format!("http://127.0.0.1{a}")).ok()) else {
            responder(&mut s, "400 Bad Request", &pagina("Pedido inválido", "Volte ao Ligeirinho e tente de novo.")).await;
            continue;
        };
        if url.path() != "/discord/callback" {
            responder(&mut s, "404 Not Found", &pagina("Página não encontrada", "Você pode fechar esta aba.")).await;
            continue;
        }
        let pega = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
        if pega("state").as_deref() != Some(state) {
            responder(&mut s, "400 Bad Request", &pagina("Link de outra sessão", "Volte ao Ligeirinho e comece a vincular de novo.")).await;
            continue;
        }
        if pega("error").is_some() {
            responder(&mut s, "200 OK", &pagina("Vínculo cancelado", "Você não autorizou o Discord. Pode fechar esta aba.")).await;
            return Err(Erro::Login("Você não autorizou o Discord.".into()));
        }
        let Some(code) = pega("code").filter(|c| !c.is_empty() && c.len() <= 512) else {
            responder(&mut s, "400 Bad Request", &pagina("Faltou o código", "Volte ao Ligeirinho e tente de novo.")).await;
            continue;
        };
        responder(&mut s, "200 OK", &pagina("Discord vinculado!", "Pode fechar esta aba e voltar ao Ligeirinho.")).await;
        return Ok(code);
    }
}

/// O `code` do Discord, ou o erro de quem cancelou ou deixou passar `tempo`.
async fn codigo_ou_desistir(listener: TcpListener, state: &str, tempo: Duration, cancelar: oneshot::Receiver<()>) -> Resultado<String> {
    tokio::select! {
        r = tokio::time::timeout(tempo, esperar_codigo(listener, state)) => {
            r.map_err(|_| Erro::Login("O tempo para autorizar acabou. Tente de novo.".into()))?
        }
        _ = cancelar => Err(Erro::Cancelado),
    }
}

/// Fluxo completo: abre o navegador, espera a autorização (até 3 min ou `cancelar`) e troca o code na API.
pub async fn vincular(
    http: &reqwest::Client,
    api: &str,
    client_id: &str,
    abrir: &(dyn Fn(&str) + Sync),
    cancelar: oneshot::Receiver<()>,
) -> Resultado<ResultadoVinculo> {
    let state = novo_state()?;
    let autorizar = url_autorizacao(client_id, &state)?;
    let listener = TcpListener::bind(("127.0.0.1", PORTA))
        .await
        .map_err(|_| Erro::Login("A porta local 47613 está em uso. Feche o que a usa (ou outra janela de vínculo) e tente de novo.".into()))?;
    abrir(&autorizar);

    let code = codigo_ou_desistir(listener, &state, TEMPO_MAX, cancelar).await?;

    let url = format!("{}/v1/discord/vincular", api.trim_end_matches('/'));
    let resp = http
        .post(&url)
        .timeout(Duration::from_secs(30))
        .json(&serde_json::json!({ "code": code, "redirectUri": REDIRECT }))
        .enviar_api()
        .await
        .map_err(|e| Erro::Api(format!("Não consegui falar com o servidor do Ligeirinho: {e}")))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let msg = resp.json::<ErroApi>().await.ok().and_then(|e| e.erro).unwrap_or_else(|| format!("O servidor respondeu {status}."));
        return Err(Erro::Api(msg));
    }
    let r: RespostaApi = resp.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))?;
    // Sem o token, o painel de admin e o desvincular não funcionam: melhor avisar do que fingir sucesso.
    let token = r
        .token_vinculo
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Erro::Api("O servidor não devolveu a chave do vínculo do Discord. Tente vincular de novo em instantes.".into()))?;
    let nome = r.nome_exibicao.filter(|n| !n.is_empty()).unwrap_or_else(|| r.usuario.clone());
    Ok(ResultadoVinculo {
        token_vinculo: Some(token),
        vinculo: VinculoDiscord {
            id: r.id,
            usuario: r.usuario,
            nome_exibicao: nome,
            avatar_url: r.avatar_url,
            vinculado_em: chrono::Utc::now().to_rfc3339(),
            token_vinculo: None,
        },
        entrou_no_servidor: r.entrou_no_servidor,
        ja_estava: r.ja_estava,
    })
}

/// Avisa a API que o vínculo acabou, com o token do vínculo (em claro). Falha não importa: o
/// vínculo local já foi apagado. Sem token (vínculo antigo) a API recusa; só o admin apaga esses.
pub async fn desvincular(http: &reqwest::Client, api: &str, id: &str, token: Option<&str>) {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return;
    }
    let Some(token) = token.filter(|t| !t.is_empty()) else { return };
    let url = format!("{}/v1/discord/vinculo/{id}", api.trim_end_matches('/'));
    let _ = http.delete(&url).bearer_auth(token).timeout(Duration::from_secs(10)).enviar_api().await;
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Servidor mínimo que responde 204 a tudo e devolve o texto da requisição recebida.
    async fn servidor_eco() -> (String, tokio::task::JoinHandle<String>) {
        let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = s.read(&mut buf).await.unwrap();
            let _ = s.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n").await;
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (base, h)
    }

    #[test]
    fn sem_client_id_da_erro_claro() {
        for id in ["", "abc"] {
            assert!(url_autorizacao(id, "s").unwrap_err().to_string().contains("sem o ID do Discord"));
        }
        assert!(url_autorizacao("123", "s").unwrap().starts_with("https://discord.com/oauth2/authorize?client_id=123&"));
    }

    #[tokio::test]
    async fn espera_acaba_no_tempo() {
        let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let (_tx, rx) = oneshot::channel();
        let e = codigo_ou_desistir(l, "s", Duration::from_millis(50), rx).await.unwrap_err();
        assert_eq!(e.to_string(), "O tempo para autorizar acabou. Tente de novo.");
    }

    #[tokio::test]
    async fn desvincular_manda_o_token_no_bearer() {
        let (base, h) = servidor_eco().await;
        desvincular(&reqwest::Client::new(), &base, "123", Some("segredo-abc")).await;
        let req = h.await.unwrap().to_lowercase();
        assert!(req.starts_with("delete /v1/discord/vinculo/123 "), "{req}");
        assert!(req.contains("authorization: bearer segredo-abc"), "{req}");
    }

    #[tokio::test]
    async fn desvincular_sem_token_nem_chama_a_api() {
        // Porta sem ninguém: se tentasse chamar, só falharia em silêncio; o ponto é não travar nem entrar em pânico.
        desvincular(&reqwest::Client::new(), "http://127.0.0.1:9", "123", None).await;
        desvincular(&reqwest::Client::new(), "http://127.0.0.1:9", "12 3", Some("x")).await;
    }

    #[test]
    fn resposta_da_api_com_e_sem_token() {
        let nova: RespostaApi = serde_json::from_str(r#"{"tokenVinculo":"abc","id":"1","usuario":"u"}"#).unwrap();
        assert_eq!(nova.token_vinculo.as_deref(), Some("abc"));
        let antiga: RespostaApi = serde_json::from_str(r#"{"id":"1","usuario":"u"}"#).unwrap();
        assert_eq!(antiga.token_vinculo, None);
    }

    #[test]
    fn token_nao_vai_para_a_tela() {
        let r = ResultadoVinculo {
            vinculo: VinculoDiscord::default(),
            token_vinculo: Some("segredo".into()),
            entrou_no_servidor: false,
            ja_estava: true,
        };
        assert!(!serde_json::to_string(&r).unwrap().contains("segredo"));
    }
}
