//! Loaders de mods: Fabric (versões novas) e Forge antigo (1.7–1.12.2, usado na 1.8.9).
//!
//! Os dois geram um perfil em `versions/<id>/<id>.json` com `inheritsFrom` apontando para a versão
//! vanilla; [`crate::iniciar::carregar_versao`] junta os dois na hora de iniciar.
//! A instalação do Forge antigo foi portada de `forge.rs` do Cubiq Launcher
//! (GPL-3.0-only, © PwiePixel e colaboradores).

use std::path::{Path, PathBuf};

use futures::StreamExt;
use serde::Deserialize;

use crate::download::{self, Tarefa};
use crate::meta::versao::MavenCoord;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    Forge,
}

impl Loader {
    /// Nome em minúsculas, como no JSON das instâncias e no relatório de crash.
    pub fn nome(self) -> &'static str {
        match self {
            Loader::Fabric => "fabric",
            Loader::Forge => "forge",
            Loader::Vanilla => "vanilla",
        }
    }
}

/// Instala o loader (se preciso) e devolve o id da versão a iniciar.
pub async fn garantir(http: &reqwest::Client, pastas: &Pastas, loader: Loader, jogo: &str) -> Resultado<String> {
    match loader {
        Loader::Vanilla => Ok(jogo.to_string()),
        Loader::Fabric => fabric(http, pastas, jogo).await,
        Loader::Forge => forge(http, pastas, jogo).await,
    }
}

fn versao_segura(v: &str) -> bool {
    crate::texto::texto_seguro(v)
}

fn ja_instalado(pastas: &Pastas, id: &str) -> bool {
    pastas.versao_json(id).is_file()
}

/// Algum perfil já instalado deste loader para esta versão (para jogar sem internet).
fn instalado_offline(pastas: &Pastas, prefixo: &str, sufixo: &str) -> Option<String> {
    let mut ids: Vec<String> = std::fs::read_dir(pastas.raiz.join("versions"))
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with(prefixo) && n.ends_with(sufixo) && ja_instalado(pastas, n))
        .collect();
    ids.sort();
    ids.pop()
}

// --- Fabric ---------------------------------------------------------------------------

const FABRIC_META: &str = "https://meta.fabricmc.net/v2/versions/loader";

#[derive(Debug, Deserialize)]
struct FabricItem {
    loader: FabricLoader,
}

#[derive(Debug, Deserialize)]
struct FabricLoader {
    version: String,
    stable: bool,
}

async fn fabric(http: &reqwest::Client, pastas: &Pastas, jogo: &str) -> Resultado<String> {
    if !versao_segura(jogo) {
        return Err(Erro::Validacao(format!("versão inválida: {jogo}")));
    }
    let lista: Vec<FabricItem> = match crate::net::json(http, &format!("{FABRIC_META}/{jogo}")).await {
        Ok(l) => l,
        Err(e) => return instalado_offline(pastas, "fabric-loader-", &format!("-{jogo}")).ok_or(e),
    };
    let loader = lista
        .iter()
        .find(|i| i.loader.stable)
        .or(lista.first())
        .map(|i| i.loader.version.clone())
        .filter(|v| versao_segura(v))
        .ok_or_else(|| Erro::Validacao(format!("o Fabric ainda não tem loader para a {jogo}")))?;
    let id = format!("fabric-loader-{loader}-{jogo}");
    if ja_instalado(pastas, &id) {
        return Ok(id);
    }
    let url = format!("{FABRIC_META}/{jogo}/{loader}/profile/json");
    let perfil: serde_json::Value = crate::net::json(http, &url).await?;
    if perfil.get("id").and_then(|v| v.as_str()) != Some(id.as_str()) || perfil.get("inheritsFrom").and_then(|v| v.as_str()) != Some(jogo) {
        return Err(Erro::Validacao("o perfil do Fabric não corresponde à versão pedida".into()));
    }
    gravar_json(&pastas.versao_json(&id), &perfil)?;
    Ok(id)
}

fn gravar_json(caminho: &Path, valor: &serde_json::Value) -> Resultado<()> {
    crate::arquivos::criar_pai(caminho)?;
    let texto = serde_json::to_vec_pretty(valor).map_err(|fonte| Erro::Json { url: caminho.display().to_string(), fonte })?;
    std::fs::write(caminho, texto).map_err(|e| Erro::io(caminho, e))
}

// --- Forge antigo (instalador com `install` + `versionInfo`) -------------------------

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/";
const MOJANG_LIBS: &str = "https://libraries.minecraft.net/";
const FORGE_PROMOCOES: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_METADATA: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";

#[derive(Debug, Deserialize)]
struct Promocoes {
    promos: std::collections::HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PerfilInstalador {
    install: Option<Instalacao>,
    version_info: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instalacao {
    /// Coordenada Maven onde fica o jar universal.
    path: String,
    /// Nome do jar universal dentro do instalador.
    file_path: String,
    minecraft: String,
}

/// Biblioteca do `versionInfo` antigo: nome, repositório opcional e SHA-1 aceitos.
#[derive(Debug, Deserialize)]
struct LibAntiga {
    name: String,
    url: Option<String>,
    #[serde(default)]
    checksums: Vec<String>,
}

/// Perfis antigos apontam para `files.minecraftforge.net/maven`, que hoje só redireciona.
fn normalizar_repo(url: &str) -> String {
    let https = url.replacen("http://", "https://", 1);
    let base = if https.starts_with("https://files.minecraftforge.net/maven") { FORGE_MAVEN.to_string() } else { https };
    if base.ends_with('/') { base } else { format!("{base}/") }
}

/// Versão completa do Forge (`1.8.9-11.15.1.2318-1.8.9`) a partir da recomendada.
async fn versao_forge(http: &reqwest::Client, jogo: &str) -> Resultado<String> {
    let promos: Promocoes = crate::net::json(http, FORGE_PROMOCOES).await?;
    let curta = promos
        .promos
        .get(&format!("{jogo}-recommended"))
        .or_else(|| promos.promos.get(&format!("{jogo}-latest")))
        .ok_or_else(|| Erro::Validacao(format!("não há Forge para a {jogo}")))?;
    let xml = http.get(FORGE_METADATA).send().await.and_then(|r| r.error_for_status()).map_err(|fonte| Erro::Rede { url: FORGE_METADATA.into(), fonte })?;
    let xml = xml.text().await.map_err(|fonte| Erro::Rede { url: FORGE_METADATA.into(), fonte })?;
    let base = format!("{jogo}-{curta}");
    xml.split("<version>")
        .filter_map(|s| s.split("</version>").next())
        .find(|v| *v == base || v.starts_with(&format!("{base}-")))
        .map(str::to_string)
        .filter(|v| versao_segura(v))
        .ok_or_else(|| Erro::Validacao(format!("versão do Forge {base} não encontrada")))
}

async fn forge(http: &reqwest::Client, pastas: &Pastas, jogo: &str) -> Resultado<String> {
    let completa = match versao_forge(http, jogo).await {
        Ok(v) => v,
        Err(e) => return instalado_offline(pastas, &format!("{jogo}-forge"), "").ok_or(e),
    };
    let instalador = baixar_instalador(http, pastas, &completa).await?;
    let (instalacao, info, id) = abrir_instalador(&instalador, jogo).await?;
    let rel_universal = extrair_universal(pastas, &instalador, &instalacao).await?;
    baixar_libs_antigas(http, pastas, &info, &rel_universal).await?;
    gravar_json(&pastas.versao_json(&id), &perfil_corrigido(info))?;
    Ok(id)
}

async fn baixar_instalador(http: &reqwest::Client, pastas: &Pastas, completa: &str) -> Resultado<PathBuf> {
    let instalador = pastas.raiz.join("instaladores").join(format!("forge-{completa}-installer.jar"));
    download::baixar_todos(
        http,
        vec![Tarefa {
            url: format!("{FORGE_MAVEN}net/minecraftforge/forge/{completa}/forge-{completa}-installer.jar"),
            caminho: instalador.clone(),
            sha1: None,
            tamanho: None,
        }],
        None,
    )
    .await?;
    Ok(instalador)
}

/// Lê o instalador e confere que é desta versão e do formato antigo. Devolve também o id do perfil.
async fn abrir_instalador(instalador: &Path, jogo: &str) -> Resultado<(Instalacao, serde_json::Value, String)> {
    let inst = instalador.to_path_buf();
    let (instalacao, info) = tokio::task::spawn_blocking(move || ler_instalador(&inst)).await.map_err(|e| Erro::Validacao(e.to_string()))??;
    if instalacao.minecraft != jogo {
        return Err(Erro::Validacao("o instalador do Forge não é desta versão do jogo".into()));
    }
    let id = info.get("id").and_then(|v| v.as_str()).filter(|v| versao_segura(v)).map(str::to_string).ok_or_else(|| Erro::Validacao("perfil do Forge sem id".into()))?;
    if info.get("inheritsFrom").and_then(|v| v.as_str()) != Some(jogo) {
        return Err(Erro::Validacao("este Forge é antigo demais (precisa de inheritsFrom)".into()));
    }
    Ok((instalacao, info, id))
}

/// O jar universal vem dentro do instalador e vai para o caminho Maven dele. Devolve esse caminho.
async fn extrair_universal(pastas: &Pastas, instalador: &Path, instalacao: &Instalacao) -> Resultado<String> {
    let rel_universal = MavenCoord::parse(&instalacao.path)?.path();
    let destino_universal = pastas.libraries().join(&rel_universal);
    if !destino_universal.is_file() {
        let (inst, nome, dest) = (instalador.to_path_buf(), instalacao.file_path.clone(), destino_universal);
        tokio::task::spawn_blocking(move || extrair_entrada(&inst, &nome, &dest)).await.map_err(|e| Erro::Validacao(e.to_string()))??;
    }
    Ok(rel_universal)
}

/// Biblioteca que falta: endereços a tentar, onde fica e os SHA-1 aceitos.
type LibPendente = (Vec<String>, PathBuf, Vec<String>);

/// Bibliotecas: cada uma tenta o repositório indicado e depois os dois de sempre.
async fn baixar_libs_antigas(http: &reqwest::Client, pastas: &Pastas, info: &serde_json::Value, rel_universal: &str) -> Resultado<()> {
    let libs: Vec<LibAntiga> = serde_json::from_value(info.get("libraries").cloned().unwrap_or_default()).map_err(|fonte| Erro::Json { url: "versionInfo".into(), fonte })?;
    let pendentes: Vec<LibPendente> = libs.iter().filter_map(|l| lib_pendente(pastas, l, rel_universal)).collect();
    let trabalhos: Vec<_> = pendentes.iter().map(|(urls, caminho, sums)| baixar_lib(http, urls, caminho, sums)).collect();
    let resultados: Vec<Resultado<()>> = futures::stream::iter(trabalhos).buffer_unordered(8).collect().await;
    resultados.into_iter().collect::<Resultado<Vec<_>>>()?;
    Ok(())
}

fn lib_pendente(pastas: &Pastas, l: &LibAntiga, rel_universal: &str) -> Option<LibPendente> {
    let rel = MavenCoord::parse(&l.name).ok()?.path();
    let caminho = pastas.libraries().join(&rel);
    if rel == rel_universal || caminho.is_file() {
        return None;
    }
    let urls = repositorios(l).into_iter().map(|b| format!("{b}{rel}")).collect();
    Some((urls, caminho, l.checksums.clone()))
}

/// O repositório da biblioteca (se houver) e depois os dois de sempre, sem repetir.
fn repositorios(l: &LibAntiga) -> Vec<String> {
    let mut bases = Vec::new();
    if let Some(u) = l.url.as_deref().filter(|u| !u.is_empty()) {
        bases.push(normalizar_repo(u));
    }
    for b in [MOJANG_LIBS, FORGE_MAVEN] {
        if !bases.iter().any(|x| x == b) {
            bases.push(b.to_string());
        }
    }
    bases
}

/// Tenta cada endereço até um baixar com o SHA-1 aceito (quando a lista não é vazia).
async fn baixar_lib(http: &reqwest::Client, urls: &[String], caminho: &Path, sums: &[String]) -> Resultado<()> {
    let mut ultimo = Err(Erro::Validacao("biblioteca sem endereço".into()));
    for url in urls {
        ultimo = download::baixar_todos(http, vec![Tarefa { url: url.clone(), caminho: caminho.to_path_buf(), sha1: None, tamanho: None }], None).await;
        if ultimo.is_ok() {
            let ok = sums.is_empty() || download::sha1_arquivo(caminho).is_ok_and(|h| sums.iter().any(|s| s.eq_ignore_ascii_case(&h)));
            if ok {
                return Ok(());
            }
            let _ = std::fs::remove_file(caminho);
            ultimo = Err(Erro::HashDiferente { caminho: caminho.to_path_buf() });
        }
    }
    ultimo
}

/// Perfil com repositórios corrigidos (no início do jogo os arquivos já existem e não são baixados de novo).
fn perfil_corrigido(mut perfil: serde_json::Value) -> serde_json::Value {
    if let Some(lista) = perfil.get_mut("libraries").and_then(|v| v.as_array_mut()) {
        for l in lista {
            if let Some(u) = l.get("url").and_then(|v| v.as_str()).map(normalizar_repo) {
                l["url"] = serde_json::Value::String(u);
            }
        }
    }
    perfil
}

fn ler_instalador(jar: &Path) -> Resultado<(Instalacao, serde_json::Value)> {
    let mut zip = crate::arquivos::abrir_zip(jar, |e| format!("instalador do Forge corrompido: {e}"))?;
    let p: PerfilInstalador = crate::arquivos::json_no_zip(&mut zip, "install_profile.json", jar, "instalador do Forge sem install_profile.json")?;
    match (p.install, p.version_info) {
        (Some(i), Some(v)) => Ok((i, v)),
        _ => Err(Erro::Validacao("este instalador do Forge é do formato novo (1.13+), ainda não suportado".into())),
    }
}

fn extrair_entrada(jar: &Path, nome: &str, destino: &Path) -> Resultado<()> {
    if nome.contains('/') || nome.contains('\\') || nome.contains("..") {
        return Err(Erro::Validacao("nome de arquivo inválido no instalador".into()));
    }
    let mut zip = crate::arquivos::abrir_zip(jar, |e| e.to_string())?;
    let mut entrada = zip.by_name(nome).map_err(|_| Erro::Validacao(format!("{nome} não está no instalador")))?;
    crate::arquivos::criar_pai(destino)?;
    crate::arquivos::gravar_atomico(&destino.with_extension("extraindo"), destino, |t| {
        std::io::copy(&mut entrada, &mut std::fs::File::create(t)?).map(|_| ())
    })
}

#[cfg(test)]
mod testes {
    #[test]
    fn corrige_repositorio_antigo() {
        assert_eq!(super::normalizar_repo("http://files.minecraftforge.net/maven/"), "https://maven.minecraftforge.net/");
        assert_eq!(super::normalizar_repo("https://libraries.minecraft.net"), "https://libraries.minecraft.net/");
    }
}
