//! Java da própria Mojang (os mesmos builds do launcher oficial), um por componente
//! (`jre-legacy` = Java 8, `java-runtime-delta` = 21, `java-runtime-epsilon` = 25…).
//!
//! Quando a Mojang não tem o Java para o sistema (Linux ARM, Windows ARM com Java 8, Linux 32 bits
//! com Java novo…), vale o mesmo número de outro lugar: um já baixado do Adoptium, um instalado no
//! computador ou, por fim, o Temurin baixado do Adoptium (`api.adoptium.net`).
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

/// Versão do Java de cada componente da Mojang. `None` = componente que não conhecemos.
pub fn maior_do_componente(componente: &str) -> Option<u32> {
    match componente {
        "jre-legacy" => Some(8),
        "java-runtime-alpha" => Some(16),
        "java-runtime-beta" | "java-runtime-gamma" | "java-runtime-gamma-snapshot" => Some(17),
        "java-runtime-delta" => Some(21),
        "java-runtime-epsilon" => Some(25),
        _ => None,
    }
}

/// O Java do Adoptium que fica no lugar do da Mojang (pasta em `runtimes/`).
fn pasta_adoptium(pastas: &Pastas, maior: u32) -> PathBuf {
    pastas.runtimes().join(format!("adoptium-{maior}"))
}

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

/// Executável do Java dentro da pasta do runtime (Mojang no macOS: `jre.bundle/Contents/Home`;
/// Adoptium no macOS: `Contents/Home`).
fn java_em(pasta: &Path) -> PathBuf {
    let mac = [pasta.join("jre.bundle").join("Contents").join("Home"), pasta.join("Contents").join("Home")];
    let base = mac.into_iter().find(|p| p.is_dir()).unwrap_or_else(|| pasta.to_path_buf());
    base.join("bin").join(crate::platform::JAVA_BIN)
}

fn caminho_seguro(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && !p.contains(':') && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

fn componente_seguro(c: &str) -> bool {
    crate::texto::texto_restrito(c, 64, &['-'])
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
                crate::arquivos::criar_pai(&p)?;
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

type Catalogo = HashMap<String, HashMap<String, Vec<Entrada>>>;

/// O runtime `componente` da Mojang para `plataforma`. Mac com Apple Silicon: o Java 8 só existe
/// para Intel e roda pelo Rosetta (é o que o jogo antigo quer: os natives dele também são Intel).
fn escolher_entrada(mut todos: Catalogo, plataforma: &str, componente: &str) -> Option<Entrada> {
    let mut tentar = |p: &str| todos.get_mut(p).and_then(|m| m.remove(componente)).and_then(|v| v.into_iter().next());
    tentar(plataforma).or_else(|| if plataforma == "mac-os-arm64" { tentar("mac-os") } else { None })
}

/// `Ok(None)`: a Mojang não tem esse Java para este sistema (sem nem precisar de rede, se o
/// sistema não está na lista dela).
async fn achar_entrada(http: &reqwest::Client, componente: &str) -> Resultado<Option<Entrada>> {
    let Some(plataforma) = crate::platform::plataforma_java() else { return Ok(None) };
    let todos: Catalogo = crate::net::json(http, URL_TODOS).await?;
    Ok(escolher_entrada(todos, plataforma, componente))
}

/// Como [`garantir_maior`], com o número do Java deduzido do componente.
pub async fn garantir(http: &reqwest::Client, pastas: &Pastas, componente: &str, ao_progredir: Option<AoProgredir>) -> Resultado<PathBuf> {
    garantir_maior(http, pastas, componente, maior_do_componente(componente).unwrap_or(8), ao_progredir).await
}

/// Garante o runtime `componente` instalado e devolve o caminho do executável do Java.
/// `maior` é a versão do Java que a versão do jogo pede (para quando a Mojang não tem o runtime).
pub async fn garantir_maior(http: &reqwest::Client, pastas: &Pastas, componente: &str, maior: u32, ao_progredir: Option<AoProgredir>) -> Resultado<PathBuf> {
    if !componente_seguro(componente) {
        return Err(Erro::Validacao(format!("componente Java desconhecido: {componente}")));
    }
    let pasta = pastas.runtimes().join(componente);
    let marcador = pasta.join(MARCADOR);
    let instalado = std::fs::read_to_string(&marcador).ok();

    let entrada = match achar_entrada(http, componente).await {
        Ok(Some(e)) => e,
        Ok(None) => return alternativo(http, pastas, maior, ao_progredir).await,
        // Sem internet, mas já instalado: segue sem procurar atualização.
        // (Sem o marcador, depois de um "reparar", também segue: a conferência fica para quando a rede voltar.)
        Err(e) => return java_existente(&pasta).or_else(|| java_existente(&pasta_adoptium(pastas, maior))).ok_or(e),
    };
    if instalado.as_deref() == Some(entrada.version.name.as_str())
        && let Some(java) = java_existente(&pasta)
    {
        return Ok(java);
    }

    let manifest: ManifestRuntime = crate::net::json(http, &entrada.manifest.url).await?;
    let tarefas = tarefas_do_runtime(&pasta, &manifest)?;
    // O marcador só é escrito no fim: se cair no meio, a próxima vez continua de onde parou.
    let _ = std::fs::remove_file(&marcador);
    download::baixar_todos(http, tarefas, ao_progredir).await?;
    finalizar_unix(&pasta, &manifest)?;
    std::fs::write(&marcador, &entrada.version.name).map_err(|e| Erro::io(&marcador, e))?;

    let java = java_em(&pasta);
    java_existente(&pasta).ok_or_else(|| Erro::Inicio(format!("o Java foi instalado, mas {} não existe", java.display())))
}

/// Sem o Java da Mojang para este sistema: o do Adoptium já baixado, um do computador com o mesmo
/// número ou o Temurin baixado agora.
async fn alternativo(http: &reqwest::Client, pastas: &Pastas, maior: u32, ao_progredir: Option<AoProgredir>) -> Resultado<PathBuf> {
    let pasta = pasta_adoptium(pastas, maior);
    if pasta.join(MARCADOR).is_file()
        && let Some(java) = java_existente(&pasta)
    {
        return Ok(java);
    }
    let do_pc = tokio::task::spawn_blocking(move || crate::javas::do_sistema(maior)).await.ok().flatten();
    if let Some(j) = do_pc {
        return Ok(PathBuf::from(j.caminho));
    }
    adoptium::instalar(http, &pasta, maior, ao_progredir).await
}

/// O executável do Java do runtime em `pasta`, se ele já está lá.
fn java_existente(pasta: &Path) -> Option<PathBuf> {
    Some(java_em(pasta)).filter(|j| j.is_file())
}

/// Cria as pastas do runtime e lista os arquivos a baixar; recusa caminho que sai da pasta.
fn tarefas_do_runtime(pasta: &Path, manifest: &ManifestRuntime) -> Resultado<Vec<Tarefa>> {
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
    Ok(tarefas)
}

/// Faz o próximo `garantir` conferir o SHA-1 de cada arquivo do Java e baixar o que estiver
/// estragado (sem o marcador, ele refaz a lista e o download pula os arquivos bons).
pub fn forcar_conferencia(pastas: &Pastas, componente: &str) {
    if componente_seguro(componente) {
        let _ = std::fs::remove_file(pastas.runtimes().join(componente).join(MARCADOR));
    }
}

/// Temurin (Eclipse Adoptium): o Java de reserva quando a Mojang não tem o runtime para o sistema.
mod adoptium {
    use std::path::{Path, PathBuf};

    use serde::Deserialize;

    use super::{MARCADOR, alvo_link_seguro, caminho_seguro, java_existente};
    use crate::download::{self, AoProgredir, Tarefa};
    use crate::{Erro, Resultado};

    const URL: &str = "https://api.adoptium.net/v3/assets/latest";

    #[derive(Debug, Deserialize)]
    pub(super) struct Lancamento {
        pub binary: Binario,
        pub release_name: String,
    }

    #[derive(Debug, Deserialize)]
    pub(super) struct Binario {
        pub package: Pacote,
    }

    #[derive(Debug, Deserialize)]
    pub(super) struct Pacote {
        pub link: String,
        pub checksum: Option<String>,
        pub size: u64,
        pub name: String,
    }

    /// Sistema e arquitetura no formato do Adoptium.
    pub(super) fn plataforma(os: &str, arch: &str) -> Option<(&'static str, &'static str)> {
        let os = match os {
            "windows" => "windows",
            "osx" => "mac",
            "linux" => "linux",
            _ => return None,
        };
        let arch = match arch {
            "x86_64" => "x64",
            "aarch64" => "aarch64",
            "x86" => "x32",
            "arm" => "arm",
            "powerpc64" => "ppc64le",
            "riscv64" => "riscv64",
            _ => return None,
        };
        Some((os, arch))
    }

    /// Versões a procurar: o Java 16 (1.17) quase sumiu; o 17 roda a 1.17 igual.
    pub(super) fn versoes(maior: u32) -> Vec<u32> {
        if maior == 16 { vec![16, 17] } else { vec![maior] }
    }

    pub(super) fn url(maior: u32, os: &str, arch: &str, imagem: &str) -> String {
        format!("{URL}/{maior}/hotspot?architecture={arch}&image_type={imagem}&os={os}&vendor=eclipse")
    }

    async fn achar(http: &reqwest::Client, maior: u32) -> Resultado<Lancamento> {
        let (os, arch) = plataforma(crate::platform::MOJANG_OS, std::env::consts::ARCH)
            .ok_or_else(|| Erro::Inicio(format!("não há Java {maior} para este sistema")))?;
        for v in versoes(maior) {
            // Só o JRE basta; algumas plataformas só têm o JDK.
            for imagem in ["jre", "jdk"] {
                let lista: Vec<Lancamento> = crate::net::json(http, &url(v, os, arch, imagem)).await?;
                if let Some(l) = lista.into_iter().next() {
                    return Ok(l);
                }
            }
        }
        Err(Erro::Inicio(format!("não há Java {maior} para {os} {arch} nem na Mojang nem no Adoptium. Escolha um Java {maior} instalado em Configurações, Java e memória.")))
    }

    /// Baixa, confere o SHA-256, extrai em `pasta` e devolve o executável.
    pub(super) async fn instalar(http: &reqwest::Client, pasta: &Path, maior: u32, ao_progredir: Option<AoProgredir>) -> Resultado<PathBuf> {
        let l = achar(http, maior).await?;
        let pacote = &l.binary.package;
        let nome = pacote.name.rsplit(['/', '\\']).next().unwrap_or("java");
        let arquivo = pasta.with_file_name(format!(".{nome}"));
        download::baixar_todos(http, vec![Tarefa { url: pacote.link.clone(), caminho: arquivo.clone(), sha1: None, tamanho: Some(pacote.size) }], ao_progredir).await?;
        if let Some(esperado) = &pacote.checksum {
            let a = arquivo.clone();
            let feito = tokio::task::spawn_blocking(move || crate::arquivos::hash_arquivo::<sha2::Sha256>(&a)).await.map_err(|e| Erro::Validacao(e.to_string()))?;
            if !feito.map_err(|e| Erro::io(&arquivo, e))?.eq_ignore_ascii_case(esperado) {
                let _ = std::fs::remove_file(&arquivo);
                return Err(Erro::HashDiferente { caminho: arquivo });
            }
        }
        let (de, para, zip) = (arquivo.clone(), pasta.to_path_buf(), nome.ends_with(".zip"));
        tokio::task::spawn_blocking(move || extrair_tudo(&de, &para, zip)).await.map_err(|e| Erro::Validacao(e.to_string()))??;
        let _ = std::fs::remove_file(&arquivo);
        std::fs::write(pasta.join(MARCADOR), &l.release_name).map_err(|e| Erro::io(pasta, e))?;
        java_existente(pasta).ok_or_else(|| Erro::Inicio(format!("o Java {maior} do Adoptium foi extraído, mas o executável não apareceu em {}", pasta.display())))
    }

    /// Extrai numa pasta nova ao lado e troca no fim: um Java pela metade nunca fica no lugar.
    fn extrair_tudo(arquivo: &Path, pasta: &Path, zip: bool) -> Resultado<()> {
        let nova = pasta.with_extension("novo");
        if nova.exists() {
            std::fs::remove_dir_all(&nova).map_err(|e| Erro::io(&nova, e))?;
        }
        std::fs::create_dir_all(&nova).map_err(|e| Erro::io(&nova, e))?;
        if zip { extrair_zip(arquivo, &nova)? } else { extrair_tar_gz(arquivo, &nova)? }
        if pasta.exists() {
            std::fs::remove_dir_all(pasta).map_err(|e| Erro::io(pasta, e))?;
        }
        std::fs::rename(&nova, pasta).map_err(|e| Erro::io(pasta, e))
    }

    /// Tira a primeira pasta (`jdk-21.0.5+11-jre/`) e confere o caminho que sobra.
    pub(super) fn sem_raiz(caminho: &str) -> Option<String> {
        let caminho = caminho.replace('\\', "/");
        let resto = caminho.trim_start_matches("./").split_once('/')?.1.trim_end_matches('/');
        caminho_seguro(resto).then(|| resto.to_string())
    }

    fn extrair_tar_gz(arquivo: &Path, destino: &Path) -> Resultado<()> {
        let f = std::fs::File::open(arquivo).map_err(|e| Erro::io(arquivo, e))?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(f));
        let invalido = || Erro::Validacao("o Java do Adoptium veio estragado".into());
        for entrada in tar.entries().map_err(|e| Erro::io(arquivo, e))? {
            let mut entrada = entrada.map_err(|e| Erro::io(arquivo, e))?;
            let nome = entrada.path().map_err(|_| invalido())?.to_string_lossy().to_string();
            let Some(rel) = sem_raiz(&nome) else { continue };
            let alvo = destino.join(&rel);
            match entrada.header().entry_type() {
                tar::EntryType::Directory => std::fs::create_dir_all(&alvo).map_err(|e| Erro::io(&alvo, e))?,
                tar::EntryType::Regular | tar::EntryType::Continuous => {
                    crate::arquivos::criar_pai(&alvo)?;
                    entrada.unpack(&alvo).map_err(|e| Erro::io(&alvo, e))?;
                }
                #[cfg(unix)]
                tar::EntryType::Symlink => {
                    let link = entrada.link_name().map_err(|_| invalido())?.ok_or_else(invalido)?.to_string_lossy().to_string();
                    if !alvo_link_seguro(&rel, &link) {
                        return Err(Erro::Validacao("o Java do Adoptium tem um link para fora da pasta".into()));
                    }
                    crate::arquivos::criar_pai(&alvo)?;
                    let _ = std::fs::remove_file(&alvo);
                    std::os::unix::fs::symlink(&link, &alvo).map_err(|e| Erro::io(&alvo, e))?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn extrair_zip(arquivo: &Path, destino: &Path) -> Resultado<()> {
        let mut zip = crate::arquivos::abrir_zip(arquivo, |e| format!("{}: {e}", arquivo.display()))?;
        for i in 0..zip.len() {
            let mut entrada = zip.by_index(i).map_err(|e| Erro::Validacao(e.to_string()))?;
            let Some(rel) = sem_raiz(entrada.name()) else { continue };
            let alvo = destino.join(&rel);
            if entrada.is_dir() {
                std::fs::create_dir_all(&alvo).map_err(|e| Erro::io(&alvo, e))?;
                continue;
            }
            crate::arquivos::copiar_para_arquivo(&mut entrada, &alvo)?;
            #[cfg(unix)]
            if let Some(modo) = entrada.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&alvo, std::fs::Permissions::from_mode(modo & 0o777));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn versao_de_cada_componente() {
        assert_eq!(maior_do_componente(COMPONENTE_LEGADO), Some(8));
        assert_eq!(maior_do_componente("java-runtime-alpha"), Some(16));
        assert_eq!(maior_do_componente("java-runtime-gamma"), Some(17));
        assert_eq!(maior_do_componente("java-runtime-delta"), Some(21));
        assert_eq!(maior_do_componente("java-runtime-epsilon"), Some(25));
        assert_eq!(maior_do_componente("minecraft-java-exe"), None);
    }

    fn catalogo(json: serde_json::Value) -> Catalogo {
        serde_json::from_value(json).unwrap()
    }

    fn entrada(nome: &str) -> serde_json::Value {
        serde_json::json!([{ "manifest": { "sha1": "x", "size": 1, "url": "u" }, "version": { "name": nome } }])
    }

    #[test]
    fn sem_runtime_da_mojang_cai_no_alternativo() {
        let todos = || catalogo(serde_json::json!({
            "linux": { "jre-legacy": entrada("8u51"), "java-runtime-delta": entrada("21.0.7") },
            "linux-i386": { "jre-legacy": entrada("8u51"), "java-runtime-delta": [] },
            "mac-os": { "jre-legacy": entrada("8u51-intel") },
            "mac-os-arm64": { "java-runtime-delta": entrada("21.0.7") },
        }));
        assert_eq!(escolher_entrada(todos(), "linux", "java-runtime-delta").unwrap().version.name, "21.0.7");
        // Lista vazia = a Mojang não tem para essa plataforma.
        assert!(escolher_entrada(todos(), "linux-i386", "java-runtime-delta").is_none());
        // Apple Silicon: Java 8 Intel pelo Rosetta.
        assert_eq!(escolher_entrada(todos(), "mac-os-arm64", "jre-legacy").unwrap().version.name, "8u51-intel");
        assert!(escolher_entrada(todos(), "windows-arm64", "jre-legacy").is_none());
    }

    #[test]
    fn adoptium_pela_plataforma() {
        assert_eq!(adoptium::plataforma("linux", "aarch64"), Some(("linux", "aarch64")));
        assert_eq!(adoptium::plataforma("osx", "aarch64"), Some(("mac", "aarch64")));
        assert_eq!(adoptium::plataforma("windows", "x86_64"), Some(("windows", "x64")));
        assert_eq!(adoptium::plataforma("linux", "sparc"), None);
        assert_eq!(adoptium::versoes(16), vec![16, 17]);
        assert_eq!(adoptium::versoes(8), vec![8]);
        assert_eq!(
            adoptium::url(8, "linux", "aarch64", "jre"),
            "https://api.adoptium.net/v3/assets/latest/8/hotspot?architecture=aarch64&image_type=jre&os=linux&vendor=eclipse"
        );
    }

    #[test]
    fn extracao_tira_a_raiz_e_recusa_fuga() {
        assert_eq!(adoptium::sem_raiz("jdk8u432-b06-jre/bin/java").as_deref(), Some("bin/java"));
        assert_eq!(adoptium::sem_raiz("./jdk-21+35-jre/Contents/Home/bin/java").as_deref(), Some("Contents/Home/bin/java"));
        assert_eq!(adoptium::sem_raiz("jdk\\bin\\javaw.exe").as_deref(), Some("bin/javaw.exe"));
        assert!(adoptium::sem_raiz("jdk/").is_none());
        assert!(adoptium::sem_raiz("jdk/../../etc/passwd").is_none());
        assert!(adoptium::sem_raiz("so-um-arquivo").is_none());
    }

    #[test]
    fn acha_o_java_dentro_do_runtime() {
        let d = tempfile::tempdir().unwrap();
        let mac = d.path().join("Contents/Home/bin");
        std::fs::create_dir_all(&mac).unwrap();
        assert_eq!(java_em(d.path()), mac.join(crate::platform::JAVA_BIN));
        let e = tempfile::tempdir().unwrap();
        assert_eq!(java_em(e.path()), e.path().join("bin").join(crate::platform::JAVA_BIN));
    }
}
