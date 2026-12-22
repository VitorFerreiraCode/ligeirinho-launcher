//! Modo tester: lista de testes abertos e relato por item, com print e log.
//!
//! Liga com o cargo `tester` da conta na API ([`crate::conta`]) ou com o token antigo, de quem
//! resgatou a key antes das contas (`<dados>/tester.json`, cifrado pelo mesmo cofre). O token antigo
//! sai em [`sair`] e quando a API responde 401/403. Com o modo ligado, o updater usa o endpoint do
//! canal tester ([`endpoint_atualizacao`]).

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use reqwest::{Method, RequestBuilder};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::conta::{self, data, nulo};
use crate::contas::cofre;
use crate::paths::Pastas;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

/// Tag fixa da release que guarda o `latest.json` do canal tester.
pub const TAG_CANAL_TESTER: &str = "canal-tester";
/// Endpoint estável (o mesmo do `tauri.conf.json`), para quando a config não traz um.
pub const ENDPOINT_ESTAVEL: &str = "https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases/latest/download/latest.json";
const MENSAGEM_MAX: usize = 2000;
const DUVIDA_MAX: usize = 1000;
const PRINT_MAX: usize = 8 * 1024 * 1024;
const LOG_MAX: usize = 2 * 1024 * 1024;
/// Lê no máximo isto do fim do log antes de limpar e comprimir.
const LOG_LEITURA_MAX: u64 = 16 * 1024 * 1024;
const TEMPO_MAX: Duration = Duration::from_secs(20);
/// Prints e log podem demorar numa conexão lenta.
pub(crate) const TEMPO_ENVIO: Duration = Duration::from_secs(180);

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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Downloads {
    #[serde(default)]
    pub release_url: Option<String>,
    #[serde(default)]
    pub manifesto_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Relato {
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub mensagem: String,
    #[serde(default, deserialize_with = "data")]
    pub em: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pr {
    #[serde(default)]
    pub url: Option<String>,
}

/// Explicação do item para o botão "Não entendi".
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Detalhes {
    pub feito: String,
    pub objetivo: String,
    pub o_que_testar: String,
    pub passos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    #[serde(deserialize_with = "id_texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub descricao: String,
    #[serde(default)]
    pub detalhes: Option<Detalhes>,
    #[serde(default)]
    pub pr: Option<Pr>,
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default)]
    pub meu_relato: Option<Relato>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Teste {
    #[serde(deserialize_with = "id_texto")]
    pub id: String,
    pub produto: String,
    pub versao: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "data")]
    pub criado_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub downloads: Downloads,
    #[serde(default, deserialize_with = "nulo")]
    pub itens: Vec<Item>,
}

/// Resposta de um item, como a tela manda. `print` é a imagem em data URL.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resposta {
    pub item_id: String,
    pub status: String,
    #[serde(default)]
    pub mensagem: String,
    #[serde(default)]
    pub print: Option<String>,
}

/// Onde o teste foi feito.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sistema {
    pub so: String,
    pub versao_launcher: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versao_minecraft: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loader: Option<String>,
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
}

/// Id que pode vir como número (ids do banco).
fn id_texto<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(serde::de::Error::custom("esperava um id")),
    }
}

fn caminho(pastas: &Pastas) -> PathBuf {
    pastas.raiz.join(crate::client_mod::arquivo_de_acesso("tester"))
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

/// Conta da API com o cargo de tester.
fn conta_tester(pastas: &Pastas) -> Option<conta::Conta> {
    conta::atual(&pastas.raiz).filter(|c| c.tem_cargo("tester"))
}

/// Modo tester ligado (pelo cargo da conta ou pelo token antigo). No servidor de teste vale sempre:
/// o acesso foi conferido ao abrir, e a conta de lá começa sem cargo.
pub fn ativo(pastas: &Pastas) -> bool {
    crate::client_mod::em_teste() || conta_tester(pastas).is_some() || ler(pastas).is_some()
}

/// Só admin ou owner aponta o launcher para a API de um PR. Já no servidor de teste vale sempre: o
/// cargo é o da conta normal, conferido ao abrir, e a conta de lá começa sem cargo.
pub fn pode_usar_servidor_teste(pastas: &Pastas) -> bool {
    let manda = |n: &str| matches!(n, "admin" | "owner");
    crate::client_mod::em_teste()
        || conta::atual(&pastas.raiz).is_some_and(|c| c.cargos.iter().any(|n| manda(n)))
        || crate::admin::acesso(pastas).is_some_and(|a| manda(&a.nivel))
}

/// Nome e data do acesso, sem tocar na rede.
pub fn acesso(pastas: &Pastas) -> Option<Acesso> {
    let antigo = ler(pastas).map(|g| Acesso { nome: g.nome, desde: g.desde });
    antigo
        .or_else(|| conta_tester(pastas).map(|c| Acesso { nome: c.nome, desde: None }))
        .or_else(|| crate::client_mod::em_teste().then(|| Acesso { nome: "Servidor de teste".into(), desde: None }))
}

/// Cifra o token antigo e grava. Só os testes criam: keys novas valem para a conta.
#[cfg(test)]
fn guardar(pastas: &Pastas, token: &str, acesso: &Acesso) -> Resultado<()> {
    let g = Guardado { token: cofre::proteger(token)?, nome: acesso.nome.clone(), desde: acesso.desde.clone() };
    crate::arquivos::gravar_json(&caminho(pastas), &g)
}

/// Token antigo em claro (só para o cabeçalho Authorization).
fn token(pastas: &Pastas) -> Option<String> {
    ler(pastas).and_then(|g| cofre::abrir(&g.token).ok())
}

/// Apaga o token antigo. O cargo da conta, se houver, continua valendo.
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
    Erro::ForaDoAr(format!("Não consegui falar com o servidor do Ligeirinho: {e}"))
}

fn acesso_removido() -> Erro {
    Erro::Api("Seu acesso de tester foi removido. Se achar que é engano, fale com a equipe no Discord.".into())
}

/// Pedido autenticado: tenta o token da conta tester e depois o antigo. Num 401/403 o antigo é
/// apagado e a conta é conferida na API (que diz se o cargo ou o token caiu).
async fn pedido(http: &reqwest::Client, api: &str, pastas: &Pastas, metodo: Method, caminho: &str, montar: impl Fn(RequestBuilder) -> RequestBuilder + Sync) -> Resultado<reqwest::Response> {
    garantir_cofre(&pastas.raiz).await;
    let da_conta = conta_tester(pastas).and_then(|_| conta::token(&pastas.raiz)).map(|t| (true, t));
    let antigo = token(pastas).map(|t| (false, t));
    if da_conta.is_none() && antigo.is_none() {
        sair(pastas);
        return Err(Erro::Api("O modo tester não está ativo.".into()));
    }
    for (e_conta, token) in da_conta.into_iter().chain(antigo) {
        let este = crate::dispositivo::deste(&pastas.raiz).id;
        let req = http.request(metodo.clone(), format!("{}{caminho}", base(api))).header(crate::dispositivo::CABECALHO, este).bearer_auth(token).timeout(TEMPO_MAX);
        let resp = montar(req).enviar_api().await.map_err(sem_conexao)?;
        if matches!(resp.status().as_u16(), 401 | 403) {
            if e_conta {
                let _ = conta::eu(http, api, &pastas.raiz).await;
            } else {
                sair(pastas);
            }
            continue;
        }
        if !resp.status().is_success() {
            let caiu = resp.status().is_server_error();
            let mensagem = mensagem_de_erro(resp).await;
            return Err(if caiu { Erro::ForaDoAr(mensagem) } else { Erro::Api(mensagem) });
        }
        return Ok(resp);
    }
    if ativo(pastas) {
        return Err(Erro::Api("O servidor não aceitou o seu acesso de tester agora. Tente de novo daqui a pouco.".into()));
    }
    Err(acesso_removido())
}

/// Confere o acesso na API. `None` = acesso removido (o modo tester já foi desligado).
pub async fn eu(http: &reqwest::Client, api: &str, pastas: &Pastas) -> Resultado<Option<Acesso>> {
    // O cargo já vem conferido de quando a conta entra na API.
    if conta_tester(pastas).is_some() || !ativo(pastas) {
        return Ok(acesso(pastas));
    }
    match pedido(http, api, pastas, Method::GET, "/v1/tester/eu", |r| r).await {
        Ok(r) => {
            let a: Acesso = r.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))?;
            Ok(Some(a))
        }
        Err(_) if !ativo(pastas) => Ok(None),
        Err(e) => Err(e),
    }
}

pub async fn testes(http: &reqwest::Client, api: &str, pastas: &Pastas) -> Resultado<Vec<Teste>> {
    let r = pedido(http, api, pastas, Method::GET, "/v1/tester/testes", |r| r).await?;
    let bytes = r.bytes().await.map_err(sem_conexao)?;
    ler_testes(&bytes)
}

fn ler_testes(bytes: &[u8]) -> Resultado<Vec<Teste>> {
    serde_json::from_slice(bytes).map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
}

fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Confere a resposta de um item antes de mandar (mesmas regras da API).
fn validar_resposta(r: &Resposta) -> Resultado<String> {
    let mensagem = r.mensagem.trim();
    if !id_valido(&r.item_id) || !matches!(r.status.as_str(), "funcionando" | "com_bug" | "nao_funciona") {
        return Err(Erro::Validacao("Resposta inválida.".into()));
    }
    if r.status != "funcionando" && mensagem.is_empty() {
        return Err(Erro::Validacao("Conte o que aconteceu em cada item com problema.".into()));
    }
    if mensagem.chars().count() > MENSAGEM_MAX {
        return Err(Erro::Validacao(format!("A mensagem passou de {MENSAGEM_MAX} caracteres.")));
    }
    Ok(mensagem.to_string())
}

/// Arquivo do multipart do relato (também do suporte: crash e bug).
pub(crate) struct Arquivo {
    pub campo: String,
    pub nome: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// Print em data URL: confere o tamanho e o formato pelos bytes, não pelo que a URL diz.
pub(crate) fn ler_print(item: &str, url: &str) -> Resultado<Arquivo> {
    let invalida = || Erro::Validacao("O print precisa ser uma imagem PNG, JPG ou WebP.".into());
    let (_, dados) = url.split_once(";base64,").ok_or_else(invalida)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(dados).map_err(|_| invalida())?;
    if bytes.len() > PRINT_MAX {
        return Err(Erro::Validacao("O print passou de 8 MB.".into()));
    }
    let (ext, mime) = if bytes.starts_with(b"\x89PNG") {
        ("png", "image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        ("jpg", "image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        ("webp", "image/webp")
    } else {
        return Err(invalida());
    };
    Ok(Arquivo { campo: format!("print_{item}"), nome: format!("print_{item}.{ext}"), mime, bytes })
}

/// Fim do arquivo, até [`LOG_LEITURA_MAX`]. `None` se não existe ou está vazio.
fn ler_fim(arquivo: &Path) -> Option<String> {
    let mut f = std::fs::File::open(arquivo).ok()?;
    let tamanho = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(tamanho.saturating_sub(LOG_LEITURA_MAX))).ok()?;
    let mut bytes = Vec::new();
    f.take(LOG_LEITURA_MAX).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned()).filter(|t| !t.trim().is_empty())
}

/// Log que acompanha o relato: o `latest.log` da instância usada; sem ele, o do launcher.
pub(crate) fn escolher_log(pastas: &Pastas, instancia: Option<&str>, launcher: &str) -> Option<String> {
    instancia
        .and_then(|i| ler_fim(&pastas.instancia(i).join("logs").join("latest.log")))
        .or_else(|| Some(launcher.to_string()).filter(|t| !t.trim().is_empty()))
}

fn comprimir(texto: &str) -> Vec<u8> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    // Escrever num Vec não falha.
    let _ = gz.write_all(texto.as_bytes());
    gz.finish().unwrap_or_default()
}

/// Tira os dados sensíveis e, acima de 2 MB, comprime (cortando o início se ainda não couber).
pub(crate) fn preparar_log(texto: &str) -> Arquivo {
    let limpo = crate::logs::limpar(texto);
    if limpo.len() <= LOG_MAX {
        return Arquivo { campo: "log".into(), nome: "latest.log".into(), mime: "text/plain", bytes: limpo.into_bytes() };
    }
    let mut resto = limpo.as_str();
    let mut bytes = comprimir(resto);
    while bytes.len() > LOG_MAX {
        let mut meio = resto.len() / 2;
        while !resto.is_char_boundary(meio) {
            meio += 1;
        }
        resto = &resto[meio..];
        bytes = comprimir(resto);
    }
    Arquivo { campo: "log".into(), nome: "latest.log.gz".into(), mime: "application/gzip", bytes }
}

/// O campo `json` e os arquivos do relato, já conferidos.
fn montar_relato(respostas: &[Resposta], sistema: &Sistema, log: Option<String>) -> Resultado<(String, Vec<Arquivo>)> {
    if respostas.is_empty() {
        return Err(Erro::Validacao("Responda pelo menos um item.".into()));
    }
    let mut itens = Vec::new();
    let mut arquivos = Vec::new();
    for r in respostas {
        let mensagem = validar_resposta(r)?;
        itens.push(serde_json::json!({ "itemId": r.item_id, "status": r.status, "mensagem": mensagem }));
        if let Some(p) = r.print.as_deref().filter(|_| r.status != "funcionando") {
            arquivos.push(ler_print(&r.item_id, p)?);
        }
    }
    arquivos.extend(log.map(|t| preparar_log(&t)));
    Ok((serde_json::json!({ "itens": itens, "sistema": sistema }).to_string(), arquivos))
}

pub(crate) fn formulario(json: &str, arquivos: &[Arquivo]) -> reqwest::multipart::Form {
    arquivos.iter().fold(reqwest::multipart::Form::new().text("json", json.to_string()), |form, a| {
        let parte = reqwest::multipart::Part::bytes(a.bytes.clone()).file_name(a.nome.clone()).mime_str(a.mime).expect("mime fixo é válido");
        form.part(a.campo.clone(), parte)
    })
}

/// Para onde vai o relato e de onde sai o log.
pub struct Envio<'a> {
    pub teste: &'a str,
    pub instancia: Option<String>,
    /// O tester deixou marcado "Anexar o log do jogo".
    pub anexar_log: bool,
    /// Log do launcher, para quando a instância não tem `latest.log`.
    pub log_launcher: String,
    pub sistema: Sistema,
}

/// Manda as respostas do checklist, com os prints e o log.
pub async fn relatar(http: &reqwest::Client, api: &str, pastas: &Pastas, envio: Envio<'_>, respostas: Vec<Resposta>) -> Resultado<()> {
    let Envio { teste, instancia, anexar_log, log_launcher, sistema } = envio;
    if !id_valido(teste) {
        return Err(Erro::Validacao("Teste inválido.".into()));
    }
    let p = pastas.clone();
    // Ler, limpar e comprimir o log pode demorar: fora do runtime.
    let (json, arquivos) = tokio::task::spawn_blocking(move || {
        let log = if anexar_log { escolher_log(&p, instancia.as_deref(), &log_launcher) } else { None };
        montar_relato(&respostas, &sistema, log)
    })
    .await
    .map_err(|e| Erro::Validacao(format!("Não deu para montar o relato: {e}")))??;
    pedido(http, api, pastas, Method::POST, &format!("/v1/tester/testes/{teste}/relatos"), |r| r.timeout(TEMPO_ENVIO).multipart(formulario(&json, &arquivos))).await?;
    Ok(())
}

/// "Ainda não entendi": pede ajuda da equipe no canal de testes. A mensagem é opcional.
pub async fn duvida(http: &reqwest::Client, api: &str, pastas: &Pastas, teste: &str, item: &str, mensagem: &str) -> Resultado<()> {
    if !id_valido(teste) || !id_valido(item) {
        return Err(Erro::Validacao("Item inválido.".into()));
    }
    let mensagem = mensagem.trim();
    if mensagem.chars().count() > DUVIDA_MAX {
        return Err(Erro::Validacao(format!("A mensagem passou de {DUVIDA_MAX} caracteres.")));
    }
    let corpo = serde_json::json!({ "mensagem": mensagem });
    pedido(http, api, pastas, Method::POST, &format!("/v1/tester/testes/{teste}/itens/{item}/duvida"), |r| r.json(&corpo)).await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::conta::testes::servidor;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimagem";

    fn resposta(id: &str, status: &str, print: Option<&[u8]>) -> Resposta {
        let print = print.map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
        Resposta { item_id: id.into(), status: status.into(), mensagem: "travou".into(), print }
    }

    fn sistema() -> Sistema {
        Sistema { so: "Linux".into(), versao_launcher: "1.0.3".into(), versao_minecraft: Some("1.8.9".into()), loader: None }
    }

    fn abrir_gz(bytes: &[u8]) -> String {
        let mut texto = String::new();
        flate2::read::GzDecoder::new(bytes).read_to_string(&mut texto).unwrap();
        texto
    }

    #[test]
    fn relato_com_e_sem_print() {
        let (json, arquivos) = montar_relato(&[resposta("1", "com_bug", None)], &sistema(), None).unwrap();
        assert!(arquivos.is_empty());
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["itens"], serde_json::json!([{ "itemId": "1", "status": "com_bug", "mensagem": "travou" }]));
        assert_eq!(v["sistema"], serde_json::json!({ "so": "Linux", "versaoLauncher": "1.0.3", "versaoMinecraft": "1.8.9" }));

        // O print de um item que está funcionando não vai.
        let itens = [resposta("1", "nao_funciona", Some(PNG)), resposta("2", "funcionando", Some(PNG))];
        let (_, arquivos) = montar_relato(&itens, &sistema(), Some("linha do log".into())).unwrap();
        let nomes: Vec<_> = arquivos.iter().map(|a| (a.campo.as_str(), a.nome.as_str(), a.mime)).collect();
        assert_eq!(nomes, [("print_1", "print_1.png", "image/png"), ("log", "latest.log", "text/plain")]);
        assert_eq!(arquivos[0].bytes, PNG);

        assert!(montar_relato(&[], &sistema(), None).is_err());
        assert!(montar_relato(&[resposta("1", "com_bug", Some(b"<svg/>"))], &sistema(), None).is_err());
        let grande = [PNG, &vec![0; PRINT_MAX]].concat();
        assert!(montar_relato(&[resposta("1", "com_bug", Some(&grande))], &sistema(), None).is_err());
    }

    #[test]
    fn log_grande_vai_comprimido() {
        let pequeno = preparar_log("--accessToken eyJabc fim");
        assert_eq!((pequeno.nome.as_str(), pequeno.bytes.as_slice()), ("latest.log", b"--accessToken <escondido> fim".as_slice()));

        let texto = "[Client thread/INFO]: linha repetida\n".repeat(LOG_MAX / 30);
        let grande = preparar_log(&texto);
        assert_eq!((grande.nome.as_str(), grande.mime), ("latest.log.gz", "application/gzip"));
        assert!(grande.bytes.len() <= LOG_MAX);
        assert_eq!(abrir_gz(&grande.bytes), texto);
    }

    #[test]
    fn log_que_nao_cabe_comprimido_perde_o_inicio() {
        // Letras pseudoaleatórias quase não comprimem: 6 MB passam de 2 MB mesmo em gz.
        let mut x = 1u64;
        let mut texto: String = (0..6 * 1024 * 1024)
            .map(|i| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                if i % 80 == 79 { '\n' } else { (b'a' + ((x >> 33) % 26) as u8) as char }
            })
            .collect();
        texto.push_str("\nfim do log");
        let a = preparar_log(&texto);
        assert!(a.bytes.len() <= LOG_MAX && a.nome == "latest.log.gz");
        let sobrou = abrir_gz(&a.bytes);
        assert!(sobrou.len() < texto.len() && sobrou.ends_with("fim do log"));
    }

    #[test]
    fn escolhe_o_log_da_instancia_ou_o_do_launcher() {
        let (_d, p, raiz) = crate::arquivos::instancia_de_teste("pvp");
        assert_eq!(escolher_log(&p, Some("pvp"), "do launcher").as_deref(), Some("do launcher"));
        crate::arquivos::escrever(&raiz, &[("logs/latest.log", b"do jogo")]);
        assert_eq!(escolher_log(&p, Some("pvp"), "do launcher").as_deref(), Some("do jogo"));
        assert_eq!(escolher_log(&p, None, "do launcher").as_deref(), Some("do launcher"));
        // Log vazio não conta.
        crate::arquivos::escrever(&raiz, &[("logs/latest.log", b"\n")]);
        assert_eq!(escolher_log(&p, Some("pvp"), " "), None);
    }

    #[tokio::test]
    async fn relatar_manda_o_multipart() {
        cofre::chave_de_teste();
        let (_d, p) = Pastas::temporarias();
        guardar(&p, "tok-xyz", &Acesso { nome: "Ana".into(), desde: None }).unwrap();
        let (api, h) = servidor("200 OK", "{}").await;
        let envio = Envio { teste: "7", instancia: None, anexar_log: true, log_launcher: "log do launcher".into(), sistema: sistema() };
        relatar(&reqwest::Client::new(), &api, &p, envio, vec![resposta("3", "com_bug", Some(PNG))]).await.unwrap();
        let req = String::from_utf8_lossy(&h.await.unwrap()).into_owned();
        assert!(req.starts_with("POST /v1/tester/testes/7/relatos "), "{req}");
        assert!(req.contains("multipart/form-data; boundary="), "{req}");
        for parte in [r#"name="json""#, r#"name="print_3"; filename="print_3.png""#, r#"name="log"; filename="latest.log""#, "log do launcher", r#""itemId":"3""#] {
            assert!(req.contains(parte), "faltou {parte}: {req}");
        }
    }

    #[tokio::test]
    async fn duvida_vai_para_o_item() {
        cofre::chave_de_teste();
        let (_d, p) = Pastas::temporarias();
        guardar(&p, "tok-xyz", &Acesso { nome: "Ana".into(), desde: None }).unwrap();
        let http = reqwest::Client::new();
        let (api, h) = servidor("200 OK", "{}").await;
        duvida(&http, &api, &p, "7", "3", " Onde fica? ").await.unwrap();
        let req = String::from_utf8_lossy(&h.await.unwrap()).into_owned();
        assert!(req.starts_with("POST /v1/tester/testes/7/itens/3/duvida ") && req.contains(r#"{"mensagem":"Onde fica?"}"#), "{req}");
        assert!(duvida(&http, &api, &p, "7", "../3", "").await.is_err());
        assert!(duvida(&http, &api, &p, "7", "3", &"ã".repeat(1001)).await.is_err());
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
            r#"[{"id":7,"produto":"mod","versao":"1.2.0-beta.1","titulo":"Novo HUD","criadoEm":"2026-12-01T00:00:00Z","status":"aberto","downloads":{"manifestoUrl":"https://x/m.json"},
                  "itens":[{"id":3,"titulo":"HUD","descricao":null,"detalhes":{"feito":"HUD nova","oQueTestar":"O relógio","passos":["Abra","Olhe"]},"pr":{"url":"https://x/pr/1"},"status":"aberto","meuRelato":{"status":"com_bug","mensagem":"caiu","em":"2026-12-02T00:00:00Z"}}]},
                 {"id":"t2","produto":"launcher","versao":"1.0.3","titulo":null,"status":"aberto","downloads":{"releaseUrl":"https://x/r"}}]"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].id.as_str(), l[0].itens[0].id.as_str()), ("7", "3"));
        assert_eq!(l[0].downloads.manifesto_url.as_deref(), Some("https://x/m.json"));
        assert_eq!(l[0].itens[0].meu_relato.as_ref().unwrap().status, "com_bug");
        assert!(l[1].itens.is_empty() && l[1].produto == "launcher");
        let tela = serde_json::to_string(&l[0]).unwrap();
        assert!(tela.contains(r#""detalhes":{"feito":"HUD nova","objetivo":"","oQueTestar":"O relógio","passos":["Abra","Olhe"]}"#), "{tela}");
        assert!(tela.contains("\"meuRelato\"") && tela.contains("\"manifestoUrl\""));
        assert!(ler_testes(b"{}").is_err());
    }

    #[test]
    fn regras_da_resposta() {
        let r = |status: &str, mensagem: &str| validar_resposta(&Resposta { item_id: "1".into(), status: status.into(), mensagem: mensagem.into(), print: None });
        assert_eq!(r("funcionando", "  ").unwrap(), "");
        assert!(r("com_bug", " ").is_err() && r("nao_funciona", "").is_err());
        assert_eq!(r("com_bug", " travou ").unwrap(), "travou");
        assert!(r("talvez", "x").is_err());
        assert!(r("com_bug", &"a".repeat(2001)).is_err());
        assert!(r("com_bug", &"ã".repeat(2000)).is_ok());
    }

    #[tokio::test]
    async fn pedidos_usam_bearer_e_403_desliga() {
        cofre::chave_de_teste();
        let (_d, p) = Pastas::temporarias();
        guardar(&p, "tok-xyz", &Acesso { nome: "Ana".into(), desde: None }).unwrap();

        let (api, h) = servidor("200 OK", "[]").await;
        assert!(super::testes(&reqwest::Client::new(), &api, &p).await.unwrap().is_empty());
        assert!(String::from_utf8_lossy(&h.await.unwrap()).to_lowercase().contains("authorization: bearer tok-xyz"));

        // 403 em /eu: acesso removido, o modo tester desliga.
        let (api, _h) = servidor("403 Forbidden", r#"{"erro":"revogado"}"#).await;
        assert_eq!(eu(&reqwest::Client::new(), &api, &p).await.unwrap(), None);
        assert!(!ativo(&p));
    }
}
