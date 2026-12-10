//! Logs e relatórios de crash de uma instância: listar, ler (inclusive `.log.gz`) e publicar
//! no mclo.gs para mandar o link a alguém (só quando o jogador pede, com dados sensíveis tirados).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::Pastas;
use crate::{Erro, Resultado};

/// Lê no máximo isto do fim do arquivo (logs longos travariam a tela).
const MAX_LEITURA: usize = 2 * 1024 * 1024;
/// O mclo.gs aceita até ~10 MB; mandamos só o fim.
const MAX_ENVIO: usize = 4 * 1024 * 1024;
const URL_MCLOGS: &str = "https://api.mclo.gs/1/log";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArquivoLog {
    /// Relativo à instância: `logs/latest.log`, `crash-reports/crash-....txt`.
    pub caminho: String,
    pub tipo: &'static str,
    pub tamanho: u64,
    /// Data de modificação (RFC 3339).
    pub modificado: Option<String>,
}

fn data(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(chrono::DateTime::<chrono::Utc>::from(m).to_rfc3339())
}

/// Logs (`logs/*.log`, `logs/*.log.gz`) e crashes (`crash-reports/*.txt`), mais novos primeiro.
pub fn listar(pastas: &Pastas, instancia: &str) -> Vec<ArquivoLog> {
    let raiz = pastas.instancia(instancia);
    let mut lista = Vec::new();
    for (pasta, tipo) in [("crash-reports", "crash"), ("logs", "log")] {
        let Ok(d) = std::fs::read_dir(raiz.join(pasta)) else { continue };
        for e in d.flatten() {
            let nome = e.file_name().to_string_lossy().to_string();
            let aceito = match tipo {
                "crash" => nome.ends_with(".txt"),
                _ => nome.ends_with(".log") || nome.ends_with(".log.gz"),
            };
            if !aceito || !e.path().is_file() {
                continue;
            }
            lista.push(ArquivoLog {
                caminho: format!("{pasta}/{nome}"),
                tipo,
                tamanho: e.metadata().map(|m| m.len()).unwrap_or(0),
                modificado: data(&e.path()),
            });
        }
    }
    // latest.log sempre primeiro; o resto pela data.
    lista.sort_by(|a, b| (b.caminho == "logs/latest.log").cmp(&(a.caminho == "logs/latest.log")).then(b.modificado.cmp(&a.modificado)));
    lista
}

/// Só caminhos de dentro de `logs/` e `crash-reports/`, sem subir pasta.
fn caminho_seguro(raiz: &Path, rel: &str) -> Option<PathBuf> {
    let mut partes = rel.split('/');
    let pasta = partes.next()?;
    let nome = partes.next()?;
    if partes.next().is_some() || !matches!(pasta, "logs" | "crash-reports") || nome.is_empty() || nome.starts_with('.') || nome.contains('\\') {
        return None;
    }
    Some(raiz.join(pasta).join(nome))
}

/// Texto do arquivo (o fim, se for grande), já sem dados sensíveis.
pub fn ler(pastas: &Pastas, instancia: &str, rel: &str) -> Resultado<String> {
    let arq = caminho_seguro(&pastas.instancia(instancia), rel).ok_or_else(|| Erro::Validacao("arquivo de log inválido".into()))?;
    let bytes = std::fs::read(&arq).map_err(|e| Erro::io(&arq, e))?;
    let bytes = if rel.ends_with(".gz") {
        let mut saida = Vec::new();
        flate2::read::GzDecoder::new(&bytes[..]).take(64 * 1024 * 1024).read_to_end(&mut saida).map_err(|e| Erro::io(&arq, e))?;
        saida
    } else {
        bytes
    };
    let texto = String::from_utf8_lossy(&bytes);
    Ok(limpar(&fim(&texto, MAX_LEITURA)))
}

/// Os últimos `max` bytes, cortando numa quebra de linha.
fn fim(texto: &str, max: usize) -> String {
    if texto.len() <= max {
        return texto.to_string();
    }
    let mut i = texto.len() - max;
    while !texto.is_char_boundary(i) {
        i += 1;
    }
    let resto = &texto[i..];
    let resto = resto.find('\n').map_or(resto, |n| &resto[n + 1..]);
    format!("[… início cortado, o arquivo é grande …]\n{resto}")
}

/// Tira o que não pode sair do PC: token de acesso, a pasta do usuário (tem o nome dele) e IPs.
pub fn limpar(texto: &str) -> String {
    let mut s = texto.to_string();
    // --accessToken <valor> e "accessToken": "<valor>"
    for marca in ["--accessToken ", "accessToken=", "\"accessToken\":\"", "\"accessToken\": \""] {
        let mut saida = String::with_capacity(s.len());
        let mut resto = s.as_str();
        while let Some(i) = resto.find(marca) {
            saida.push_str(&resto[..i + marca.len()]);
            resto = &resto[i + marca.len()..];
            let fim = resto.find(|c: char| c.is_whitespace() || c == '"' || c == ',').unwrap_or(resto.len());
            saida.push_str("<escondido>");
            resto = &resto[fim..];
        }
        saida.push_str(resto);
        s = saida;
    }
    if let Some(casa) = dirs::home_dir() {
        let casa = casa.display().to_string();
        if casa.len() > 3 {
            s = s.replace(&casa, "~");
            s = s.replace(&casa.replace('\\', "/"), "~");
        }
    }
    esconder_ips(&s)
}

/// IPv4 viram `x.x.x.x` (o endereço de servidores e da própria rede não vai para fora).
fn esconder_ips(s: &str) -> String {
    let b = s.as_bytes();
    let mut saida = String::with_capacity(s.len());
    let mut i = 0;
    let mut copiado = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.')) {
            // Tenta ler 4 números de 1–3 dígitos separados por ponto.
            let mut j = i;
            let mut grupos = 0;
            loop {
                let ini = j;
                while j < b.len() && b[j].is_ascii_digit() && j - ini < 4 {
                    j += 1;
                }
                let n = j - ini;
                if n == 0 || n > 3 {
                    break;
                }
                grupos += 1;
                if grupos == 4 || j >= b.len() || b[j] != b'.' {
                    break;
                }
                j += 1;
            }
            let termina_bem = j >= b.len() || !(b[j].is_ascii_alphanumeric() || (b[j] == b'.' && j + 1 < b.len() && b[j + 1].is_ascii_digit()));
            if grupos == 4 && termina_bem {
                saida.push_str(&s[copiado..i]);
                saida.push_str("x.x.x.x");
                copiado = j;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    saida.push_str(&s[copiado..]);
    saida
}

#[derive(Deserialize)]
struct RespostaMclogs {
    success: bool,
    url: Option<String>,
    error: Option<String>,
}

/// Publica o log no mclo.gs e devolve o link. O texto já sai limpo de [`ler`]; limpa de novo
/// para o caso de vir de outro lugar (o log ao vivo da tela).
pub async fn publicar(http: &reqwest::Client, texto: &str) -> Resultado<String> {
    let conteudo = limpar(&fim(texto, MAX_ENVIO));
    let r: RespostaMclogs = http
        .post(URL_MCLOGS)
        .form(&[("content", conteudo.as_str())])
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|fonte| Erro::Rede { url: URL_MCLOGS.into(), fonte })?
        .json()
        .await
        .map_err(|fonte| Erro::Rede { url: URL_MCLOGS.into(), fonte })?;
    match (r.success, r.url) {
        (true, Some(u)) if u.starts_with("https://") => Ok(u),
        _ => Err(Erro::Validacao(format!("o mclo.gs recusou o log: {}", r.error.unwrap_or_default()))),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tira_token_pasta_e_ip() {
        let casa = dirs::home_dir().unwrap().display().to_string();
        let t = format!("java --accessToken eyJabc.def --uuid 1\n{casa}/.local/x\nConnecting to 192.168.0.10, 25565\nversão 1.8.9 e 26.3.1.2.3");
        let l = limpar(&t);
        assert!(l.contains("--accessToken <escondido> --uuid 1"), "{l}");
        assert!(l.contains("~/.local/x"));
        assert!(l.contains("Connecting to x.x.x.x, 25565"), "{l}");
        assert!(l.contains("versão 1.8.9 e 26.3.1.2.3"), "{l}");
        assert!(!l.contains("eyJ"));
    }

    #[test]
    fn so_le_logs_e_crashes() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        let raiz = p.instancia("teste");
        std::fs::create_dir_all(raiz.join("logs")).unwrap();
        std::fs::create_dir_all(raiz.join("crash-reports")).unwrap();
        std::fs::write(raiz.join("logs/latest.log"), "[12:00:00] [Client thread/INFO]: oi").unwrap();
        std::fs::write(raiz.join("crash-reports/crash-1.txt"), "---- Minecraft Crash Report ----").unwrap();
        std::fs::write(raiz.join("options.txt"), "segredo").unwrap();
        let l = listar(&p, "teste");
        assert_eq!(l.iter().map(|a| a.caminho.as_str()).collect::<Vec<_>>(), ["logs/latest.log", "crash-reports/crash-1.txt"]);
        assert!(ler(&p, "teste", "logs/latest.log").unwrap().contains("oi"));
        assert!(ler(&p, "teste", "../options.txt").is_err());
        assert!(ler(&p, "teste", "logs/../options.txt").is_err());
        assert!(ler(&p, "teste", "options.txt").is_err());
    }

    #[test]
    fn le_log_compactado_e_corta_o_inicio() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        let logs = p.instancia("t").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(b"linha 1\nlinha 2\n").unwrap();
        std::fs::write(logs.join("2026-12-10-1.log.gz"), gz.finish().unwrap()).unwrap();
        assert_eq!(ler(&p, "t", "logs/2026-12-10-1.log.gz").unwrap(), "linha 1\nlinha 2\n");
        let grande = "x".repeat(50) + "\n" + &"y".repeat(10);
        assert!(fim(&grande, 20).ends_with("yyyyyyyyyy") && fim(&grande, 20).starts_with("[… início"));
    }
}
