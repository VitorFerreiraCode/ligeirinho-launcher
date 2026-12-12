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
}

#[derive(Debug, Clone, Deserialize)]
pub struct Canal {
    pub versao: String,
    pub minecraft: String,
    pub loader: String,
    pub jar: Arquivo,
    #[serde(default)]
    pub cosmeticos: Option<Arquivo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Arquivo {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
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
    let mut f = std::fs::File::open(caminho)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

fn versao_valida(v: &str) -> bool {
    !v.is_empty() && v.len() <= 64 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
}

fn ler_conferido(pastas: &Pastas) -> Option<Conferido> {
    let texto = std::fs::read_to_string(pasta(pastas).join("estado.json")).ok()?;
    serde_json::from_str(&texto).ok()
}

fn gravar_conferido(pastas: &Pastas, c: &Conferido) -> Resultado<()> {
    let destino = pasta(pastas).join("estado.json");
    let temp = destino.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec_pretty(c).unwrap_or_default()).map_err(|e| Erro::io(&temp, e))?;
    std::fs::rename(&temp, &destino).map_err(|e| Erro::io(&destino, e))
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
        .send()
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
        Err(e @ Erro::Validacao(_)) => return Err(e),
        Err(e) => {
            eprintln!("[ligeirinho-client] sem manifesto: {e}");
            let fora = servidor_respondeu(&e);
            return match ultimo_conferido(pastas) {
                Some(p) => Ok(Pronto { servidor_fora: fora, ..p }),
                None if fora => Err(Erro::Validacao(
                    "Não deu para baixar o Ligeirinho Client: o servidor de downloads está fora do ar. Tente de novo em alguns minutos.".into(),
                )),
                None => Err(Erro::Validacao("Não deu para baixar o Ligeirinho Client: sem internet. Confira a conexão e tente de novo.".into())),
            };
        }
    };
    let c = m
        .canais
        .get(canal)
        .ok_or_else(|| Erro::Validacao(format!("Ainda não há versão do Ligeirinho Client no canal {canal}.")))?;
    if !versao_valida(&c.versao) || c.jar.sha256.len() != 64 {
        return Err(Erro::Validacao("O manifesto do Ligeirinho Client veio inválido.".into()));
    }
    let jar = caminho_jar(pastas, &c.versao);
    let mut atualizou = false;
    let ja_tem = sha256_arquivo(&jar).is_ok_and(|h| h.eq_ignore_ascii_case(&c.jar.sha256));
    if !ja_tem {
        // Uma nova tentativa se a conexão cair no meio.
        let mut ultimo = None;
        for _ in 0..2 {
            match baixar(http, &c.jar, &jar, ao_baixar.as_ref()).await {
                Ok(()) => {
                    ultimo = None;
                    break;
                }
                Err(e) => ultimo = Some(e),
            }
        }
        if let Some(e) = ultimo {
            // Falhou o download, mas há um jar conferido: joga com ele em vez de travar.
            if let Some(p) = ultimo_conferido(pastas)
                && !matches!(e, Erro::HashDiferente { .. })
            {
                // O manifesto veio, então há internet: quem falhou foi o servidor do jar.
                return Ok(Pronto { servidor_fora: true, ..p });
            }
            return Err(e);
        }
        atualizou = true;
    }
    let sha = c.jar.sha256.to_ascii_lowercase();
    gravar_conferido(pastas, &Conferido { versao: c.versao.clone(), sha256: sha.clone() })?;
    limpar_antigos(pastas, &c.versao);
    Ok(Pronto { versao: c.versao.clone(), offline: false, servidor_fora: false, atualizou, jar, sha256: sha })
}

/// Deixa só o jar atual no cache.
fn limpar_antigos(pastas: &Pastas, atual: &str) {
    let manter = format!("ligeirinho-{atual}.jar");
    let Ok(itens) = std::fs::read_dir(pasta(pastas)) else { return };
    for e in itens.flatten() {
        let nome = e.file_name().to_string_lossy().to_string();
        if nome.starts_with("ligeirinho-") && (nome.ends_with(".jar") || nome.ends_with(".baixando")) && nome != manter {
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
    if let Ok(itens) = std::fs::read_dir(&mods) {
        for e in itens.flatten() {
            let nome = e.file_name().to_string_lossy().to_string();
            if eh_jar_ligeirinho(&nome) && nome != NOME_NA_INSTANCIA {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let destino = mods.join(NOME_NA_INSTANCIA);
    if sha256_arquivo(&destino).is_ok_and(|h| h.eq_ignore_ascii_case(&pronto.sha256)) {
        return Ok(());
    }
    let temp = mods.join("ligeirinho.jar.tmp");
    std::fs::copy(&pronto.jar, &temp).map_err(|e| Erro::io(&temp, e))?;
    std::fs::rename(&temp, &destino).map_err(|e| Erro::io(&destino, e))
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
        std::fs::create_dir_all(inst.join("mods")).unwrap();
        std::fs::write(inst.join("mods/ligeirinho-0.9.jar"), b"velho").unwrap();
        std::fs::write(inst.join("mods/Ligeirinho-copia.jar.disabled"), b"velho").unwrap();
        std::fs::write(inst.join("mods/outro-mod.jar"), b"fica").unwrap();
        std::fs::write(inst.join("mods/ligeirinho.jar"), b"adulterado").unwrap();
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

    #[tokio::test]
    async fn baixa_confere_e_lembra() {
        let (_d, pastas) = Pastas::temporarias();
        let sha = hex::encode(Sha256::digest(b"conteudo do jar"));
        let api = servidor(b"conteudo do jar", sha.clone()).await;
        let p = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api(&api), "alpha", None).await.unwrap();
        assert!(p.atualizou && !p.offline && p.versao == "1.0.0");
        assert_eq!(std::fs::read(&p.jar).unwrap(), b"conteudo do jar");
        // De novo: já está no cache, não baixa.
        let p2 = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api(&api), "alpha", None).await.unwrap();
        assert!(!p2.atualizou);
        // Sem a API: usa o conferido.
        let p3 = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api("http://127.0.0.1:9"), "alpha", None).await.unwrap();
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
        let p4 = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api(&fora), "alpha", None).await.unwrap();
        assert!(p4.offline && p4.servidor_fora);
    }

    #[tokio::test]
    async fn hash_errado_nao_entra() {
        let (_d, pastas) = Pastas::temporarias();
        let api = servidor(b"jar adulterado", "0".repeat(64)).await;
        let r = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api(&api), "alpha", None).await;
        assert!(matches!(r, Err(Erro::HashDiferente { .. })));
        assert!(!caminho_jar(&pastas, "1.0.0").exists());
    }

    /// Contra a API de verdade: `LIGEIRINHO_E2E_API=http://127.0.0.1:8790 cargo test -p ligeirinho-core e2e -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn e2e_api_real() {
        let api = std::env::var("LIGEIRINHO_E2E_API").expect("LIGEIRINHO_E2E_API");
        let (d, pastas) = Pastas::temporarias();
        let p = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api(&api), "alpha", None).await.unwrap();
        let inst = d.path().join("pvp-classico");
        instalar(&p, &inst).unwrap();
        let instalado = inst.join("mods").join(NOME_NA_INSTANCIA);
        assert_eq!(sha256_arquivo(&instalado).unwrap(), p.sha256);
        println!("e2e: client {} instalado, {} bytes, sha256 {}", p.versao, std::fs::metadata(&instalado).unwrap().len(), &p.sha256[..12]);
    }

    /// O caminho dos instaladores sem API: `cargo test -p ligeirinho-core e2e_github -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn e2e_github() {
        let (d, pastas) = Pastas::temporarias();
        let p = garantir(&crate::net::cliente(), &pastas, MANIFESTO_GITHUB, "beta", None).await.unwrap();
        assert!(p.atualizou && !p.offline);
        let inst = d.path().join("pvp-classico");
        instalar(&p, &inst).unwrap();
        assert_eq!(sha256_arquivo(&inst.join("mods").join(NOME_NA_INSTANCIA)).unwrap(), p.sha256);
        println!("e2e github: client {} instalado, sha256 {}", p.versao, &p.sha256[..12]);
    }

    #[tokio::test]
    async fn sem_api_e_sem_jar_pede_internet() {
        let (_d, pastas) = Pastas::temporarias();
        let r = garantir(&crate::net::cliente(), &pastas, &manifesto_da_api("http://127.0.0.1:9"), "alpha", None).await;
        assert!(matches!(r, Err(Erro::Validacao(m)) if m.contains("sem internet")));
    }
}
