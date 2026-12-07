//! Downloads em paralelo com checagem de SHA-1, novas tentativas e progresso.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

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

const PARALELOS: usize = 16;
const TENTATIVAS: usize = 3;

pub fn sha1_arquivo(caminho: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(caminho)?;
    let mut h = Sha1::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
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
    let erro_rede = |fonte| Erro::Rede { url: t.url.clone(), fonte };
    let resp = http.get(&t.url).send().await.and_then(|r| r.error_for_status()).map_err(erro_rede)?;
    let mut arquivo = tokio::fs::File::create(&temp).await.map_err(|e| Erro::io(&temp, e))?;
    let mut hash = Sha1::new();
    let mut corpo = resp.bytes_stream();
    while let Some(pedaco) = corpo.next().await {
        let pedaco = pedaco.map_err(erro_rede)?;
        hash.update(&pedaco);
        bytes.fetch_add(pedaco.len() as u64, Ordering::Relaxed);
        arquivo.write_all(&pedaco).await.map_err(|e| Erro::io(&temp, e))?;
    }
    arquivo.flush().await.map_err(|e| Erro::io(&temp, e))?;
    drop(arquivo);
    if let Some(esperado) = &t.sha1
        && !hex::encode(hash.finalize()).eq_ignore_ascii_case(esperado)
    {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(Erro::HashDiferente { caminho: t.caminho.clone() });
    }
    tokio::fs::rename(&temp, &t.caminho).await.map_err(|e| Erro::io(&t.caminho, e))
}

/// Baixa o que falta, até 16 por vez, com até 3 tentativas por arquivo.
pub async fn baixar_todos(http: &reqwest::Client, tarefas: Vec<Tarefa>, ao_progredir: Option<AoProgredir>) -> Resultado<()> {
    let faltando: Vec<Tarefa> = tokio::task::spawn_blocking(move || tarefas.into_iter().filter(|t| !ja_existe(t)).collect())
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
