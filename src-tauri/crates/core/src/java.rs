//! Java da própria Mojang (os mesmos builds do launcher oficial), um por componente
//! (`jre-legacy` = Java 8, `java-runtime-delta` = 21, `java-runtime-epsilon` = 25…).
//!
//! Portado de `java.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel e colaboradores),
//! com o caminho do Java no macOS (`jre.bundle/Contents/Home`) e o fallback para Rosetta.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::download::{self, AoProgredir, Tarefa};
use crate::paths::Pastas;
use crate::{Erro, Resultado};

const URL_TODOS: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Versões sem `javaVersion` no JSON (anteriores à 1.7) usam Java 8.
pub const COMPONENTE_LEGADO: &str = "jre-legacy";

const MARCADOR: &str = ".ligeirinho-runtime";

#[derive(Debug, Deserialize)]
struct Entrada {
    manifest: ArquivoRemoto,
    version: Versao,
}

#[derive(Debug, Deserialize)]
struct Versao {
    name: String,
}

#[derive(Debug, Deserialize)]
struct ArquivoRemoto {
    sha1: String,
    size: u64,
    url: String,
}

#[derive(Debug, Deserialize)]
struct ManifestRuntime {
    files: HashMap<String, ArquivoRuntime>,
}

#[derive(Debug, Deserialize)]
struct ArquivoRuntime {
    #[serde(rename = "type")]
    tipo: String,
    downloads: Option<Downloads>,
    #[serde(default)]
    #[cfg_attr(not(unix), allow(dead_code))]
    executable: bool,
    #[cfg_attr(not(unix), allow(dead_code))]
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Downloads {
    raw: ArquivoRemoto,
}

/// Executável do Java dentro da pasta do runtime.
fn java_em(pasta: &Path) -> PathBuf {
    let mac = pasta.join("jre.bundle").join("Contents").join("Home");
    let base = if mac.is_dir() { mac } else { pasta.to_path_buf() };
    base.join("bin").join(crate::platform::JAVA_BIN)
}

fn caminho_seguro(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && !p.contains(':') && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

fn componente_seguro(c: &str) -> bool {
    !c.is_empty() && c.len() <= 64 && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
}

/// Alvo de link simbólico relativo e dentro do runtime.
#[cfg_attr(not(unix), allow(dead_code))]
fn alvo_link_seguro(link: &str, alvo: &str) -> bool {
    if alvo.is_empty() || alvo.starts_with('/') || alvo.contains('\\') || alvo.contains(':') {
        return false;
    }
    let mut pilha: Vec<&str> = link.split('/').collect();
    pilha.pop();
    for s in alvo.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                if pilha.pop().is_none() {
                    return false;
                }
            }
            s => pilha.push(s),
        }
    }
    !pilha.is_empty()
}

#[cfg(unix)]
fn finalizar_unix(pasta: &Path, m: &ManifestRuntime) -> Resultado<()> {
    use std::os::unix::fs::PermissionsExt;
    for (rel, f) in &m.files {
        let p = pasta.join(rel);
        match (f.tipo.as_str(), f.target.as_deref()) {
            ("file", _) if f.executable => {
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).map_err(|e| Erro::io(&p, e))?;
            }
            ("link", Some(alvo)) if alvo_link_seguro(rel, alvo) => {
                if std::fs::symlink_metadata(&p).is_ok() {
                    continue;
                }
                if let Some(pai) = p.parent() {
                    std::fs::create_dir_all(pai).map_err(|e| Erro::io(pai, e))?;
                }
                std::os::unix::fs::symlink(alvo, &p).map_err(|e| Erro::io(&p, e))?;
            }
            ("link", _) => return Err(Erro::Validacao("manifest do Java com link inválido".into())),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn finalizar_unix(_pasta: &Path, _m: &ManifestRuntime) -> Resultado<()> {
    Ok(())
}

async fn achar_entrada(http: &reqwest::Client, componente: &str) -> Resultado<Entrada> {
    let mut todos: HashMap<String, HashMap<String, Vec<Entrada>>> = crate::net::json(http, URL_TODOS).await?;
    let plataforma = crate::platform::plataforma_java().ok_or_else(|| Erro::Inicio("não há Java da Mojang para este sistema".into()))?;
    let mut tentar = |p: &str| todos.get_mut(p).and_then(|m| m.remove(componente)).and_then(|v| v.into_iter().next());
    // Mac com Apple Silicon: o Java 8 só existe para Intel e roda pelo Rosetta.
    let entrada = tentar(plataforma).or_else(|| if plataforma == "mac-os-arm64" { tentar("mac-os") } else { None });
    entrada.ok_or_else(|| Erro::Inicio(format!("não há Java {componente} da Mojang para {plataforma}")))
}

/// Garante o runtime `componente` instalado e devolve o caminho do executável do Java.
pub async fn garantir(http: &reqwest::Client, pastas: &Pastas, componente: &str, ao_progredir: Option<AoProgredir>) -> Resultado<PathBuf> {
    if !componente_seguro(componente) {
        return Err(Erro::Validacao(format!("componente Java desconhecido: {componente}")));
    }
    let pasta = pastas.runtimes().join(componente);
    let marcador = pasta.join(MARCADOR);
    let instalado = std::fs::read_to_string(&marcador).ok();

    let entrada = match achar_entrada(http, componente).await {
        Ok(e) => e,
        // Sem internet, mas já instalado: segue sem procurar atualização.
        // (Sem o marcador, depois de um "reparar", também segue: a conferência fica para quando a rede voltar.)
        Err(_) if java_em(&pasta).is_file() => return Ok(java_em(&pasta)),
        Err(e) => return Err(e),
    };
    if instalado.as_deref() == Some(entrada.version.name.as_str()) && java_em(&pasta).is_file() {
        return Ok(java_em(&pasta));
    }

    let manifest: ManifestRuntime = crate::net::json(http, &entrada.manifest.url).await?;
    let mut tarefas = Vec::new();
    for (rel, f) in &manifest.files {
        if !caminho_seguro(rel) {
            return Err(Erro::Validacao("manifest do Java com caminho inválido".into()));
        }
        let alvo = pasta.join(rel);
        match (f.tipo.as_str(), &f.downloads) {
            ("directory", _) => std::fs::create_dir_all(&alvo).map_err(|e| Erro::io(&alvo, e))?,
            ("file", Some(d)) => tarefas.push(Tarefa { url: d.raw.url.clone(), caminho: alvo, sha1: Some(d.raw.sha1.clone()), tamanho: Some(d.raw.size) }),
            _ => {}
        }
    }
    // O marcador só é escrito no fim: se cair no meio, a próxima vez continua de onde parou.
    let _ = std::fs::remove_file(&marcador);
    download::baixar_todos(http, tarefas, ao_progredir).await?;
    finalizar_unix(&pasta, &manifest)?;
    std::fs::write(&marcador, &entrada.version.name).map_err(|e| Erro::io(&marcador, e))?;

    let java = java_em(&pasta);
    if !java.is_file() {
        return Err(Erro::Inicio(format!("o Java foi instalado, mas {} não existe", java.display())));
    }
    Ok(java)
}

/// Faz o próximo `garantir` conferir o SHA-1 de cada arquivo do Java e baixar o que estiver
/// estragado (sem o marcador, ele refaz a lista e o download pula os arquivos bons).
pub fn forcar_conferencia(pastas: &Pastas, componente: &str) {
    if componente_seguro(componente) {
        let _ = std::fs::remove_file(pastas.runtimes().join(componente).join(MARCADOR));
    }
}
