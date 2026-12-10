//! O jogo fechou com erro: achar a causa (relatório de crash ou o fim do log) e, se o jogador
//! deixar, mandar um relatório anônimo para a API (`POST /v1/crash`).

use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::logs;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

/// O que a tela mostra e o que vai no relatório. Volta da tela no "Enviar relatório": o
/// `arquivo` passa de novo pela checagem de caminho de [`logs::ler`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crash {
    /// Uma linha com a causa provável (vazia se não deu para achar).
    pub resumo: String,
    /// Arquivo para abrir no visualizador (`crash-reports/...` ou `logs/latest.log`).
    pub arquivo: String,
    pub codigo: Option<i32>,
}

/// Relatório enviado. Sem nome, uuid nem token; o log já sai limpo de [`logs::ler`].
#[derive(Debug, Clone, Serialize)]
pub struct Relatorio {
    pub launcher: String,
    pub client: Option<String>,
    pub minecraft: String,
    pub loader: String,
    pub sistema: String,
    pub java: Option<String>,
    pub codigo: Option<i32>,
    pub resumo: String,
    pub log: String,
}

const MAX_LOG: usize = 60 * 1024;

/// Crash report mais novo que `desde`, se houver.
fn relatorio_novo(pasta: &Path, desde: SystemTime) -> Option<String> {
    std::fs::read_dir(pasta.join("crash-reports"))
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().to_string_lossy().to_string())))
        .filter(|(m, _)| *m >= desde)
        .max()
        .map(|(_, n)| format!("crash-reports/{n}"))
}

/// A causa num relatório de crash: "Description:" e a primeira linha da exceção.
fn causa_do_relatorio(texto: &str) -> String {
    let mut linhas = texto.lines();
    let descricao = linhas.by_ref().find_map(|l| l.strip_prefix("Description: ")).map(str::trim).unwrap_or("");
    let excecao = linhas.map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    match (descricao.is_empty(), excecao.is_empty()) {
        (false, false) => format!("{descricao}: {excecao}"),
        (false, true) => descricao.to_string(),
        _ => excecao.to_string(),
    }
}

/// Sem relatório: a última exceção ou linha de erro do log.
fn causa_do_log(texto: &str) -> String {
    let linhas: Vec<&str> = texto.lines().collect();
    linhas
        .iter()
        .rev()
        .find(|l| {
            let l = l.trim_start();
            (l.contains("Exception") || l.contains("Error:")) && !l.starts_with("at ")
        })
        .or_else(|| linhas.iter().rev().find(|l| l.contains("/ERROR]") || l.contains("/FATAL]")))
        .map(|l| l.trim().to_string())
        .unwrap_or_default()
}

fn cortar(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max - 1).collect::<String>() + "…" }
}

/// `codigo` é o do processo (`None` quando o launcher fechou o jogo). Devolve `None` se o
/// jogo saiu normalmente.
pub fn analisar(pastas: &Pastas, instancia: &str, desde: SystemTime, codigo: Option<i32>) -> Option<Crash> {
    let pasta = pastas.instancia(instancia);
    let relatorio = relatorio_novo(&pasta, desde);
    let caiu = relatorio.is_some() || codigo.is_some_and(|c| c != 0);
    if !caiu {
        return None;
    }
    let (arquivo, resumo) = match &relatorio {
        Some(r) => (r.clone(), logs::ler(pastas, instancia, r).map(|t| causa_do_relatorio(&t)).unwrap_or_default()),
        None => ("logs/latest.log".to_string(), logs::ler(pastas, instancia, "logs/latest.log").map(|t| causa_do_log(&t)).unwrap_or_default()),
    };
    Some(Crash { resumo: cortar(&resumo, 300), arquivo, codigo })
}

/// Monta o relatório com o arquivo do crash (já limpo) cortado no fim.
pub fn montar(pastas: &Pastas, instancia: &str, c: &Crash, launcher: &str, client: Option<String>, minecraft: &str, loader: &str, java: Option<String>) -> Relatorio {
    let log = logs::ler(pastas, instancia, &c.arquivo).unwrap_or_default();
    let log = if log.len() > MAX_LOG {
        let mut i = log.len() - MAX_LOG;
        while !log.is_char_boundary(i) {
            i += 1;
        }
        log[i..].to_string()
    } else {
        log
    };
    Relatorio {
        launcher: launcher.into(),
        client,
        minecraft: minecraft.into(),
        loader: loader.into(),
        sistema: crate::system::descricao(),
        java,
        codigo: c.codigo,
        resumo: if c.resumo.is_empty() { "sem causa identificada".into() } else { cortar(&c.resumo, 480) },
        log,
    }
}

pub async fn enviar(http: &reqwest::Client, api: &str, r: &Relatorio) -> Resultado<()> {
    let url = format!("{}/v1/crash", api.trim_end_matches('/'));
    http.post(&url).json(r).send().await.and_then(|x| x.error_for_status()).map_err(|fonte| Erro::Rede { url, fonte })?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    const RELATORIO: &str = "---- Minecraft Crash Report ----\n// Uh... Did I do that?\n\nTime: 10/12/26 21:30\nDescription: Unexpected error\n\njava.lang.NullPointerException: Unexpected error\n\tat net.minecraft.client.renderer.EntityRenderer.a(SourceFile:123)\n";

    #[test]
    fn causa_pelo_relatorio_e_pelo_log() {
        assert_eq!(causa_do_relatorio(RELATORIO), "Unexpected error: java.lang.NullPointerException: Unexpected error");
        let log = "[21:30:01] [Client thread/INFO]: ok\n[21:30:09] [Client thread/ERROR]: Unreported exception thrown!\njava.lang.OutOfMemoryError: Java heap space\n\tat x.y(Z.java:1)\n[21:30:10] [Client thread/INFO]: Stopping!";
        assert_eq!(causa_do_log(log), "java.lang.OutOfMemoryError: Java heap space");
    }

    #[test]
    fn so_conta_crash_novo_ou_codigo_de_erro() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        let inst = p.instancia("pvp");
        std::fs::create_dir_all(inst.join("crash-reports")).unwrap();
        std::fs::create_dir_all(inst.join("logs")).unwrap();
        std::fs::write(inst.join("crash-reports/crash-velho.txt"), RELATORIO).unwrap();
        std::fs::write(inst.join("logs/latest.log"), "[x] [main/ERROR]: falhou\n").unwrap();
        let depois = SystemTime::now() + std::time::Duration::from_secs(5);
        // Saiu normal e o crash é antigo: nada.
        assert!(analisar(&p, "pvp", depois, Some(0)).is_none());
        assert!(analisar(&p, "pvp", depois, None).is_none());
        // Código de erro sem crash novo: causa pelo log.
        let c = analisar(&p, "pvp", depois, Some(1)).unwrap();
        assert_eq!((c.arquivo.as_str(), c.resumo.as_str()), ("logs/latest.log", "[x] [main/ERROR]: falhou"));
        // Crash novo, mesmo com código 0.
        let c = analisar(&p, "pvp", SystemTime::UNIX_EPOCH, Some(0)).unwrap();
        assert_eq!(c.arquivo, "crash-reports/crash-velho.txt");
        let r = montar(&p, "pvp", &c, "0.0.11", None, "1.8.9", "forge", Some("jre-legacy".into()));
        assert!(r.log.contains("NullPointerException") && r.resumo.starts_with("Unexpected error"));
    }
}
