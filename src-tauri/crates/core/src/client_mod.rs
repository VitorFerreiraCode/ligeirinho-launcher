//! Ligeirinho Client (mod fechado da 1.8.9): baixado pelo manifesto da API, conferido por SHA-256
//! e instalado à força na instância PvP (contrato em client/docs/contrato-launcher.md, seção 3).
//!
//! ```text
//! <dados>/ligeirinho-client/
//!   ligeirinho-<versão>.jar   jars que já passaram na conferência
//!   estado.json               último jar conferido (para jogar sem internet)
//! ```
//!
//! Regras:
//! - Com internet, a instância PvP só abre com o jar do canal do launcher.
//! - Sem internet, abre com o último jar conferido. Sem nenhum, pede internet.
//! - Nunca troca o jar por um arquivo com hash errado.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::paths::Pastas;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

/// API de produção (Render), usada quando a compilação não traz `LIGEIRINHO_API_URL`.
pub const API_PRODUCAO: &str = "https://ligeirinho-api-rayu.onrender.com";

/// Endereço da API (a mesma dos cosméticos), fixado na compilação por `LIGEIRINHO_API_URL`.
/// Sem ela (ou vazia, como a CI passa quando a variável não existe): a local em debug, a de
/// produção no build de release.
pub const API: &str = match option_env!("LIGEIRINHO_API_URL") {
    Some(u) if !u.is_empty() => u,
    _ => {
        if cfg!(debug_assertions) {
            "http://127.0.0.1:8790"
        } else {
            API_PRODUCAO
        }
    }
};

/// Servidor de teste em uso (API de um PR). Só muda ao abrir o launcher.
static API_TESTE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// API em uso: a do servidor de teste, se o tester escolheu um; senão [`API`].
pub fn api() -> &'static str {
    API_TESTE.get().map_or(API, String::as_str)
}

/// O launcher está falando com o servidor de teste.
pub fn em_teste() -> bool {
    API_TESTE.get().is_some()
}

/// Arquivo de acesso à API (`conta`, `tester`, `admin`). O servidor de teste tem os seus: os tokens
/// de produção nunca vão para ele, e um 401 de lá não apaga os daqui.
pub(crate) fn arquivo_de_acesso(nome: &str) -> String {
    if em_teste() { format!("{nome}-teste.json") } else { format!("{nome}.json") }
}

/// Confere o endereço: só https nos serviços de teste do Ligeirinho no Render (`render.teste.yaml`).
/// A conta do Minecraft é confirmada nesse servidor, então um endereço qualquer não serve.
pub fn validar_servidor_teste(url: &str) -> Resultado<String> {
    let invalido = || Erro::Validacao("Use o endereço da API de teste do PR, como https://ligeirinho-api-teste-pr-12.onrender.com.".into());
    let u = url::Url::parse(url.trim()).map_err(|_| invalido())?;
    let host = u.host_str().unwrap_or_default();
    let nome = host.strip_suffix(".onrender.com").unwrap_or_default();
    let nome_ok = !nome.contains('.') && (nome == "ligeirinho-api-teste" || nome.starts_with("ligeirinho-api-teste-"));
    let so_o_host = u.port().is_none() && u.username().is_empty() && u.password().is_none() && u.path() == "/" && u.query().is_none() && u.fragment().is_none();
    if u.scheme() != "https" || !nome_ok || !so_o_host {
        return Err(invalido());
    }
    Ok(format!("https://{host}"))
}

/// Ao abrir o launcher: passa a usar o servidor de teste guardado, se a conta ainda for de admin.
/// Antes confere o cargo na API normal (no servidor de teste ele não se atualiza); se ela não
/// responder a tempo, vale o último conhecido. `false` = não pode mais: apague o endereço guardado.
pub async fn usar_servidor_teste(http: &reqwest::Client, pastas: &Pastas, guardado: &str) -> bool {
    let Ok(url) = validar_servidor_teste(guardado) else { return false };
    let painel = crate::admin::Painel { http, api: API, pastas };
    let conferir = async { tokio::join!(crate::conta::eu(http, API, &pastas.raiz), painel.eu()) };
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), conferir).await;
    crate::tester::pode_usar_servidor_teste(pastas) && API_TESTE.set(url).is_ok()
}

/// Canal do launcher (alpha, beta, rc, stable), fixado na compilação.
pub const CANAL: &str = match option_env!("LIGEIRINHO_CANAL") {
    Some(c) => c,
    None => "alpha",
};

/// Manifesto público do mod, num release fixo do repositório do launcher. Vale enquanto a API do
/// Railway não está no ar: os instaladores não têm de onde mais baixar o client.
pub const MANIFESTO_GITHUB: &str = "https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases/download/ligeirinho-client/manifesto.json";

/// De onde o launcher lê o manifesto do mod:
/// 1. `LIGEIRINHO_MOD_MANIFESTO` (compilação), se for https;
/// 2. a API (`LIGEIRINHO_API_URL`), quando ela foi definida, e sempre em desenvolvimento (API local);
/// 3. senão, o manifesto do GitHub. A CI passa a variável vazia quando ela não existe.
pub fn url_manifesto() -> String {
    if let Some(u) = option_env!("LIGEIRINHO_MOD_MANIFESTO").filter(|u| u.starts_with("https://")) {
        return u.to_string();
    }
    let api_definida = option_env!("LIGEIRINHO_API_URL").is_some_and(|u| !u.trim().is_empty());
    if api_definida || cfg!(debug_assertions) {
        return manifesto_da_api(API);
    }
    MANIFESTO_GITHUB.to_string()
}

pub fn manifesto_da_api(api: &str) -> String {
    format!("{}/v1/mod/manifesto", api.trim_end_matches('/'))
}

/// Nome fixo do jar dentro de `mods/` da instância.
pub const NOME_NA_INSTANCIA: &str = "ligeirinho.jar";

#[derive(Debug, Clone, Deserialize)]
pub struct Manifesto {
    pub formato: u32,
    #[serde(default)]
    pub canais: std::collections::HashMap<String, Canal>,
    /// Jars por versão do jogo + loader. Ausente (formato antigo): só o forge 1.8.9 do canal.
    #[serde(default)]
    pub variantes: Vec<Variante>,
}

/// Versão de um canal no manifesto (campos `Option` ausentes viram `None`).
#[derive(Debug, Clone, Deserialize)]
pub struct Canal {
    pub versao: String,
    pub minecraft: String,
    pub loader: String,
    pub jar: Arquivo,
    pub cosmeticos: Option<Arquivo>,
    /// Variantes só deste canal (têm prioridade sobre as do manifesto).
    #[serde(default)]
    pub variantes: Vec<Variante>,
}

/// Um jar do Ligeirinho para uma versão do jogo (`1.20.1`, ou `1.21.x` para a linha toda) e um loader.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Variante {
    pub minecraft: String,
    pub loader: String,
    #[serde(default)]
    pub arquivo: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub tamanho: Option<u64>,
    #[serde(default)]
    pub dependencias: Vec<Dependencia>,
}

/// Mod de que a variante precisa, instalado pelo Modrinth (`modrinth` = id do projeto).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Dependencia {
    pub id: String,
    pub modrinth: String,
}

/// Variante escolhida para uma instância, e o loader que a instância precisa ter para usá-la
/// (vanilla vira fabric).
#[derive(Debug, Clone, PartialEq)]
pub struct Escolha<'a> {
    pub variante: &'a Variante,
    pub loader: &'a str,
}

/// As variantes do canal: as dele, senão as do manifesto, senão (formato antigo) o jar do canal.
pub fn variantes(m: &Manifesto, canal: Option<&Canal>) -> Vec<Variante> {
    if let Some(c) = canal.filter(|c| !c.variantes.is_empty()) {
        return c.variantes.clone();
    }
    if !m.variantes.is_empty() {
        return m.variantes.clone();
    }
    canal
        .map(|c| Variante {
            minecraft: c.minecraft.clone(),
            loader: c.loader.clone(),
            arquivo: String::new(),
            url: c.jar.url.clone(),
            sha256: c.jar.sha256.clone(),
            tamanho: c.jar.tamanho,
            dependencias: vec![],
        })
        .into_iter()
        .collect()
}

/// Match exato de versão + loader; instância vanilla aceita a variante fabric.
pub fn escolher_variante<'a>(lista: &'a [Variante], minecraft: &str, loader: &str) -> Option<Escolha<'a>> {
    let achar = |l: &str| {
        lista.iter().find(|v| v.loader == l && !v.minecraft.ends_with(".x") && v.minecraft == minecraft)
    };
    if let Some(v) = achar(loader) {
        return Some(Escolha { variante: v, loader: &v.loader });
    }
    (loader == "vanilla").then(|| achar("fabric")).flatten().map(|v| Escolha { variante: v, loader: &v.loader })
}

/// Loader que a instância passa a ter com o Ligeirinho (`None` = não há variante para ela).
pub async fn variante_para(http: &reqwest::Client, url_manifesto: &str, canal: &str, minecraft: &str, loader: &str) -> Resultado<Option<String>> {
    let m = manifesto(http, url_manifesto).await?;
    let lista = variantes(&m, m.canais.get(canal));
    Ok(escolher_variante(&lista, minecraft, loader).map(|e| e.loader.to_string()))
}

/// Baixa (conferindo o SHA-256) a variante da instância e põe em `mods/ligeirinho.jar`.
/// Devolve a variante, para quem chamou instalar as dependências e trocar o loader.
pub async fn instalar_variante(http: &reqwest::Client, pastas: &Pastas, url_manifesto: &str, canal: &str, minecraft: &str, loader: &str, pasta_instancia: &Path) -> Resultado<Variante> {
    let m = manifesto(http, url_manifesto).await.map_err(|e| match e {
        Erro::Validacao(_) => e,
        e if servidor_respondeu(&e) => Erro::Validacao("Não deu para baixar o Ligeirinho: o servidor de downloads está fora do ar. Tente de novo em alguns minutos.".into()),
        _ => Erro::Validacao("Não deu para baixar o Ligeirinho: sem internet. Confira a conexão e tente de novo.".into()),
    })?;
    let lista = variantes(&m, m.canais.get(canal));
    let v = escolher_variante(&lista, minecraft, loader)
        .ok_or_else(|| Erro::Validacao(format!("O Ligeirinho ainda não tem versão para o Minecraft {minecraft}.")))?
        .variante
        .clone();
    if v.sha256.len() != 64 || !v.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Erro::Validacao("O manifesto do Ligeirinho veio inválido.".into()));
    }
    let sha = v.sha256.to_ascii_lowercase();
    let jar = pasta(pastas).join("variantes").join(format!("{sha}.jar"));
    if !sha256_arquivo(&jar).is_ok_and(|h| h == sha) {
        let arq = Arquivo { url: v.url.clone(), sha256: sha.clone(), tamanho: v.tamanho };
        baixar_com_nova_tentativa(http, &arq, &jar, None).await?;
    }
    let pronto = Pronto { versao: String::new(), offline: false, servidor_fora: false, atualizou: false, jar, sha256: sha };
    instalar(&pronto, pasta_instancia)?;
    Ok(v)
}

#[derive(Debug, Clone, Deserialize)]
pub struct Arquivo {
    pub url: String,
    pub sha256: String,
    pub tamanho: Option<u64>,
}

/// Último jar conferido.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Conferido {
    pub versao: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pronto {
    pub versao: String,
    /// true = sem o manifesto ou o jar novo, usando o último jar conferido.
    pub offline: bool,
    /// Com `offline`: true = o servidor de downloads respondeu com erro (404, 5xx, manifesto
    /// inválido) ou o jar não baixou; false = nem deu para conectar (sem internet).
    pub servidor_fora: bool,
    /// true = baixou agora.
    pub atualizou: bool,
    #[serde(skip)]
    pub jar: PathBuf,
    #[serde(skip)]
    pub sha256: String,
}

pub type AoBaixar = std::sync::Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

fn pasta(pastas: &Pastas) -> PathBuf {
    pastas.raiz.join("ligeirinho-client")
}

fn caminho_jar(pastas: &Pastas, versao: &str) -> PathBuf {
    pasta(pastas).join(format!("ligeirinho-{versao}.jar"))
}

pub fn sha256_arquivo(caminho: &Path) -> std::io::Result<String> {
    crate::arquivos::hash_arquivo::<Sha256>(caminho)
}

fn versao_valida(v: &str) -> bool {
    crate::texto::texto_restrito(v, 64, &['.', '-', '+', '_'])
}

fn ler_conferido(pastas: &Pastas) -> Option<Conferido> {
    crate::arquivos::ler_json(&pasta(pastas).join("estado.json"))
}

fn gravar_conferido(pastas: &Pastas, c: &Conferido) -> Resultado<()> {
    crate::arquivos::gravar_json(&pasta(pastas).join("estado.json"), c)
}

/// Último jar conferido que ainda está íntegro no disco.
fn ultimo_conferido(pastas: &Pastas) -> Option<Pronto> {
    let c = ler_conferido(pastas)?;
    if !versao_valida(&c.versao) {
        return None;
    }
    let jar = caminho_jar(pastas, &c.versao);
    let ok = sha256_arquivo(&jar).is_ok_and(|h| h.eq_ignore_ascii_case(&c.sha256));
    ok.then(|| Pronto { versao: c.versao, offline: true, servidor_fora: false, atualizou: false, jar, sha256: c.sha256 })
}

/// O servidor respondeu, mas com erro ou com lixo: a internet está lá, quem falhou foi ele.
fn servidor_respondeu(e: &Erro) -> bool {
    match e {
        Erro::Rede { fonte, .. } => fonte.is_status() || fonte.is_decode() || fonte.is_body(),
        Erro::Json { .. } => true,
        _ => false,
    }
}

pub async fn manifesto(http: &reqwest::Client, url: &str) -> Resultado<Manifesto> {
    let url = url.to_string();
    let erro_rede = |fonte| Erro::Rede { url: url.clone(), fonte };
    let resp = http
        .get(&url)
        .timeout(Duration::from_secs(10))
        .enviar_api()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(erro_rede)?;
    let bytes = resp.bytes().await.map_err(erro_rede)?;
    let m: Manifesto = serde_json::from_slice(&bytes).map_err(|fonte| Erro::Json { url: url.clone(), fonte })?;
    if m.formato != 1 {
        return Err(Erro::Validacao("O launcher está desatualizado para esta versão do Ligeirinho. Atualize o launcher.".into()));
    }
    Ok(m)
}

/// Baixa para um arquivo temporário, conferindo o SHA-256 no caminho; só renomeia se bater.
async fn baixar(http: &reqwest::Client, arq: &Arquivo, destino: &Path, ao_baixar: Option<&AoBaixar>) -> Resultado<()> {
    if let Some(p) = destino.parent() {
        tokio::fs::create_dir_all(p).await.map_err(|e| Erro::io(p, e))?;
    }
    let temp = destino.with_extension("baixando");
    let erro_rede = |fonte| Erro::Rede { url: arq.url.clone(), fonte };
    let resp = http.get(&arq.url).send().await.and_then(|r| r.error_for_status()).map_err(erro_rede)?;
    let total = arq.tamanho.or(resp.content_length());
    let mut f = tokio::fs::File::create(&temp).await.map_err(|e| Erro::io(&temp, e))?;
    let mut h = Sha256::new();
    let mut feitos = 0u64;
    let mut corpo = resp.bytes_stream();
    while let Some(pedaco) = corpo.next().await {
        let pedaco = pedaco.map_err(erro_rede)?;
        h.update(&pedaco);
        feitos += pedaco.len() as u64;
        f.write_all(&pedaco).await.map_err(|e| Erro::io(&temp, e))?;
        if let Some(cb) = ao_baixar {
            cb(feitos, total);
        }
    }
    f.flush().await.map_err(|e| Erro::io(&temp, e))?;
    drop(f);
    if !hex::encode(h.finalize()).eq_ignore_ascii_case(&arq.sha256) {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(Erro::HashDiferente { caminho: destino.to_path_buf() });
    }
    tokio::fs::rename(&temp, destino).await.map_err(|e| Erro::io(destino, e))
}

/// Garante o jar do canal no cache do launcher. Sem internet, devolve o último conferido.
/// `url_manifesto`: em geral, [`url_manifesto()`].
pub async fn garantir(http: &reqwest::Client, pastas: &Pastas, url_manifesto: &str, canal: &str, ao_baixar: Option<AoBaixar>) -> Resultado<Pronto> {
    let m = match manifesto(http, url_manifesto).await {
        Ok(m) => m,
        Err(e) => return offline_ou_erro(pastas, e),
    };
    let c = canal_valido(&m, canal)?;
    let jar = caminho_jar(pastas, &c.versao);
    let ja_tem = sha256_arquivo(&jar).is_ok_and(|h| h.eq_ignore_ascii_case(&c.jar.sha256));
    if !ja_tem
        && let Err(e) = baixar_com_nova_tentativa(http, &c.jar, &jar, ao_baixar.as_ref()).await
    {
        return conferido_apos_falha(pastas, e);
    }
    let atualizou = !ja_tem;
    let sha = c.jar.sha256.to_ascii_lowercase();
    gravar_conferido(pastas, &Conferido { versao: c.versao.clone(), sha256: sha.clone() })?;
    limpar_antigos(pastas, &c.versao);
    Ok(Pronto { versao: c.versao.clone(), offline: false, servidor_fora: false, atualizou, jar, sha256: sha })
}

/// Sem manifesto: erro de versão do launcher passa direto; falha de rede usa o último jar conferido,
/// dizendo se foi falta de internet ou o servidor de downloads fora do ar.
fn offline_ou_erro(pastas: &Pastas, e: Erro) -> Resultado<Pronto> {
    if matches!(e, Erro::Validacao(_)) {
        return Err(e);
    }
    eprintln!("[ligeirinho-client] sem manifesto: {e}");
    let fora = servidor_respondeu(&e);
    match ultimo_conferido(pastas) {
        Some(p) => Ok(Pronto { servidor_fora: fora, ..p }),
        None if fora => Err(Erro::Validacao(
            "Não deu para baixar o Ligeirinho Client: o servidor de downloads está fora do ar. Tente de novo em alguns minutos.".into(),
        )),
        None => Err(Erro::Validacao("Não deu para baixar o Ligeirinho Client: sem internet. Confira a conexão e tente de novo.".into())),
    }
}

/// O canal pedido, com versão e SHA-256 em formato válido.
fn canal_valido<'a>(m: &'a Manifesto, canal: &str) -> Resultado<&'a Canal> {
    let c = m
        .canais
        .get(canal)
        .ok_or_else(|| Erro::Validacao(format!("Ainda não há versão do Ligeirinho Client no canal {canal}.")))?;
    if !versao_valida(&c.versao) || c.jar.sha256.len() != 64 {
        return Err(Erro::Validacao("O manifesto do Ligeirinho Client veio inválido.".into()));
    }
    Ok(c)
}

/// Baixa com uma nova tentativa se a conexão cair no meio; devolve o erro da última.
async fn baixar_com_nova_tentativa(http: &reqwest::Client, arq: &Arquivo, destino: &Path, ao_baixar: Option<&AoBaixar>) -> Resultado<()> {
    match baixar(http, arq, destino, ao_baixar).await {
        Ok(()) => Ok(()),
        Err(_) => baixar(http, arq, destino, ao_baixar).await,
    }
}

/// Versão de teste do mod que o tester pôs na instância PvP. Sem isto, o JOGAR poria a oficial de volta.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct EmTeste {
    manifesto: String,
    versao: String,
    sha256: String,
}

fn arquivo_em_teste(pastas: &Pastas) -> PathBuf {
    pasta(pastas).join("teste.json")
}

/// A instância PvP passa a abrir com a versão de teste do manifesto `url`.
pub fn fixar_teste(pastas: &Pastas, url: &str, v: &Variante) -> Resultado<()> {
    // O manifesto de teste não tem canal: a versão está no nome do arquivo (ligeirinho-1.0.4-tester.2.jar).
    let versao = v.arquivo.strip_prefix("ligeirinho-").and_then(|a| a.strip_suffix(".jar")).unwrap_or("de teste").to_string();
    let t = EmTeste { manifesto: url.into(), versao, sha256: v.sha256.to_ascii_lowercase() };
    crate::arquivos::gravar_json(&arquivo_em_teste(pastas), &t)
}

/// A instância PvP volta a abrir com a versão oficial.
pub fn soltar_teste(pastas: &Pastas) {
    let _ = std::fs::remove_file(arquivo_em_teste(pastas));
}

/// Põe na instância PvP a versão de teste escolhida e devolve o número dela. `None` = use a oficial:
/// não há teste, ele acabou (a release sai do ar) ou o jar se perdeu e não dá para baixar.
pub async fn preparar_teste(http: &reqwest::Client, pastas: &Pastas, canal: &str, pasta_instancia: &Path) -> Option<String> {
    let t: EmTeste = crate::arquivos::ler_json(&arquivo_em_teste(pastas))?;
    match manifesto(http, &t.manifesto).await {
        Err(Erro::Rede { fonte, .. }) if fonte.status() == Some(reqwest::StatusCode::NOT_FOUND) => {
            soltar_teste(pastas);
            return None;
        }
        Ok(_) => match instalar_variante(http, pastas, &t.manifesto, canal, "1.8.9", "forge", pasta_instancia).await {
            Ok(_) => return Some(t.versao),
            Err(e) => eprintln!("[ligeirinho-client] versão de teste não baixou: {e}"),
        },
        Err(e) => eprintln!("[ligeirinho-client] sem o manifesto de teste: {e}"),
    }
    // Sem internet: o jar de teste já baixado, se continua íntegro.
    let jar = pasta(pastas).join("variantes").join(format!("{}.jar", t.sha256));
    if !versao_valida(&t.sha256) || !sha256_arquivo(&jar).is_ok_and(|h| h == t.sha256) {
        return None;
    }
    let pronto = Pronto { versao: t.versao.clone(), offline: true, servidor_fora: false, atualizou: false, jar, sha256: t.sha256 };
    instalar(&pronto, pasta_instancia).ok().map(|()| t.versao)
}

/// Das `instancias`, as que estão com um dos jars do manifesto `url`.
pub async fn instancias_com(http: &reqwest::Client, pastas: &Pastas, url: &str, canal: &str, instancias: &[String]) -> Resultado<Vec<String>> {
    let m = manifesto(http, url).await?;
    let lista = variantes(&m, m.canais.get(canal));
    let tem = |id: &&String| {
        sha256_arquivo(&pastas.instancia(id).join("mods").join(NOME_NA_INSTANCIA)).is_ok_and(|h| lista.iter().any(|v| v.sha256.eq_ignore_ascii_case(&h)))
    };
    Ok(instancias.iter().filter(tem).cloned().collect())
}

/// Falhou o download, mas há um jar conferido: joga com ele em vez de travar (nunca com hash errado).
/// O manifesto veio, então há internet: quem falhou foi o servidor do jar.
fn conferido_apos_falha(pastas: &Pastas, e: Erro) -> Resultado<Pronto> {
    match ultimo_conferido(pastas) {
        Some(p) if !matches!(e, Erro::HashDiferente { .. }) => Ok(Pronto { servidor_fora: true, ..p }),
        _ => Err(e),
    }
}

/// Deixa só o jar atual no cache.
fn limpar_antigos(pastas: &Pastas, atual: &str) {
    let manter = format!("ligeirinho-{atual}.jar");
    apagar_se(&pasta(pastas), |nome| nome.starts_with("ligeirinho-") && (nome.ends_with(".jar") || nome.ends_with(".baixando")) && nome != manter);
}

/// Apaga os arquivos de `pasta` cujo nome passa em `apagar` (sem a pasta, nada).
fn apagar_se(pasta: &Path, apagar: impl Fn(&str) -> bool) {
    let Ok(itens) = std::fs::read_dir(pasta) else { return };
    for e in itens.flatten() {
        if apagar(&e.file_name().to_string_lossy()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Um jar do Ligeirinho que não é o nosso (versão antiga, cópia renomeada)?
fn eh_jar_ligeirinho(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    n.starts_with("ligeirinho") && (n.ends_with(".jar") || n.ends_with(".jar.disabled"))
}

/// Coloca o jar conferido em `mods/ligeirinho.jar` da instância e tira qualquer outro jar do
/// Ligeirinho de lá (o client é obrigatório e sempre o da versão certa).
pub fn instalar(pronto: &Pronto, pasta_instancia: &Path) -> Resultado<()> {
    let mods = pasta_instancia.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| Erro::io(&mods, e))?;
    apagar_se(&mods, |nome| eh_jar_ligeirinho(nome) && nome != NOME_NA_INSTANCIA);
    let destino = mods.join(NOME_NA_INSTANCIA);
    if sha256_arquivo(&destino).is_ok_and(|h| h.eq_ignore_ascii_case(&pronto.sha256)) {
        return Ok(());
    }
    crate::arquivos::gravar_atomico(&mods.join("ligeirinho.jar.tmp"), &destino, |t| std::fs::copy(&pronto.jar, t).map(|_| ()))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pronto_em(dir: &Path, conteudo: &[u8]) -> Pronto {
        let jar = dir.join("cache.jar");
        std::fs::write(&jar, conteudo).unwrap();
        Pronto { versao: "1.0.0".into(), offline: false, servidor_fora: false, atualizou: false, sha256: sha256_arquivo(&jar).unwrap(), jar }
    }

    #[test]
    fn instalar_troca_e_tira_os_outros() {
        let d = tempfile::tempdir().unwrap();
        let inst = d.path().join("inst");
        crate::arquivos::escrever(
            &inst,
            &[
                ("mods/ligeirinho-0.9.jar", b"velho"),
                ("mods/Ligeirinho-copia.jar.disabled", b"velho"),
                ("mods/outro-mod.jar", b"fica"),
                ("mods/ligeirinho.jar", b"adulterado"),
            ],
        );
        let p = pronto_em(d.path(), b"novo");
        instalar(&p, &inst).unwrap();
        assert_eq!(std::fs::read(inst.join("mods/ligeirinho.jar")).unwrap(), b"novo");
        assert!(!inst.join("mods/ligeirinho-0.9.jar").exists());
        assert!(!inst.join("mods/Ligeirinho-copia.jar.disabled").exists());
        assert!(inst.join("mods/outro-mod.jar").exists());
    }

    #[test]
    fn offline_usa_so_jar_integro() {
        let (_d, pastas) = Pastas::temporarias();
        std::fs::create_dir_all(pasta(&pastas)).unwrap();
        std::fs::write(caminho_jar(&pastas, "1.0.0"), b"jar").unwrap();
        let sha = sha256_arquivo(&caminho_jar(&pastas, "1.0.0")).unwrap();
        gravar_conferido(&pastas, &Conferido { versao: "1.0.0".into(), sha256: sha }).unwrap();
        assert!(ultimo_conferido(&pastas).is_some_and(|p| p.offline && p.versao == "1.0.0"));
        std::fs::write(caminho_jar(&pastas, "1.0.0"), b"mexido").unwrap();
        assert!(ultimo_conferido(&pastas).is_none());
    }

    fn var(mc: &str, loader: &str) -> Variante {
        Variante { minecraft: mc.into(), loader: loader.into(), arquivo: String::new(), url: format!("https://x/{mc}-{loader}.jar"), sha256: "a".repeat(64), tamanho: None, dependencias: vec![] }
    }

    #[test]
    fn escolhe_variante_exata_e_por_linha() {
        let l = [var("1.8.9", "forge"), var("1.20.1", "fabric"), var("1.21.x", "fabric"), var("1.21.4", "fabric")];
        let e = escolher_variante(&l, "1.20.1", "fabric").unwrap();
        assert_eq!((e.variante.minecraft.as_str(), e.loader), ("1.20.1", "fabric"));
        assert_eq!(escolher_variante(&l, "1.8.9", "forge").unwrap().variante.minecraft, "1.8.9");
        // A versão da linha `.x` é inválida e versões próximas não são substitutas.
        assert_eq!(escolher_variante(&l, "1.21.4", "fabric").unwrap().variante.minecraft, "1.21.4");
        assert!(escolher_variante(&l, "1.21.1", "fabric").is_none());
        assert!(escolher_variante(&l, "1.21", "fabric").is_none());
        assert!(escolher_variante(&l, "1.210", "fabric").is_none());
        // Loader errado não casa.
        assert!(escolher_variante(&l, "1.20.1", "forge").is_none());
        assert!(escolher_variante(&l, "1.8.9", "fabric").is_none());
    }

    #[test]
    fn vanilla_vira_fabric() {
        let l = [var("1.8.9", "forge"), var("1.20.1", "fabric")];
        let e = escolher_variante(&l, "1.20.1", "vanilla").unwrap();
        assert_eq!(e.loader, "fabric");
        // Vanilla 1.8.9 não vira forge.
        assert!(escolher_variante(&l, "1.8.9", "vanilla").is_none());
    }

    #[test]
    fn sem_variante_para_a_versao() {
        let l = [var("1.8.9", "forge"), var("1.20.1", "fabric")];
        assert!(escolher_variante(&l, "1.19.2", "fabric").is_none());
        assert!(escolher_variante(&l, "1.12.2", "forge").is_none());
        assert!(escolher_variante(&[], "1.20.1", "fabric").is_none());
    }

    #[test]
    fn manifesto_antigo_e_so_forge_189() {
        let m: Manifesto = serde_json::from_str(
            r#"{"formato":1,"canais":{"beta":{"versao":"1.0.0","minecraft":"1.8.9","loader":"forge","jar":{"url":"https://x/j.jar","sha256":"ab","tamanho":3}}}}"#,
        )
        .unwrap();
        let l = variantes(&m, m.canais.get("beta"));
        assert_eq!(l.len(), 1);
        let e = escolher_variante(&l, "1.8.9", "forge").unwrap();
        assert_eq!((e.variante.url.as_str(), e.variante.tamanho), ("https://x/j.jar", Some(3)));
        assert!(escolher_variante(&l, "1.20.1", "fabric").is_none());
        assert!(escolher_variante(&l, "1.20.1", "vanilla").is_none());
        // Canal que não existe: nada.
        assert!(variantes(&m, m.canais.get("stable")).is_empty());
    }

    #[test]
    fn manifesto_novo_le_variantes_e_dependencias() {
        let m: Manifesto = serde_json::from_str(
            r#"{"formato":1,"canais":{"beta":{"versao":"1.0.0","minecraft":"1.8.9","loader":"forge","jar":{"url":"https://x/j.jar","sha256":"ab"}}},
               "variantes":[{"minecraft":"1.8.9","loader":"forge","arquivo":"a.jar","url":"https://x/a.jar","sha256":"ab","dependencias":[]},
                            {"minecraft":"1.20.1","loader":"fabric","arquivo":"b.jar","url":"https://x/b.jar","sha256":"cd","dependencias":[{"id":"fabric-api","modrinth":"P7dR8mSH"}]}]}"#,
        )
        .unwrap();
        let l = variantes(&m, m.canais.get("beta"));
        let e = escolher_variante(&l, "1.20.1", "vanilla").unwrap();
        assert_eq!(e.loader, "fabric");
        assert_eq!(e.variante.dependencias, vec![Dependencia { id: "fabric-api".into(), modrinth: "P7dR8mSH".into() }]);
    }

    #[test]
    fn versao_com_caminho_e_recusada() {
        assert!(versao_valida("1.0.0-alpha.3"));
        assert!(!versao_valida("../../etc"));
        assert!(!versao_valida(""));
    }

    /// Servidor HTTP mínimo: responde manifesto e jar (o sha do manifesto pode ser errado de propósito).
    async fn servidor(jar: &'static [u8], sha_manifesto: String) -> String {
        use tokio::io::AsyncReadExt;
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let b = base.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { break };
                let b = b.clone();
                let sha = sha_manifesto.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let corpo: Vec<u8> = if req.starts_with("GET /v1/mod/manifesto") {
                        format!(r#"{{"formato":1,"canais":{{"alpha":{{"versao":"1.0.0","minecraft":"1.8.9","loader":"forge","jar":{{"url":"{b}/jar","sha256":"{sha}","tamanho":{}}}}}}}}}"#, jar.len()).into_bytes()
                    } else {
                        jar.to_vec()
                    };
                    let cab = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
                    let _ = s.write_all(cab.as_bytes()).await;
                    let _ = s.write_all(&corpo).await;
                });
            }
        });
        base
    }


    /// `garantir` com o cliente HTTP padrão e sem progresso.
    async fn garantir_em(pastas: &Pastas, url: &str, canal: &str) -> Resultado<Pronto> {
        garantir(&crate::net::cliente(), pastas, url, canal, None).await
    }

    /// Instala na instância `pvp-classico` de `raiz` e confere o SHA-256 do jar instalado.
    fn instalar_e_conferir(raiz: &Path, p: &Pronto) -> PathBuf {
        let inst = raiz.join("pvp-classico");
        instalar(p, &inst).unwrap();
        let instalado = inst.join("mods").join(NOME_NA_INSTANCIA);
        assert_eq!(sha256_arquivo(&instalado).unwrap(), p.sha256);
        instalado
    }

    #[tokio::test]
    async fn baixa_confere_e_lembra() {
        let (_d, pastas) = Pastas::temporarias();
        let sha = hex::encode(Sha256::digest(b"conteudo do jar"));
        let api = manifesto_da_api(&servidor(b"conteudo do jar", sha.clone()).await);
        let p = garantir_em(&pastas, &api, "alpha").await.unwrap();
        assert!(p.atualizou && !p.offline && p.versao == "1.0.0");
        assert_eq!(std::fs::read(&p.jar).unwrap(), b"conteudo do jar");
        // De novo: já está no cache, não baixa.
        assert!(!garantir_em(&pastas, &api, "alpha").await.unwrap().atualizou);
        // Sem a API: usa o conferido.
        let p3 = garantir_em(&pastas, &manifesto_da_api("http://127.0.0.1:9"), "alpha").await.unwrap();
        assert!(p3.offline && !p3.servidor_fora, "porta fechada é falta de conexão");
        // Servidor que responde 404 (o manifesto sumiu): offline, mas com o servidor fora.
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fora = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                use tokio::io::AsyncReadExt;
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            }
        });
        let p4 = garantir_em(&pastas, &manifesto_da_api(&fora), "alpha").await.unwrap();
        assert!(p4.offline && p4.servidor_fora);
    }

    /// O tester instala a versão de teste no PvP: ela vale nos próximos JOGAR, inclusive sem internet,
    /// até o teste sair do ar.
    #[tokio::test]
    async fn versao_de_teste_fica_ate_o_teste_acabar() {
        let (_d, pastas) = Pastas::temporarias();
        let http = crate::net::cliente();
        let sha = hex::encode(Sha256::digest(b"jar de teste"));
        let url = manifesto_da_api(&servidor(b"jar de teste", sha.clone()).await);
        let inst = pastas.instancia("pvp-classico");
        let jar = inst.join("mods").join(NOME_NA_INSTANCIA);
        assert_eq!(preparar_teste(&http, &pastas, "alpha", &inst).await, None, "sem teste, vale a oficial");

        let v = instalar_variante(&http, &pastas, &url, "alpha", "1.8.9", "forge", &inst).await.unwrap();
        let v = Variante { arquivo: "ligeirinho-1.0.4-tester.2.jar".into(), ..v };
        fixar_teste(&pastas, &url, &v).unwrap();
        // Outro jar entrou no lugar (a oficial): o JOGAR devolve a de teste.
        std::fs::write(&jar, b"oficial").unwrap();
        let ids = ["pvp-classico".to_string(), "outra".to_string()];
        assert!(instancias_com(&http, &pastas, &url, "alpha", &ids).await.unwrap().is_empty());
        assert_eq!(preparar_teste(&http, &pastas, "alpha", &inst).await.as_deref(), Some("1.0.4-tester.2"));
        assert_eq!(std::fs::read(&jar).unwrap(), b"jar de teste");
        assert_eq!(instancias_com(&http, &pastas, &url, "alpha", &ids).await.unwrap(), ["pvp-classico"]);

        // Sem internet: usa o jar já baixado.
        let mut t: EmTeste = crate::arquivos::ler_json(&arquivo_em_teste(&pastas)).unwrap();
        t.manifesto = manifesto_da_api("http://127.0.0.1:9");
        crate::arquivos::gravar_json(&arquivo_em_teste(&pastas), &t).unwrap();
        std::fs::write(&jar, b"oficial").unwrap();
        assert_eq!(preparar_teste(&http, &pastas, "alpha", &inst).await.as_deref(), Some("1.0.4-tester.2"));
        assert_eq!(std::fs::read(&jar).unwrap(), b"jar de teste");

        // O teste acabou (404): volta para a oficial e esquece.
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        t.manifesto = format!("http://{}/m.json", l.local_addr().unwrap());
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let (mut s, _) = l.accept().await.unwrap();
            let _ = s.read(&mut [0u8; 1024]).await;
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        });
        crate::arquivos::gravar_json(&arquivo_em_teste(&pastas), &t).unwrap();
        assert_eq!(preparar_teste(&http, &pastas, "alpha", &inst).await, None);
        assert!(!arquivo_em_teste(&pastas).exists());
    }

    #[tokio::test]
    async fn hash_errado_nao_entra() {
        let (_d, pastas) = Pastas::temporarias();
        let api = servidor(b"jar adulterado", "0".repeat(64)).await;
        let r = garantir_em(&pastas, &manifesto_da_api(&api), "alpha").await;
        assert!(matches!(r, Err(Erro::HashDiferente { .. })));
        assert!(!caminho_jar(&pastas, "1.0.0").exists());
    }

    /// Contra a API de verdade: `LIGEIRINHO_E2E_API=http://127.0.0.1:8790 cargo test -p ligeirinho-core e2e -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn e2e_api_real() {
        let api = std::env::var("LIGEIRINHO_E2E_API").expect("LIGEIRINHO_E2E_API");
        let (d, pastas) = Pastas::temporarias();
        let p = garantir_em(&pastas, &manifesto_da_api(&api), "alpha").await.unwrap();
        let instalado = instalar_e_conferir(d.path(), &p);
        println!("e2e: client {} instalado, {} bytes, sha256 {}", p.versao, std::fs::metadata(&instalado).unwrap().len(), &p.sha256[..12]);
    }

    /// O caminho dos instaladores sem API: `cargo test -p ligeirinho-core e2e_github -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn e2e_github() {
        let (d, pastas) = Pastas::temporarias();
        let p = garantir_em(&pastas, MANIFESTO_GITHUB, "beta").await.unwrap();
        assert!(p.atualizou && !p.offline);
        instalar_e_conferir(d.path(), &p);
        println!("e2e github: client {} instalado, sha256 {}", p.versao, &p.sha256[..12]);
    }

    #[tokio::test]
    async fn sem_api_e_sem_jar_pede_internet() {
        let (_d, pastas) = Pastas::temporarias();
        let r = garantir_em(&pastas, &manifesto_da_api("http://127.0.0.1:9"), "alpha").await;
        assert!(matches!(r, Err(Erro::Validacao(m)) if m.contains("sem internet")));
    }
}
