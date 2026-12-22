//! O jogo fechou com erro: achar a causa (relatório de crash ou o fim do log) e, só quando o
//! jogador clica em enviar, mandar um relatório anônimo para a API (`POST /v1/crash`).

use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::logs;
use crate::paths::Pastas;
use crate::{Resultado, suporte, tester};

mod doutor;
mod mods;

pub use doutor::{Confianca, Diagnostico, ModCulpado, Problema};

const LOG_DO_JOGO: &str = "logs/latest.log";
const LOG_DEBUG: &str = "logs/debug.log";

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
    /// O que o Crash Doctor achou (`None`: nada certo o bastante).
    #[serde(default)]
    pub diagnostico: Option<Diagnostico>,
}

/// O diagnóstico no relatório: sem as linhas do log (o log já vai inteiro, limpo).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumoDiagnostico {
    pub problema: Problema,
    pub confianca: Confianca,
    pub culpados: Vec<ModCulpado>,
    pub requisitos: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java: Option<u32>,
    pub sugestao: String,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostico: Option<ResumoDiagnostico>,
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

pub(crate) fn cortar(s: &str, max: usize) -> String {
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
    Some(Crash { resumo: cortar(&resumo, 300), arquivo, codigo, memoria_mb: None, java: None, diagnostico: None })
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

fn novo_desde(caminho: &Path, desde: SystemTime) -> bool {
    std::fs::metadata(caminho).and_then(|m| m.modified()).is_ok_and(|m| m >= desde)
}

/// O `hs_err_pid*.log` que o Java escreve na pasta do jogo quando cai em código nativo (driver de
/// vídeo, por exemplo). Só o começo, que tem o "Problematic frame".
fn hs_err(pasta: &Path, desde: SystemTime) -> Option<String> {
    use std::io::Read;
    let (_, caminho) = std::fs::read_dir(pasta)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("hs_err_pid") && n.ends_with(".log")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(m, _)| *m >= desde)
        .max()?;
    let mut bytes = Vec::new();
    std::fs::File::open(caminho).ok()?.take(64 * 1024).read_to_end(&mut bytes).ok()?;
    Some(logs::limpar(&String::from_utf8_lossy(&bytes)))
}

/// Crash Doctor: junta o crash report, os logs desta partida, o `hs_err` e a saída do processo,
/// indexa os mods da instância e aponta o culpado em `c.diagnostico`.
pub fn diagnosticar<'a>(c: &mut Crash, pastas: &Pastas, instancia: &str, desde: SystemTime, saida: impl Iterator<Item = &'a str>) {
    let pasta = pastas.instancia(instancia);
    let (loader, versao) = crate::instancias::achar(pastas, instancia).map(|i| (i.loader, i.versao)).unwrap_or_default();
    let relatorio = c.arquivo.starts_with("crash-reports/").then(|| logs::ler(pastas, instancia, &c.arquivo).ok()).flatten();
    let mut log = String::new();
    for rel in [LOG_DO_JOGO, LOG_DEBUG] {
        if novo_desde(&pasta.join(rel), desde)
            && let Ok(t) = logs::ler(pastas, instancia, rel)
        {
            log.push_str(&t);
            log.push('\n');
        }
    }
    if let Some(h) = hs_err(&pasta, desde) {
        log.push_str(&h);
        log.push('\n');
    }
    let saida: Vec<&str> = saida.collect();
    log.push_str(&logs::limpar(&saida.join("\n")));
    let mods = mods::indexar(&pasta.join("mods"));
    c.diagnostico = doutor::diagnosticar(&doutor::Entrada { relatorio: relatorio.as_deref(), log: &log, loader: &loader, versao: &versao, mods: &mods });
}

/// Link da página do mod: a do Modrinth se ele veio de lá (pelo índice da instância ou pelo SHA-1
/// do arquivo); senão, a busca do Modrinth pelo nome.
pub async fn pagina_do_mod(http: &reqwest::Client, pastas: &Pastas, instancia: &str, arquivo: &str) -> Resultado<String> {
    pagina_do_mod_em(http, crate::conteudo::API, pastas, instancia, arquivo).await
}

async fn pagina_do_mod_em(http: &reqwest::Client, api: &str, pastas: &Pastas, instancia: &str, arquivo: &str) -> Resultado<String> {
    let arquivo = crate::conteudo::nome_seguro(arquivo)?;
    let pasta = pastas.instancia(instancia);
    let base = arquivo.strip_suffix(".disabled").unwrap_or(arquivo);
    if let Some(o) = crate::conteudo::origens(&pasta).get(base) {
        return Ok(format!("https://modrinth.com/mod/{}", o.slug));
    }
    let caminho = pasta.join("mods").join(arquivo);
    if let Ok(hash) = crate::download::sha1_arquivo(&caminho) {
        #[derive(Deserialize)]
        struct Versao {
            project_id: String,
        }
        let url = format!("{api}/version_file/{hash}?algorithm=sha1");
        if let Ok(v) = crate::net::json::<Versao>(http, &url).await
            && v.project_id.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Ok(format!("https://modrinth.com/mod/{}", v.project_id));
        }
    }
    let nome = mods::ler_jar(&caminho, arquivo).nome_visivel();
    let nome = nome.strip_suffix(".jar").unwrap_or(&nome);
    Ok(format!("https://modrinth.com/mods?q={}", url::form_urlencoded::byte_serialize(nome.as_bytes()).collect::<String>()))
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
        diagnostico: c.diagnostico.clone().map(|d| ResumoDiagnostico {
            problema: d.problema,
            confianca: d.confianca,
            culpados: d.culpados,
            requisitos: d.requisitos,
            java: d.java,
            sugestao: d.sugestao,
        }),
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

    #[tokio::test]
    async fn doutor_le_os_arquivos_da_partida_e_vai_no_relatorio() {
        let (_dir, p, inst) = crate::arquivos::instancia_de_teste("pvp");
        std::fs::create_dir_all(inst.join("mods")).unwrap();
        mods::testes::jar(&inst.join("mods/iris.jar"), &[("fabric.mod.json", r#"{"id":"iris","name":"Iris","version":"1.7.0"}"#)]);
        let log = "[x] [main/ERROR]: Incompatible mods found!\n\t - Mod 'Iris' (iris) 1.7.0 requires any version of fabric-api, which is missing!\n";
        crate::arquivos::escrever(&inst, &[("logs/latest.log", log.as_bytes())]);
        let desde = SystemTime::now() - std::time::Duration::from_secs(5);
        let mut c = analisar(&p, "pvp", desde, Some(1)).unwrap();
        diagnosticar(&mut c, &p, "pvp", desde, std::iter::empty());
        let d = c.diagnostico.clone().unwrap();
        assert_eq!((d.problema, d.culpados[0].arquivo.as_deref(), d.requisitos.as_slice()), (Problema::DependenciaFaltando, Some("iris.jar"), &["fabric-api".to_string()][..]));
        let json = serde_json::to_string(&montar(&c, "1.0.4", "1.20.1", "fabric")).unwrap();
        assert!(json.contains(r#""diagnostico":{"problema":"dependenciaFaltando","confianca":"alta""#) && !json.contains("evidencias"), "{json}");

        // Log velho (de outra partida): só a saída do processo conta, e ela também é limpa.
        let depois = SystemTime::now() + std::time::Duration::from_secs(5);
        let mut c = Crash { arquivo: LOG_DO_JOGO.into(), resumo: String::new(), codigo: Some(1), memoria_mb: None, java: None, diagnostico: None };
        diagnosticar(&mut c, &p, "pvp", depois, ["Error occurred during initialization of VM", "Could not reserve enough space for 8388608KB object heap"].into_iter());
        assert_eq!(c.diagnostico.unwrap().problema, Problema::MemoriaDemais);

        // hs_err desta partida na pasta do jogo.
        crate::arquivos::escrever(&inst, &[("logs/latest.log", b"[x] [Render thread/INFO]: ok\n"), ("hs_err_pid42.log", b"# Problematic frame:\n# C  [nvoglv64.dll+0x123]\n")]);
        let mut c = Crash { arquivo: LOG_DO_JOGO.into(), resumo: String::new(), codigo: Some(-1), memoria_mb: None, java: None, diagnostico: None };
        diagnosticar(&mut c, &p, "pvp", desde, std::iter::empty());
        let d = c.diagnostico.unwrap();
        assert_eq!((d.problema, d.requisitos.as_slice()), (Problema::DriverDeVideo, &["NVIDIA".to_string()][..]));
    }

    #[tokio::test]
    async fn pagina_do_mod_pelo_indice_pelo_hash_ou_busca() {
        let (_dir, p, inst) = crate::arquivos::instancia_de_teste("pvp");
        std::fs::create_dir_all(inst.join("mods")).unwrap();
        mods::testes::jar(&inst.join("mods/iris.jar"), &[("fabric.mod.json", r#"{"id":"iris","name":"Iris Shaders"}"#)]);
        let http = reqwest::Client::new();
        assert!(pagina_do_mod_em(&http, "http://127.0.0.1:9", &p, "pvp", "../x.jar").await.is_err());

        let (api, _h) = crate::conta::testes::servidor("200 OK", r#"{"project_id":"YL57xq9U"}"#).await;
        assert_eq!(pagina_do_mod_em(&http, &api, &p, "pvp", "iris.jar").await.unwrap(), "https://modrinth.com/mod/YL57xq9U");

        let (api, _h) = crate::conta::testes::servidor("404 Not Found", "{}").await;
        assert_eq!(pagina_do_mod_em(&http, &api, &p, "pvp", "iris.jar").await.unwrap(), "https://modrinth.com/mods?q=Iris+Shaders");

        crate::arquivos::escrever(&inst, &[("conteudo-ligeirinho.json", br#"{"arquivos":{"iris.jar":{"projeto":"YL57xq9U","slug":"iris","titulo":"Iris","icone":null,"versao":"1.7"}}}"#)]);
        assert_eq!(pagina_do_mod_em(&http, "http://127.0.0.1:9", &p, "pvp", "iris.jar.disabled").await.unwrap(), "https://modrinth.com/mod/iris");
    }
}
