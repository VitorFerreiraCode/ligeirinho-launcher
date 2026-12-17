//! O jogo fechou com erro: achar a causa (relatório de crash ou o fim do log) e, só quando o
//! jogador clica em enviar, mandar um relatório anônimo para a API (`POST /v1/crash`).

use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::logs;
use crate::paths::Pastas;
use crate::{Resultado, suporte, tester};

const LOG_DO_JOGO: &str = "logs/latest.log";

/// O que a tela mostra e o que vai no relatório. Volta da tela no "Enviar ao suporte": o
/// `arquivo` passa de novo pela checagem de caminho de [`logs::ler`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crash {
    /// Uma linha com a causa provável (vazia se não deu para achar).
    pub resumo: String,
    /// Arquivo para abrir no visualizador (`crash-reports/...` ou `logs/latest.log`).
    pub arquivo: String,
    pub codigo: Option<i32>,
    /// Memória e Java daquela partida (preenchidos por quem abriu o jogo).
    #[serde(default)]
    pub memoria_mb: Option<u32>,
    #[serde(default)]
    pub java: Option<u32>,
}

/// Campo `json` do relatório. Sem nome, uuid nem token.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relatorio {
    pub versao_launcher: String,
    pub versao_minecraft: String,
    pub loader: String,
    pub so: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codigo_saida: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memoria_mb: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java_versao: Option<String>,
}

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
        None => (LOG_DO_JOGO.to_string(), logs::ler(pastas, instancia, LOG_DO_JOGO).map(|t| causa_do_log(&t)).unwrap_or_default()),
    };
    Some(Crash { resumo: cortar(&resumo, 300), arquivo, codigo, memoria_mb: None, java: None })
}

/// O Java caiu antes de o jogo abrir o log (argumento inválido, por exemplo): o `latest.log` é da
/// partida anterior, então a causa vira a primeira linha que o Java escreveu nesta.
pub fn causa_desta_partida<'a>(c: &mut Crash, pastas: &Pastas, instancia: &str, desde: SystemTime, saida: impl Iterator<Item = &'a str>) {
    let log_novo = std::fs::metadata(pastas.instancia(instancia).join(LOG_DO_JOGO)).and_then(|m| m.modified()).is_ok_and(|m| m >= desde);
    if c.arquivo == LOG_DO_JOGO && !log_novo {
        let linha = saida.map(str::trim).find(|l| !l.is_empty() && !l.starts_with("[Ligeirinho]")).unwrap_or_default();
        c.resumo = cortar(linha, 300);
    }
}

/// Monta o campo `json` do relatório.
pub fn montar(c: &Crash, launcher: &str, minecraft: &str, loader: &str) -> Relatorio {
    Relatorio {
        versao_launcher: launcher.into(),
        versao_minecraft: minecraft.into(),
        loader: loader.into(),
        so: crate::system::descricao(),
        codigo_saida: c.codigo,
        memoria_mb: c.memoria_mb,
        java_versao: c.java.map(|j| j.to_string()),
    }
}

/// O crash report (se houver) e o log do jogo num texto só, já limpos por [`logs::ler`]. O crash
/// report vem por último: se passar do limite de envio, quem perde é o começo do log.
fn texto_do_log(pastas: &Pastas, instancia: &str, c: &Crash, client: Option<&str>) -> String {
    let mut partes = Vec::new();
    if let Some(v) = client {
        partes.push(format!("Ligeirinho Client {v}"));
    }
    let arquivos = [LOG_DO_JOGO, c.arquivo.as_str()];
    for arquivo in if c.arquivo == LOG_DO_JOGO { &arquivos[..1] } else { &arquivos[..] } {
        if let Ok(t) = logs::ler(pastas, instancia, arquivo) {
            partes.push(format!("===== {arquivo} =====\n{t}"));
        }
    }
    partes.join("\n\n")
}

/// Manda o relatório com o log e o crash report. Só o clique do jogador chega aqui.
pub async fn enviar(http: &reqwest::Client, api: &str, pastas: &Pastas, instancia: &str, c: &Crash, r: &Relatorio, client: Option<String>) -> Resultado<()> {
    let (p, i, c) = (pastas.clone(), instancia.to_string(), c.clone());
    // Ler, limpar e comprimir pode demorar: fora do runtime.
    let log = tokio::task::spawn_blocking(move || tester::preparar_log(&texto_do_log(&p, &i, &c, client.as_deref())))
        .await
        .map_err(|e| crate::Erro::Validacao(format!("Não deu para montar o relatório: {e}")))?;
    suporte::enviar(http, api, "/v1/crash", None, &serde_json::to_value(r).unwrap_or_default(), &[log]).await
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
        let (_dir, p, inst) = crate::arquivos::instancia_de_teste("pvp");
        crate::arquivos::escrever(&inst, &[("crash-reports/crash-velho.txt", RELATORIO.as_bytes()), ("logs/latest.log", b"[x] [main/ERROR]: falhou\n")]);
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
        assert!(c.resumo.starts_with("Unexpected error"));
        // Vão os dois arquivos; sem crash report, só o log (uma vez).
        let t = texto_do_log(&p, "pvp", &c, Some("1.2.0"));
        assert!(t.contains("NullPointerException") && t.contains("falhou") && t.starts_with("Ligeirinho Client 1.2.0"), "{t}");
        let so_log = analisar(&p, "pvp", depois, Some(1)).unwrap();
        assert_eq!(texto_do_log(&p, "pvp", &so_log, None).matches("falhou").count(), 1);
    }

    #[tokio::test]
    async fn envia_json_e_log_sem_identificar() {
        let (_dir, p, inst) = crate::arquivos::instancia_de_teste("pvp");
        crate::arquivos::escrever(&inst, &[("logs/latest.log", b"[x] [main/ERROR]: falhou --accessToken abc123\n")]);
        let c = Crash { memoria_mb: Some(4096), java: Some(8), ..analisar(&p, "pvp", SystemTime::now(), Some(1)).unwrap() };
        let r = montar(&c, "1.0.3", "1.8.9", "forge");
        let (api, h) = crate::conta::testes::servidor("201 Created", "{}").await;
        enviar(&reqwest::Client::new(), &api, &p, "pvp", &c, &r, None).await.unwrap();
        let req = String::from_utf8_lossy(&h.await.unwrap()).into_owned();
        assert!(req.starts_with("POST /v1/crash ") && req.contains(r#"name="log"; filename="latest.log""#), "{req}");
        for parte in [r#""versaoLauncher":"1.0.3""#, r#""versaoMinecraft":"1.8.9""#, r#""codigoSaida":1"#, r#""memoriaMb":4096"#, r#""javaVersao":"8""#] {
            assert!(req.contains(parte), "faltou {parte}: {req}");
        }
        assert!(!req.contains("abc123") && !req.to_lowercase().contains("authorization"), "{req}");
    }
}
