//! Loaders de mods: Fabric, Quilt, Forge (do 1.7.10 à mais nova) e NeoForge.
//!
//! Todos geram um perfil em `versions/<id>/<id>.json` com `inheritsFrom` apontando para a versão
//! vanilla; [`crate::iniciar::carregar_versao`] junta os dois na hora de iniciar. Forge 1.12.2+ e
//! NeoForge usam o instalador novo ([`crate::instalador_forge`]); o Forge antigo (1.7.10–1.12.1)
//! foi portado de `forge.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel e colaboradores).

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use futures::StreamExt;
use serde::Deserialize;

use crate::download::{self, Tarefa};
use crate::instalador_forge;
use crate::meta::versao::MavenCoord;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
}

impl Loader {
    /// Nome em minúsculas, como no JSON das instâncias e no relatório de crash.
    pub fn nome(self) -> &'static str {
        match self {
            Loader::Fabric => "fabric",
            Loader::Forge => "forge",
            Loader::NeoForge => "neoforge",
            Loader::Quilt => "quilt",
            Loader::Vanilla => "vanilla",
        }
    }

    pub fn de_texto(nome: &str) -> Option<Self> {
        [Loader::Vanilla, Loader::Fabric, Loader::Forge, Loader::NeoForge, Loader::Quilt].into_iter().find(|l| l.nome() == nome)
    }
}

/// Loader com a versão dele fixada (a que o modpack pede). Sem versão, vale a recomendada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    pub loader: Loader,
    pub versao: Option<String>,
}

impl Pedido {
    pub fn nome(&self) -> &'static str {
        self.loader.nome()
    }
}

impl From<&Pedido> for Pedido {
    fn from(p: &Pedido) -> Self {
        p.clone()
    }
}

impl From<Loader> for Pedido {
    fn from(loader: Loader) -> Self {
        Pedido { loader, versao: None }
    }
}

impl Loader {
    /// Este loader na versão `versao` (ou na recomendada, com `None`).
    pub fn fixado(self, versao: Option<String>) -> Pedido {
        Pedido { loader: self, versao }
    }
}

/// Instala o loader (se preciso) e devolve o id da versão a iniciar. A versão fixada no
/// [`Pedido`] vale sobre a recomendada para a versão do jogo.
pub async fn garantir(http: &reqwest::Client, pastas: &Pastas, loader: impl Into<Pedido>, jogo: &str) -> Resultado<String> {
    let Pedido { loader, versao } = loader.into();
    let pedida = versao.as_deref();
    if !versao_segura(jogo) || pedida.is_some_and(|v| !versao_segura(v)) {
        return Err(Erro::Validacao(format!("versão inválida: {jogo}")));
    }
    match loader {
        Loader::Vanilla => Ok(jogo.to_string()),
        Loader::Fabric => perfil_meta(http, pastas, &FABRIC, jogo, pedida).await,
        Loader::Quilt => perfil_meta(http, pastas, &QUILT, jogo, pedida).await,
        Loader::Forge => forge(http, pastas, jogo, pedida).await,
        Loader::NeoForge => neoforge(http, pastas, jogo, pedida).await,
    }
}

fn versao_segura(v: &str) -> bool {
    crate::texto::texto_seguro(v)
}

fn ja_instalado(pastas: &Pastas, id: &str) -> bool {
    pastas.versao_json(id).is_file()
}

/// Compara versões pelos números (`1.21.11` > `1.21.9`, `26.1` > `1.21`); sem sufixo (`-beta`)
/// ganha da mesma versão com sufixo.
pub(crate) fn comparar_versoes(a: &str, b: &str) -> Ordering {
    fn numeros(s: &str) -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect()
    }
    let partes = |v: &str| {
        let (base, resto) = v.split_once(['-', '+']).unwrap_or((v, ""));
        (numeros(base), resto.is_empty(), numeros(resto))
    };
    partes(a).cmp(&partes(b))
}

/// Algum perfil já instalado deste loader para esta versão (para jogar sem internet): o mais novo
/// cujo id passa em `deste_loader` e que herda de `jogo`.
fn instalado_offline(pastas: &Pastas, jogo: &str, deste_loader: impl Fn(&str) -> bool) -> Option<String> {
    let herda = |id: &str| {
        crate::arquivos::ler_json::<serde_json::Value>(&pastas.versao_json(id)).is_some_and(|v| v.get("inheritsFrom").and_then(|x| x.as_str()) == Some(jogo))
    };
    std::fs::read_dir(pastas.raiz.join("versions"))
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| deste_loader(n) && herda(n))
        .max_by(|a, b| comparar_versoes(a, b))
}

// --- Fabric e Quilt -------------------------------------------------------------------

/// Meta no formato do Fabric (o Quilt usa o mesmo).
struct Meta {
    url: &'static str,
    prefixo: &'static str,
    nome: &'static str,
}

const FABRIC: Meta = Meta { url: "https://meta.fabricmc.net/v2/versions", prefixo: "fabric-loader-", nome: "Fabric" };
const QUILT: Meta = Meta { url: "https://meta.quiltmc.org/v3/versions", prefixo: "quilt-loader-", nome: "Quilt" };

#[derive(Debug, Deserialize)]
pub(crate) struct ItemMeta {
    loader: LoaderMeta,
}

#[derive(Debug, Deserialize)]
struct LoaderMeta {
    version: String,
    /// O Quilt não diz; lá vale "sem `-beta`".
    stable: Option<bool>,
}

/// A versão estável mais nova do loader (ou a mais nova, se não houver estável).
pub(crate) fn escolher_loader(lista: &[ItemMeta]) -> Option<String> {
    let estavel = |l: &&LoaderMeta| l.stable.unwrap_or(!l.version.contains('-'));
    let mais_nova = |a: &&LoaderMeta, b: &&LoaderMeta| comparar_versoes(&a.version, &b.version);
    let todos = || lista.iter().map(|i| &i.loader);
    todos().filter(estavel).max_by(mais_nova).or_else(|| todos().max_by(mais_nova)).map(|l| l.version.clone()).filter(|v| versao_segura(v))
}

async fn versao_meta(http: &reqwest::Client, meta: &Meta, jogo: &str) -> Resultado<String> {
    let lista: Vec<ItemMeta> = crate::net::json(http, &format!("{}/loader/{jogo}", meta.url)).await?;
    escolher_loader(&lista).ok_or_else(|| Erro::Validacao(format!("o {} ainda não tem loader para a {jogo}", meta.nome)))
}

async fn perfil_meta(http: &reqwest::Client, pastas: &Pastas, meta: &Meta, jogo: &str, pedida: Option<&str>) -> Resultado<String> {
    let loader = match pedida {
        Some(v) => v.to_string(),
        None => match versao_meta(http, meta, jogo).await {
            Ok(v) => v,
            Err(e) => return instalado_offline(pastas, jogo, |id| id.starts_with(meta.prefixo)).ok_or(e),
        },
    };
    let id = format!("{}{loader}-{jogo}", meta.prefixo);
    if ja_instalado(pastas, &id) {
        return Ok(id);
    }
    let url = format!("{}/loader/{jogo}/{loader}/profile/json", meta.url);
    let perfil: serde_json::Value = crate::net::json(http, &url).await?;
    if perfil.get("id").and_then(|v| v.as_str()) != Some(id.as_str()) || perfil.get("inheritsFrom").and_then(|v| v.as_str()) != Some(jogo) {
        return Err(Erro::Validacao(format!("o perfil do {} não corresponde à versão pedida", meta.nome)));
    }
    gravar_json(&pastas.versao_json(&id), &perfil)?;
    Ok(id)
}

#[derive(Deserialize)]
struct JogoMeta {
    version: String,
    stable: bool,
}

/// Versões do jogo (lançamentos) que o Fabric ou o Quilt suportam, mais novas primeiro.
pub async fn jogos_meta(http: &reqwest::Client, loader: Loader) -> Resultado<Vec<String>> {
    let meta = if loader == Loader::Quilt { &QUILT } else { &FABRIC };
    let l: Vec<JogoMeta> = crate::net::json(http, &format!("{}/game", meta.url)).await?;
    Ok(l.into_iter().filter(|v| v.stable).map(|v| v.version).collect())
}

fn gravar_json(caminho: &Path, valor: &serde_json::Value) -> Resultado<()> {
    crate::arquivos::criar_pai(caminho)?;
    let texto = serde_json::to_vec_pretty(valor).map_err(|fonte| Erro::Json { url: caminho.display().to_string(), fonte })?;
    std::fs::write(caminho, texto).map_err(|e| Erro::io(caminho, e))
}

/// Versão do loader que o Ligeirinho instalaria agora (para exportar `.mrpack`), no formato do
/// `.mrpack` (`47.3.0` no Forge, `21.1.77` no NeoForge).
pub async fn versao_recomendada(http: &reqwest::Client, loader: Loader, jogo: &str) -> Resultado<Option<String>> {
    Ok(match loader {
        Loader::Vanilla => None,
        Loader::Fabric => Some(versao_meta(http, &FABRIC, jogo).await?),
        Loader::Quilt => Some(versao_meta(http, &QUILT, jogo).await?),
        Loader::Forge => {
            let promos: Promocoes = crate::net::json(http, FORGE_PROMOCOES).await?;
            promo_forge(&promos, jogo).map(str::to_string)
        }
        Loader::NeoForge => {
            let v = versao_neoforge(http, jogo).await?;
            Some(v.strip_prefix(&format!("{jogo}-")).unwrap_or(&v).to_string())
        }
    })
}

// --- Forge ----------------------------------------------------------------------------

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/";
const MOJANG_LIBS: &str = "https://libraries.minecraft.net/";
const FORGE_PROMOCOES: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_METADATA: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
/// Antes disso o instalador do Forge não gera perfil com `inheritsFrom`.
const FORGE_MAIS_ANTIGO: &str = "1.7.10";

#[derive(Debug, Deserialize)]
pub(crate) struct Promocoes {
    promos: std::collections::HashMap<String, String>,
}

/// Versão curta do Forge (`47.3.0`) recomendada para o jogo, ou a mais nova.
fn promo_forge<'a>(promos: &'a Promocoes, jogo: &str) -> Option<&'a str> {
    promos.promos.get(&format!("{jogo}-recommended")).or_else(|| promos.promos.get(&format!("{jogo}-latest"))).map(String::as_str)
}

/// Versões do jogo que têm Forge instalável, mais novas primeiro.
pub(crate) fn jogos_do_forge(promos: &Promocoes) -> Vec<String> {
    let mut jogos: Vec<String> = promos
        .promos
        .keys()
        .filter_map(|k| k.strip_suffix("-latest").or_else(|| k.strip_suffix("-recommended")))
        .filter(|j| versao_segura(j) && comparar_versoes(j, FORGE_MAIS_ANTIGO) != Ordering::Less)
        .map(str::to_string)
        .collect();
    jogos.sort_by(|a, b| comparar_versoes(b, a));
    jogos.dedup();
    jogos
}

pub async fn jogos_forge(http: &reqwest::Client) -> Resultado<Vec<String>> {
    let promos: Promocoes = crate::net::json(http, FORGE_PROMOCOES).await?;
    Ok(jogos_do_forge(&promos))
}

/// `<version>` do `maven-metadata.xml`.
pub(crate) fn versoes_do_xml(xml: &str) -> Vec<String> {
    xml.split("<version>").skip(1).filter_map(|s| s.split("</version>").next()).map(|v| v.trim().to_string()).filter(|v| versao_segura(v)).collect()
}

async fn texto(http: &reqwest::Client, url: &str) -> Resultado<String> {
    let erro = |fonte| Erro::Rede { url: url.into(), fonte };
    http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(erro)?.text().await.map_err(erro)
}

/// Versão completa do Forge (`1.8.9-11.15.1.2318-1.8.9`, `1.20.1-47.3.0`): a pedida ou a recomendada.
async fn versao_forge(http: &reqwest::Client, jogo: &str, pedida: Option<&str>) -> Resultado<String> {
    let curta = match pedida {
        Some(v) => v.strip_prefix(&format!("{jogo}-")).unwrap_or(v).to_string(),
        None => {
            let promos: Promocoes = crate::net::json(http, FORGE_PROMOCOES).await?;
            promo_forge(&promos, jogo).ok_or_else(|| Erro::Validacao(format!("não há Forge para a {jogo}")))?.to_string()
        }
    };
    let base = format!("{jogo}-{curta}");
    versoes_do_xml(&texto(http, FORGE_METADATA).await?)
        .into_iter()
        .find(|v| *v == base || v.starts_with(&format!("{base}-")))
        .ok_or_else(|| Erro::Validacao(format!("versão do Forge {base} não encontrada")))
}

/// Perfil do Forge: começa com a versão do jogo e tem `-forge` (o antigo e o novo).
fn eh_forge(id: &str, jogo: &str) -> bool {
    id.starts_with(jogo) && id.contains("-forge")
}

async fn forge(http: &reqwest::Client, pastas: &Pastas, jogo: &str, pedida: Option<&str>) -> Resultado<String> {
    // Versão fixa já instalada: nem precisa de internet.
    if let Some(v) = pedida {
        let id = format!("{jogo}-forge-{}", v.strip_prefix(&format!("{jogo}-")).unwrap_or(v));
        if instalador_forge::pronto(pastas, &id) {
            return Ok(id);
        }
    }
    let completa = match versao_forge(http, jogo, pedida).await {
        Ok(v) => v,
        Err(e) => return instalado_offline(pastas, jogo, |id| eh_forge(id, jogo)).ok_or(e),
    };
    let url = format!("{FORGE_MAVEN}net/minecraftforge/forge/{completa}/forge-{completa}-installer.jar");
    let instalador = baixar_instalador(http, pastas, &url, &format!("forge-{completa}-installer.jar")).await?;
    match tipo_do_instalador(&instalador).await? {
        TipoInstalador::Novo => instalador_forge::instalar(http, pastas, &instalador, jogo, None).await,
        TipoInstalador::Antigo => forge_antigo(http, pastas, &instalador, jogo).await,
    }
}

async fn forge_antigo(http: &reqwest::Client, pastas: &Pastas, instalador: &Path, jogo: &str) -> Resultado<String> {
    let (instalacao, info, id) = abrir_instalador(instalador, jogo).await?;
    let rel_universal = extrair_universal(pastas, instalador, &instalacao).await?;
    baixar_libs_antigas(http, pastas, &info, &rel_universal).await?;
    gravar_json(&pastas.versao_json(&id), &perfil_corrigido(info))?;
    Ok(id)
}

/// Baixa o instalador para `instaladores/<nome>` (fica guardado: o próximo JOGAR não baixa de novo).
async fn baixar_instalador(http: &reqwest::Client, pastas: &Pastas, url: &str, nome: &str) -> Resultado<PathBuf> {
    let instalador = pastas.raiz.join("instaladores").join(nome);
    download::baixar_todos(http, vec![Tarefa { url: url.to_string(), caminho: instalador.clone(), sha1: None, tamanho: None }], None).await?;
    Ok(instalador)
}

enum TipoInstalador {
    /// `install` + `versionInfo` (até a 1.12.1).
    Antigo,
    /// `install_profile.json` com `processors` e um `version.json` à parte.
    Novo,
}

/// Olha o formato do instalador. Instalador estragado é apagado (o próximo JOGAR baixa de novo).
async fn tipo_do_instalador(instalador: &Path) -> Resultado<TipoInstalador> {
    let inst = instalador.to_path_buf();
    let r = tokio::task::spawn_blocking(move || {
        let mut zip = crate::arquivos::abrir_zip(&inst, |e| format!("instalador corrompido: {e}"))?;
        let p: PerfilInstalador = crate::arquivos::json_no_zip(&mut zip, "install_profile.json", &inst, "instalador sem install_profile.json")?;
        Ok(if p.install.is_some() && p.version_info.is_some() { TipoInstalador::Antigo } else { TipoInstalador::Novo })
    })
    .await
    .map_err(|e| Erro::Validacao(e.to_string()))?;
    if r.is_err() {
        let _ = std::fs::remove_file(instalador);
    }
    r
}

// --- NeoForge -------------------------------------------------------------------------

const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/";
/// Na 1.20.1 o NeoForge ainda saía como `net.neoforged:forge` (`1.20.1-47.1.106`).
const NEOFORGE_1201: &str = "1.20.1";

/// Versão do jogo de uma versão do NeoForge: `21.1.77` → `1.21.1`, `21.0.5-beta` → `1.21`,
/// `26.1.0.3-beta` → `26.1`, `26.1.1.2` → `26.1.1`. Alfas e snapshots ficam de fora.
pub(crate) fn jogo_do_neoforge(v: &str) -> Option<String> {
    let (base, sufixo) = v.split_once('-').unwrap_or((v, ""));
    if !(sufixo.is_empty() || sufixo == "beta") {
        return None;
    }
    let n: Vec<u32> = base.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match n.as_slice() {
        [a, b, _] if *a < 26 => Some(if *b == 0 { format!("1.{a}") } else { format!("1.{a}.{b}") }),
        [a, b, c, _] if *a >= 26 => Some(if *c == 0 { format!("{a}.{b}") } else { format!("{a}.{b}.{c}") }),
        _ => None,
    }
}

/// A versão do NeoForge para o jogo: a estável mais nova, ou a beta mais nova se não houver estável.
pub(crate) fn escolher_neoforge(versoes: &[String], jogo: &str) -> Option<String> {
    if jogo == NEOFORGE_1201 {
        let prefixo = format!("{jogo}-");
        return versoes.iter().filter(|v| v.strip_prefix(&prefixo).is_some_and(|r| !r.contains('-'))).max_by(|a, b| comparar_versoes(&a[prefixo.len()..], &b[prefixo.len()..])).cloned();
    }
    versoes.iter().filter(|v| jogo_do_neoforge(v).as_deref() == Some(jogo)).max_by(|a, b| comparar_versoes(a, b)).cloned()
}

/// Versões do jogo com NeoForge, mais novas primeiro (a 1.20.1 vem do artefato antigo).
pub(crate) fn jogos_do_neoforge(versoes: &[String]) -> Vec<String> {
    let mut jogos: Vec<String> = versoes.iter().filter_map(|v| jogo_do_neoforge(v)).collect();
    jogos.push(NEOFORGE_1201.into());
    jogos.sort_by(|a, b| comparar_versoes(b, a));
    jogos.dedup();
    jogos
}

fn artefato_neoforge(jogo: &str) -> &'static str {
    if jogo == NEOFORGE_1201 { "forge" } else { "neoforge" }
}

async fn versoes_neoforge(http: &reqwest::Client, artefato: &str) -> Resultado<Vec<String>> {
    Ok(versoes_do_xml(&texto(http, &format!("{NEOFORGE_MAVEN}{artefato}/maven-metadata.xml")).await?))
}

pub async fn jogos_neoforge(http: &reqwest::Client) -> Resultado<Vec<String>> {
    Ok(jogos_do_neoforge(&versoes_neoforge(http, "neoforge").await?))
}

/// Versão completa do NeoForge recomendada para o jogo (na 1.20.1, `1.20.1-47.1.106`).
async fn versao_neoforge(http: &reqwest::Client, jogo: &str) -> Resultado<String> {
    let versoes = versoes_neoforge(http, artefato_neoforge(jogo)).await?;
    escolher_neoforge(&versoes, jogo).ok_or_else(|| Erro::Validacao(format!("não há NeoForge para a {jogo}")))
}

/// Id do perfil: `neoforge-21.1.77`. Na 1.20.1 o instalador usa o id do Forge
/// (`1.20.1-forge-47.1.106`); aqui ele vira `neoforge-1.20.1-47.1.106` para não misturar os dois.
fn id_neoforge(completa: &str) -> String {
    format!("neoforge-{completa}")
}

async fn neoforge(http: &reqwest::Client, pastas: &Pastas, jogo: &str, pedida: Option<&str>) -> Resultado<String> {
    let artefato = artefato_neoforge(jogo);
    let completa = match pedida {
        Some(v) if artefato == "forge" && !v.starts_with(&format!("{jogo}-")) => Some(format!("{jogo}-{v}")),
        Some(v) => Some(v.to_string()),
        None => None,
    };
    if let Some(c) = &completa
        && instalador_forge::pronto(pastas, &id_neoforge(c))
    {
        return Ok(id_neoforge(c));
    }
    let completa = match completa {
        Some(c) => c,
        None => match versao_neoforge(http, jogo).await {
            Ok(v) => v,
            Err(e) => return instalado_offline(pastas, jogo, |id| id.starts_with("neoforge-")).ok_or(e),
        },
    };
    let url = format!("{NEOFORGE_MAVEN}{artefato}/{completa}/{artefato}-{completa}-installer.jar");
    let instalador = baixar_instalador(http, pastas, &url, &format!("neoforge-{completa}-installer.jar")).await?;
    match tipo_do_instalador(&instalador).await? {
        TipoInstalador::Novo => instalador_forge::instalar(http, pastas, &instalador, jogo, Some(id_neoforge(&completa))).await,
        TipoInstalador::Antigo => Err(Erro::Validacao("instalador do NeoForge num formato desconhecido".into())),
    }
}

// --- Forge antigo (instalador com `install` + `versionInfo`) -------------------------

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
        _ => Err(Erro::Validacao("este instalador do Forge não é do formato antigo".into())),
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
    use super::*;

    fn textos(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn compara_versoes_pelos_numeros() {
        assert_eq!(comparar_versoes("1.21.11", "1.21.9"), Ordering::Greater);
        assert_eq!(comparar_versoes("26.1", "1.21.11"), Ordering::Greater);
        assert_eq!(comparar_versoes("1.21", "1.21.1"), Ordering::Less);
        assert_eq!(comparar_versoes("0.27.0", "0.27.0-beta.3"), Ordering::Greater);
        assert_eq!(comparar_versoes("0.27.0-beta.10", "0.27.0-beta.9"), Ordering::Greater);
    }

    #[test]
    fn escolhe_o_loader_estavel_mais_novo() {
        let quilt: Vec<ItemMeta> = serde_json::from_str(r#"[{"loader":{"version":"0.20.0-beta.9"}},{"loader":{"version":"0.24.0"}},{"loader":{"version":"0.29.0-beta.1"}},{"loader":{"version":"0.26.4"}}]"#).unwrap();
        assert_eq!(escolher_loader(&quilt).as_deref(), Some("0.26.4"));
        let fabric: Vec<ItemMeta> = serde_json::from_str(r#"[{"loader":{"version":"0.17.0","stable":false}},{"loader":{"version":"0.16.9","stable":true}}]"#).unwrap();
        assert_eq!(escolher_loader(&fabric).as_deref(), Some("0.16.9"));
        let so_beta: Vec<ItemMeta> = serde_json::from_str(r#"[{"loader":{"version":"0.1.0-beta.1"}},{"loader":{"version":"0.1.0-beta.2"}}]"#).unwrap();
        assert_eq!(escolher_loader(&so_beta).as_deref(), Some("0.1.0-beta.2"));
    }

    #[test]
    fn jogos_e_versao_do_forge() {
        let promos: Promocoes = serde_json::from_str(r#"{"promos":{"1.7.2-latest":"10.12.2.1161","1.7.10-latest":"10.13.4.1614","1.7.10-recommended":"10.13.4.1614","1.20.1-recommended":"47.4.32","1.20.1-latest":"47.4.40","1.21.11-latest":"61.2.6","26.1-latest":"62.0.1"}}"#).unwrap();
        assert_eq!(jogos_do_forge(&promos), ["26.1", "1.21.11", "1.20.1", "1.7.10"]);
        assert_eq!(promo_forge(&promos, "1.20.1"), Some("47.4.32"));
        assert_eq!(promo_forge(&promos, "1.21.11"), Some("61.2.6"));
        assert_eq!(promo_forge(&promos, "1.19"), None);
        let xml = "<metadata><versioning><versions><version>1.8.9-11.15.1.2318-1.8.9</version><version>1.20.1-47.4.32</version></versions></versioning></metadata>";
        assert_eq!(versoes_do_xml(xml), ["1.8.9-11.15.1.2318-1.8.9", "1.20.1-47.4.32"]);
        assert!(eh_forge("1.8.9-forge1.8.9-11.15.1.2318-1.8.9", "1.8.9") && eh_forge("1.20.1-forge-47.4.32", "1.20.1"));
        assert!(!eh_forge("neoforge-21.1.77", "1.21.1"));
    }

    #[test]
    fn versao_do_jogo_de_cada_neoforge() {
        assert_eq!(jogo_do_neoforge("21.1.77").as_deref(), Some("1.21.1"));
        assert_eq!(jogo_do_neoforge("21.0.5-beta").as_deref(), Some("1.21"));
        assert_eq!(jogo_do_neoforge("20.2.3-beta").as_deref(), Some("1.20.2"));
        assert_eq!(jogo_do_neoforge("26.1.0.3-beta").as_deref(), Some("26.1"));
        assert_eq!(jogo_do_neoforge("26.4.1.5-beta").as_deref(), Some("26.4.1"));
        assert_eq!(jogo_do_neoforge("26.1.0.0-alpha.1+snapshot-1"), None);
        assert_eq!(jogo_do_neoforge("0.25w14craftmine"), None);
    }

    #[test]
    fn escolhe_o_neoforge_da_versao() {
        let v = textos(&["21.1.9-beta", "21.1.77", "21.1.268", "21.1.100", "21.4.0-beta", "21.4.1-beta", "26.1.0.1-beta"]);
        assert_eq!(escolher_neoforge(&v, "1.21.1").as_deref(), Some("21.1.268"));
        assert_eq!(escolher_neoforge(&v, "1.21.4").as_deref(), Some("21.4.1-beta"));
        assert_eq!(escolher_neoforge(&v, "1.19.2"), None);
        assert_eq!(jogos_do_neoforge(&v), ["26.1", "1.21.4", "1.21.1", "1.20.1"]);
        let antigo = textos(&["1.20.1-47.1.5", "1.20.1-47.1.106", "1.20.1-47.1.99"]);
        assert_eq!(escolher_neoforge(&antigo, "1.20.1").as_deref(), Some("1.20.1-47.1.106"));
        assert_eq!(id_neoforge("1.20.1-47.1.106"), "neoforge-1.20.1-47.1.106");
    }

    #[test]
    fn acha_o_instalado_para_jogar_offline() {
        let (_dir, p) = Pastas::temporarias();
        for (id, pai) in [("1.20.1-forge-47.2.0", "1.20.1"), ("1.20.1-forge-47.4.32", "1.20.1"), ("1.21.1-forge-52.1.0", "1.21.1"), ("neoforge-21.1.77", "1.21.1")] {
            crate::arquivos::escrever(&p.raiz, &[(&format!("versions/{id}/{id}.json"), format!(r#"{{"id":"{id}","inheritsFrom":"{pai}"}}"#).as_bytes())]);
        }
        assert_eq!(instalado_offline(&p, "1.20.1", |id| eh_forge(id, "1.20.1")).as_deref(), Some("1.20.1-forge-47.4.32"));
        assert_eq!(instalado_offline(&p, "1.21.1", |id| id.starts_with("neoforge-")).as_deref(), Some("neoforge-21.1.77"));
        assert_eq!(instalado_offline(&p, "1.20.1", |id| id.starts_with("neoforge-")), None);
    }

    #[test]
    fn le_o_loader_do_texto() {
        assert_eq!(Loader::de_texto("neoforge"), Some(Loader::NeoForge));
        assert_eq!(Loader::de_texto("quilt").map(Loader::nome), Some("quilt"));
        assert_eq!(Loader::de_texto("rift"), None);
    }

    /// Rede de verdade: instala Forge 1.20.1, Forge 1.21.x, NeoForge 1.21.1, NeoForge 1.20.1 e
    /// Quilt, roda os processors e confere que o perfil fica pronto para o JOGAR. Usa a pasta
    /// `LIGEIRINHO_TESTE_PASTA` (para reaproveitar downloads) ou uma temporária.
    #[tokio::test]
    #[ignore]
    async fn instala_forge_neoforge_e_quilt_de_verdade() {
        let temp = tempfile::tempdir().unwrap();
        let raiz = std::env::var_os("LIGEIRINHO_TESTE_PASTA").map(PathBuf::from).unwrap_or_else(|| temp.path().to_path_buf());
        let p = Pastas::em(raiz);
        let http = crate::net::cliente();
        let ultimo_forge = jogos_forge(&http).await.unwrap().into_iter().find(|j| j.starts_with("1.21.")).unwrap();
        for (loader, jogo) in [(Loader::Forge, "1.20.1"), (Loader::Forge, ultimo_forge.as_str()), (Loader::NeoForge, "1.21.1"), (Loader::NeoForge, "1.20.1"), (Loader::Quilt, "1.21.1")] {
            let inicio = std::time::Instant::now();
            let id = garantir(&http, &p, loader, jogo).await.unwrap_or_else(|e| panic!("{loader:?} {jogo}: {e}"));
            let v = crate::iniciar::carregar_versao(&http, &p, &id).await.unwrap();
            assert!(v.main_class.is_some() && v.asset_index.is_some(), "{id}");
            if loader != Loader::Quilt {
                assert!(instalador_forge::pronto(&p, &id), "{id}");
            }
            // De novo: já instalado, volta na hora.
            let de_novo = std::time::Instant::now();
            assert_eq!(garantir(&http, &p, loader, jogo).await.unwrap(), id);
            println!("{loader:?} {jogo}: {id} em {:.1}s (de novo em {:.1}s)", inicio.elapsed().as_secs_f32(), de_novo.elapsed().as_secs_f32());
        }
    }

    #[test]
    fn corrige_repositorio_antigo() {
        assert_eq!(super::normalizar_repo("http://files.minecraftforge.net/maven/"), "https://maven.minecraftforge.net/");
        assert_eq!(super::normalizar_repo("https://libraries.minecraft.net"), "https://libraries.minecraft.net/");
    }
}
