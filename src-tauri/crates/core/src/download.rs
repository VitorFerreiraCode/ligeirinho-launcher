//! Downloads em paralelo com checagem de SHA-1, novas tentativas, retomada e progresso.
//!
//! - **Retomada:** o arquivo parcial fica em `<destino>.baixando`; a próxima tentativa (ou o
//!   próximo JOGAR) pede só o resto com `Range`. Se o servidor ignora o `Range`, começa do zero.
//! - **Cache compartilhado:** arquivos de instâncias (mods, modpacks) com SHA-1 conhecido ficam
//!   também em `<dados>/cache/sha1/`, ligados por hardlink. A segunda instância com o mesmo mod
//!   não baixa de novo nem ocupa espaço. Bibliotecas, assets e Java já são uma pasta só.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use futures::StreamExt;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use crate::{Erro, Resultado};

#[derive(Debug, Clone)]
pub struct Tarefa {
    pub url: String,
    pub caminho: PathBuf,
    pub sha1: Option<String>,
    pub tamanho: Option<u64>,
}

/// Progresso de um lote de downloads.
#[derive(Debug, Clone, Copy)]
pub struct ProgressoLote {
    pub feitos: usize,
    pub total: usize,
    pub bytes: u64,
}

pub type AoProgredir = Arc<dyn Fn(ProgressoLote) + Send + Sync>;

/// Pasta de dados do launcher, para o cache compartilhado (ver [`usar_cache`]).
static RAIZ_CACHE: OnceLock<PathBuf> = OnceLock::new();

/// Liga o cache compartilhado para arquivos de `<raiz>/instancias/`. Chamado uma vez ao abrir.
pub fn usar_cache(raiz: &Path) {
    let _ = RAIZ_CACHE.set(raiz.to_path_buf());
}

fn pasta_cache(raiz: &Path) -> PathBuf {
    raiz.join("cache").join("sha1")
}

/// Onde o arquivo ficaria no cache, se ele entra no cache.
fn no_cache(t: &Tarefa) -> Option<PathBuf> {
    let raiz = RAIZ_CACHE.get()?;
    let sha1 = t.sha1.as_ref().filter(|h| h.len() == 40 && h.chars().all(|c| c.is_ascii_hexdigit()))?.to_ascii_lowercase();
    if !t.caminho.starts_with(raiz.join("instancias")) {
        return None;
    }
    Some(pasta_cache(raiz).join(&sha1[..2]).join(sha1))
}

/// Hardlink (sem gastar espaço) ou, se o sistema não deixar, cópia.
fn ligar(de: &Path, para: &Path) -> std::io::Result<()> {
    if let Some(p) = para.parent() {
        std::fs::create_dir_all(p)?;
    }
    let _ = std::fs::remove_file(para);
    std::fs::hard_link(de, para).or_else(|_| std::fs::copy(de, para).map(|_| ()))
}

/// Pega do cache, se estiver lá e bater o SHA-1.
fn do_cache(t: &Tarefa) -> bool {
    let Some(c) = no_cache(t) else { return false };
    let Some(esperado) = &t.sha1 else { return false };
    if !sha1_arquivo(&c).is_ok_and(|h| h.eq_ignore_ascii_case(esperado)) {
        return false;
    }
    ligar(&c, &t.caminho).is_ok()
}

/// Guarda no cache o que acabou de baixar (falhar aqui não atrapalha o download).
fn guardar_no_cache(t: &Tarefa) {
    if let Some(c) = no_cache(t)
        && !c.exists()
    {
        let _ = ligar(&t.caminho, &c);
    }
}

/// Tira do cache o que nenhuma instância usa mais (só sobrou o link do próprio cache).
/// Devolve os bytes liberados. No Windows o número de links não é exposto: lá não apaga nada.
pub fn limpar_cache(raiz: &Path) -> u64 {
    let mut liberados = 0;
    let Ok(pastas) = std::fs::read_dir(pasta_cache(raiz)) else { return 0 };
    for p in pastas.flatten() {
        let Ok(arquivos) = std::fs::read_dir(p.path()) else { continue };
        for a in arquivos.flatten() {
            let Ok(m) = a.metadata() else { continue };
            #[cfg(unix)]
            let sozinho = {
                use std::os::unix::fs::MetadataExt;
                m.nlink() <= 1
            };
            #[cfg(not(unix))]
            let sozinho = false;
            if sozinho && std::fs::remove_file(a.path()).is_ok() {
                liberados += m.len();
            }
        }
    }
    liberados
}

const PARALELOS: usize = 16;
const TENTATIVAS: usize = 3;

pub fn sha1_arquivo(caminho: &Path) -> std::io::Result<String> {
    crate::arquivos::hash_arquivo::<Sha1>(caminho)
}

/// Já temos o arquivo? Com SHA-1, confere o conteúdo; sem, basta existir (e bater o tamanho, se conhecido).
fn ja_existe(t: &Tarefa) -> bool {
    let Ok(meta) = std::fs::metadata(&t.caminho) else { return false };
    if t.tamanho.is_some_and(|s| s != meta.len()) {
        return false;
    }
    match &t.sha1 {
        Some(esperado) => sha1_arquivo(&t.caminho).is_ok_and(|h| h.eq_ignore_ascii_case(esperado)),
        None => true,
    }
}

async fn baixar_um(http: &reqwest::Client, t: &Tarefa, bytes: &AtomicU64) -> Resultado<()> {
    if let Some(pasta) = t.caminho.parent() {
        tokio::fs::create_dir_all(pasta).await.map_err(|e| Erro::io(pasta, e))?;
    }
    let temp = t.caminho.with_extension("baixando");
    let ja_tem = ja_baixado(t, &temp).await;
    let resp = pedir(http, t, ja_tem).await?;
    let continuando = ja_tem > 0 && resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut hash = Sha1::new();
    let arquivo = abrir_temporario(&temp, continuando, &mut hash).await?;
    gravar_corpo(t, resp, arquivo, &temp, &mut hash, bytes).await?;
    conferir_e_mover(t, &temp, hash).await
}

fn erro_rede(t: &Tarefa) -> impl Fn(reqwest::Error) -> Erro + '_ {
    |fonte| Erro::Rede { url: t.url.clone(), fonte }
}

/// Retomada: o que já veio numa tentativa anterior (menor que o tamanho esperado, se souber).
async fn ja_baixado(t: &Tarefa, temp: &Path) -> u64 {
    let ja_tem = tokio::fs::metadata(temp).await.map(|m| m.len()).unwrap_or(0);
    if t.tamanho.is_some_and(|s| ja_tem >= s) { 0 } else { ja_tem }
}

/// Pede o arquivo; com parte já baixada, só o resto (`Range`).
async fn pedir(http: &reqwest::Client, t: &Tarefa, ja_tem: u64) -> Resultado<reqwest::Response> {
    let mut pedido = http.get(&t.url);
    if ja_tem > 0 {
        pedido = pedido.header(reqwest::header::RANGE, format!("bytes={ja_tem}-"));
    }
    pedido.send().await.and_then(|r| r.error_for_status()).map_err(erro_rede(t))
}

/// Abre o `.baixando`: continuando, para acrescentar; senão, vazio.
async fn abrir_temporario(temp: &Path, continuando: bool, hash: &mut Sha1) -> Resultado<tokio::fs::File> {
    if !continuando {
        return tokio::fs::File::create(temp).await.map_err(|e| Erro::io(temp, e));
    }
    // O SHA-1 precisa ver o arquivo inteiro: primeiro o pedaço que já estava no disco.
    let parcial = tokio::fs::read(temp).await.map_err(|e| Erro::io(temp, e))?;
    hash.update(&parcial);
    tokio::fs::OpenOptions::new().append(true).open(temp).await.map_err(|e| Erro::io(temp, e))
}

async fn gravar_corpo(t: &Tarefa, resp: reqwest::Response, mut arquivo: tokio::fs::File, temp: &Path, hash: &mut Sha1, bytes: &AtomicU64) -> Resultado<()> {
    let mut corpo = resp.bytes_stream();
    while let Some(pedaco) = corpo.next().await {
        // Caiu no meio: o `.baixando` fica para a próxima tentativa continuar.
        let pedaco = pedaco.map_err(erro_rede(t))?;
        hash.update(&pedaco);
        bytes.fetch_add(pedaco.len() as u64, Ordering::Relaxed);
        arquivo.write_all(&pedaco).await.map_err(|e| Erro::io(temp, e))?;
    }
    arquivo.flush().await.map_err(|e| Erro::io(temp, e))
}

/// Confere o SHA-1 (se conhecido) e troca o `.baixando` pelo arquivo final.
async fn conferir_e_mover(t: &Tarefa, temp: &Path, hash: Sha1) -> Resultado<()> {
    if let Some(esperado) = &t.sha1
        && !hex::encode(hash.finalize()).eq_ignore_ascii_case(esperado)
    {
        let _ = tokio::fs::remove_file(temp).await;
        return Err(Erro::HashDiferente { caminho: t.caminho.clone() });
    }
    tokio::fs::rename(temp, &t.caminho).await.map_err(|e| Erro::io(&t.caminho, e))?;
    guardar_no_cache(t);
    Ok(())
}

/// Baixa o que falta, até 16 por vez, com até 3 tentativas por arquivo.
pub async fn baixar_todos(http: &reqwest::Client, tarefas: Vec<Tarefa>, ao_progredir: Option<AoProgredir>) -> Resultado<()> {
    let faltando: Vec<Tarefa> = tokio::task::spawn_blocking(move || {
        tarefas
            .into_iter()
            .filter(|t| {
                if ja_existe(t) {
                    // Instalado antes do cache existir: entra nele agora (hardlink, sem custo).
                    guardar_no_cache(t);
                    return false;
                }
                !do_cache(t)
            })
            .collect()
    })
        .await
        .map_err(|e| Erro::Validacao(e.to_string()))?;
    let total = faltando.len();
    let feitos = AtomicUsize::new(0);
    let bytes = AtomicU64::new(0);
    let avisar = || {
        if let Some(f) = &ao_progredir {
            f(ProgressoLote { feitos: feitos.load(Ordering::Relaxed), total, bytes: bytes.load(Ordering::Relaxed) });
        }
    };
    avisar();
    // Futures montados antes do stream: com closure dentro do `map`, o future deixa de ser `Send`.
    let trabalhos: Vec<_> = faltando
        .iter()
        .map(|t| async {
            let mut ultimo = Ok(());
            for _ in 0..TENTATIVAS {
                ultimo = baixar_um(http, t, &bytes).await;
                if ultimo.is_ok() {
                    break;
                }
            }
            feitos.fetch_add(1, Ordering::Relaxed);
            avisar();
            ultimo
        })
        .collect();
    let resultados: Vec<Resultado<()>> = futures::stream::iter(trabalhos).buffer_unordered(PARALELOS).collect().await;
    resultados.into_iter().collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::Mutex;
    use tokio::io::AsyncReadExt;

    /// Servidor HTTP mínimo que respeita `Range` e anota os pedidos.
    async fn servidor(corpo: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/arquivo.jar", ouvinte.local_addr().unwrap());
        let pedidos = Arc::new(Mutex::new(Vec::new()));
        let anotados = pedidos.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = ouvinte.accept().await else { return };
                let corpo = corpo.clone();
                let anotados = anotados.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let pedido = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                    let inicio = pedido.lines().find_map(|l| l.strip_prefix("range: bytes=")).and_then(|r| r.trim_end_matches('-').trim_end_matches("-\r").split('-').next()?.trim().parse::<usize>().ok());
                    anotados.lock().unwrap().push(pedido.lines().find(|l| l.starts_with("range")).unwrap_or("").to_string());
                    let (status, parte) = match inicio {
                        Some(i) if i < corpo.len() => ("206 Partial Content", &corpo[i..]),
                        _ => ("200 OK", &corpo[..]),
                    };
                    let cab = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", parte.len());
                    let _ = s.write_all(cab.as_bytes()).await;
                    let _ = s.write_all(parte).await;
                });
            }
        });
        (url, pedidos)
    }

    fn sha1_de(b: &[u8]) -> String {
        hex::encode(Sha1::digest(b))
    }

    /// Baixa `corpo` com um `.baixando` já no disco, confere o resultado e devolve os `Range` pedidos.
    async fn baixar_com_parcial(corpo: &[u8], parcial: &[u8]) -> Vec<String> {
        let (url, pedidos) = servidor(corpo.to_vec()).await;
        let dir = tempfile::tempdir().unwrap();
        let destino = dir.path().join("mod.jar");
        std::fs::write(destino.with_extension("baixando"), parcial).unwrap();
        let t = Tarefa { url, caminho: destino.clone(), sha1: Some(sha1_de(corpo)), tamanho: Some(corpo.len() as u64) };
        baixar_todos(&reqwest::Client::new(), vec![t], None).await.unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), corpo);
        pedidos.lock().unwrap().clone()
    }

    #[tokio::test]
    async fn continua_de_onde_parou() {
        let corpo: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        // Metade já veio numa tentativa que caiu.
        let pedidos = baixar_com_parcial(&corpo, &corpo[..40_000]).await;
        assert!(pedidos[0].contains("bytes=40000-"), "{pedidos:?}");
    }

    #[tokio::test]
    async fn parcial_estragado_recomeca() {
        // O parcial não bate com o começo do arquivo: o SHA-1 falha, a tentativa seguinte começa do zero.
        baixar_com_parcial(b"conteudo certo do arquivo", b"lixo").await;
    }

    #[tokio::test]
    async fn segunda_instancia_usa_o_cache() {
        let corpo = b"mod compartilhado".to_vec();
        let (url, pedidos) = servidor(corpo.clone()).await;
        let raiz = Box::leak(Box::new(tempfile::tempdir().unwrap())).path().to_path_buf();
        usar_cache(&raiz);
        let tarefa = |inst: &str| Tarefa {
            url: url.clone(),
            caminho: raiz.join("instancias").join(inst).join("mods/x.jar"),
            sha1: Some(sha1_de(&corpo)),
            tamanho: Some(corpo.len() as u64),
        };
        let http = reqwest::Client::new();
        baixar_todos(&http, vec![tarefa("a")], None).await.unwrap();
        baixar_todos(&http, vec![tarefa("b")], None).await.unwrap();
        assert_eq!(pedidos.lock().unwrap().len(), 1, "a segunda veio do cache");
        assert_eq!(std::fs::read(raiz.join("instancias/b/mods/x.jar")).unwrap(), corpo);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(std::fs::metadata(raiz.join("instancias/b/mods/x.jar")).unwrap().nlink(), 3);
            // Apagando as duas instâncias, o cache fica sozinho e sai na limpeza.
            std::fs::remove_dir_all(raiz.join("instancias")).unwrap();
            assert_eq!(limpar_cache(&raiz), corpo.len() as u64);
        }
    }
}
