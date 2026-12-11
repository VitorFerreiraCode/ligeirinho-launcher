//! Modpacks no formato do Modrinth (`.mrpack`): criar uma instância a partir de um, instalar
//! um do Modrinth e exportar uma instância como `.mrpack` para mandar a um amigo.
//!
//! Formato: https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha512};

use crate::conteudo::{self, Pagina};
use crate::download::{self, AoProgredir, Tarefa};
use crate::instancias::{self, Instancia, Modpack, VERSOES_FORGE};
use crate::paths::Pastas;
use crate::{Erro, Resultado};

const API: &str = "https://api.modrinth.com/v2";
const INDICE: &str = "modrinth.index.json";
/// Só baixamos arquivos destes endereços (os que o formato permite), nunca de um link qualquer.
const DOMINIOS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
/// Pastas que vão para o .mrpack exportado.
const PASTAS_CONTEUDO: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndiceMrpack {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    files: Vec<ArquivoMrpack>,
    dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArquivoMrpack {
    path: String,
    hashes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    env: Option<BTreeMap<String, String>>,
    downloads: Vec<String>,
    file_size: u64,
}

/// Caminho relativo e sem `..`: nada escreve fora da pasta da instância.
fn caminho_seguro(base: &Path, relativo: &str) -> Resultado<PathBuf> {
    let p = Path::new(relativo);
    let ok = !relativo.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(base.join(p)) } else { Err(Erro::Validacao(format!("O modpack tem um caminho inválido: {relativo}"))) }
}

fn url_permitida(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| DOMINIOS.contains(&h)))
}

/// Loader do Ligeirinho a partir das dependências do .mrpack.
fn loader_do_pack(dep: &BTreeMap<String, String>, jogo: &str) -> Resultado<&'static str> {
    if dep.contains_key("fabric-loader") {
        return Ok("fabric");
    }
    if dep.contains_key("forge") {
        if VERSOES_FORGE.contains(&jogo) {
            return Ok("forge");
        }
        return Err(Erro::Validacao(format!("Modpacks de Forge só funcionam até a 1.12.2 por enquanto (este é para {jogo}).")));
    }
    if dep.contains_key("quilt-loader") || dep.contains_key("neoforge") {
        return Err(Erro::Validacao("Este modpack usa Quilt ou NeoForge, que o Ligeirinho ainda não instala. Procure uma versão para Fabric.".into()));
    }
    Ok("vanilla")
}

/// Cria uma instância a partir de um `.mrpack` no disco. Se algo falhar, a instância é apagada.
pub async fn importar(http: &reqwest::Client, pastas: &Pastas, arquivo: &Path, projeto: Option<String>, progresso: Option<AoProgredir>) -> Resultado<Instancia> {
    let bytes = std::fs::read(arquivo).map_err(|e| Erro::io(arquivo, e))?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| Erro::Validacao("O arquivo não é um .mrpack válido.".into()))?;
    let indice: IndiceMrpack = {
        let mut e = zip.by_name(INDICE).map_err(|_| Erro::Validacao("O arquivo não é um .mrpack válido (falta o modrinth.index.json).".into()))?;
        let mut texto = String::new();
        e.read_to_string(&mut texto).map_err(|e| Erro::io(arquivo, e))?;
        serde_json::from_str(&texto).map_err(|fonte| Erro::Json { url: INDICE.into(), fonte })?
    };
    if indice.game != "minecraft" {
        return Err(Erro::Validacao("Este modpack não é de Minecraft.".into()));
    }
    let jogo = indice.dependencies.get("minecraft").cloned().ok_or_else(|| Erro::Validacao("O modpack não diz a versão do Minecraft.".into()))?;
    let loader = loader_do_pack(&indice.dependencies, &jogo)?;
    let nome: String = indice.name.chars().take(40).collect();
    let inst = instancias::criar(pastas, &nome, &jogo, loader, Some(Modpack { projeto, versao: indice.version_id.clone(), nome: indice.name.clone() }))?;
    let pasta = pastas.instancia(&inst.id);
    let resultado = async {
        let mut tarefas = Vec::new();
        for f in &indice.files {
            if f.env.as_ref().and_then(|e| e.get("client")).is_some_and(|c| c == "unsupported") {
                continue;
            }
            let url = f.downloads.iter().find(|u| url_permitida(u)).ok_or_else(|| Erro::Validacao(format!("{} vem de um endereço não permitido.", f.path)))?;
            tarefas.push(Tarefa { url: url.clone(), caminho: caminho_seguro(&pasta, &f.path)?, sha1: f.hashes.get("sha1").cloned(), tamanho: Some(f.file_size) });
        }
        download::baixar_todos(http, tarefas, progresso).await?;
        // overrides/ e depois client-overrides/ (este ganha quando os dois têm o mesmo arquivo).
        for prefixo in ["overrides/", "client-overrides/"] {
            for i in 0..zip.len() {
                let mut e = zip.by_index(i).map_err(|_| Erro::Validacao("O .mrpack está corrompido.".into()))?;
                let nome = e.name().to_string();
                let Some(relativo) = nome.strip_prefix(prefixo) else { continue };
                if relativo.is_empty() || e.is_dir() {
                    continue;
                }
                let destino = caminho_seguro(&pasta, relativo)?;
                if let Some(pai) = destino.parent() {
                    std::fs::create_dir_all(pai).map_err(|er| Erro::io(pai, er))?;
                }
                let mut saida = std::fs::File::create(&destino).map_err(|er| Erro::io(&destino, er))?;
                std::io::copy(&mut e, &mut saida).map_err(|er| Erro::io(&destino, er))?;
            }
        }
        Ok::<(), Erro>(())
    }
    .await;
    if let Err(e) = resultado {
        let _ = std::fs::remove_dir_all(&pasta);
        return Err(e);
    }
    Ok(inst)
}

// --- Modrinth -------------------------------------------------------------

/// Modpacks de Fabric (o loader que o Ligeirinho instala em qualquer versão).
pub async fn buscar(http: &reqwest::Client, termo: &str, ordem: &str, offset: u32, quantidade: u32) -> Resultado<Pagina> {
    let facetas = vec![vec!["project_type:modpack".to_string()], vec!["categories:fabric".to_string()]];
    conteudo::pesquisar(http, &facetas, termo, ordem, offset, quantidade).await
}

#[derive(Deserialize)]
struct VersaoPack {
    version_type: String,
    loaders: Vec<String>,
    files: Vec<ArquivoPack>,
}

#[derive(Deserialize)]
struct ArquivoPack {
    url: String,
    filename: String,
    primary: bool,
    size: u64,
    hashes: BTreeMap<String, String>,
}

/// Baixa a versão mais nova (de Fabric) de um modpack do Modrinth e cria a instância.
pub async fn instalar(http: &reqwest::Client, pastas: &Pastas, projeto: &str, progresso: Option<AoProgredir>) -> Resultado<Instancia> {
    if !projeto.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || projeto.is_empty() {
        return Err(Erro::Validacao("Projeto inválido.".into()));
    }
    let versoes: Vec<VersaoPack> = crate::net::json(http, &format!("{API}/project/{projeto}/version")).await?;
    let de_fabric: Vec<&VersaoPack> = versoes.iter().filter(|v| v.loaders.iter().any(|l| l == "fabric")).collect();
    let versao = de_fabric
        .iter()
        .find(|v| v.version_type == "release")
        .or(de_fabric.first())
        .ok_or_else(|| Erro::Validacao("Este modpack não tem versão para Fabric.".into()))?;
    let arq = versao
        .files
        .iter()
        .find(|f| f.primary && f.filename.ends_with(".mrpack"))
        .or_else(|| versao.files.iter().find(|f| f.filename.ends_with(".mrpack")))
        .ok_or_else(|| Erro::Validacao("Este modpack não tem o arquivo .mrpack.".into()))?;
    if !url_permitida(&arq.url) {
        return Err(Erro::Validacao("O modpack vem de um endereço não permitido.".into()));
    }
    let temp = pastas.raiz.join("temp").join(format!("{projeto}.mrpack"));
    download::baixar_todos(http, vec![Tarefa { url: arq.url.clone(), caminho: temp.clone(), sha1: arq.hashes.get("sha1").cloned(), tamanho: Some(arq.size) }], None).await?;
    let r = importar(http, pastas, &temp, Some(projeto.to_string()), progresso).await;
    let _ = std::fs::remove_file(&temp);
    r
}

// --- Exportar -------------------------------------------------------------

fn hashes(caminho: &Path) -> std::io::Result<(String, String, u64)> {
    let mut f = std::fs::File::open(caminho)?;
    let (mut h1, mut h512) = (Sha1::new(), Sha512::new());
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h1.update(&buf[..n]);
        h512.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex::encode(h1.finalize()), hex::encode(h512.finalize()), total))
}

#[derive(Deserialize)]
struct LoaderFabric {
    loader: VersaoLoader,
}
#[derive(Deserialize)]
struct VersaoLoader {
    version: String,
}

async fn versao_do_loader(http: &reqwest::Client, inst: &Instancia) -> Resultado<Option<(String, String)>> {
    match inst.loader.as_str() {
        "fabric" => {
            let l: Vec<LoaderFabric> = crate::net::json(http, &format!("https://meta.fabricmc.net/v2/versions/loader/{}", inst.versao)).await?;
            let v = l.into_iter().next().ok_or_else(|| Erro::Validacao("Não achei o Fabric Loader desta versão.".into()))?;
            Ok(Some(("fabric-loader".into(), v.loader.version)))
        }
        "forge" => {
            let p: serde_json::Value = crate::net::json(http, "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").await?;
            let promos = &p["promos"];
            let v = promos[format!("{}-recommended", inst.versao)].as_str().or(promos[format!("{}-latest", inst.versao)].as_str());
            Ok(v.map(|v| ("forge".to_string(), v.to_string())))
        }
        _ => Ok(None),
    }
}

/// Destino livre: `<pasta>/<nome>.mrpack`, `<nome>-2.mrpack`…
fn destino_livre(pasta: &Path, nome: &str) -> PathBuf {
    let base: String = nome.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let base = base.trim();
    let base = if base.is_empty() { "modpack" } else { base };
    let primeiro = pasta.join(format!("{base}.mrpack"));
    if !primeiro.exists() {
        return primeiro;
    }
    (2..).map(|n| pasta.join(format!("{base}-{n}.mrpack"))).find(|p| !p.exists()).expect("sempre acha um nome livre")
}

/// Gera `<Downloads>/<nome>.mrpack`. O que veio do Modrinth entra como link (com hash);
/// o resto (mods adicionados à mão, `config/`) vai dentro do arquivo, em `overrides/`.
/// O mod do Ligeirinho não entra: quem importar no Ligeirinho já recebe o dele.
pub async fn exportar(http: &reqwest::Client, pastas: &Pastas, id: &str, pasta_destino: &Path) -> Resultado<PathBuf> {
    let inst = instancias::achar(pastas, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))?;
    let base = pastas.instancia(&inst.id);
    let mut dependencias = BTreeMap::from([("minecraft".to_string(), inst.versao.clone())]);
    if let Some((k, v)) = versao_do_loader(http, &inst).await? {
        dependencias.insert(k, v);
    }
    let origens = conteudo::origens(&base);
    let mut arquivos = Vec::new();
    let mut extras: Vec<(String, PathBuf)> = Vec::new();
    for pasta in PASTAS_CONTEUDO {
        let Ok(entradas) = std::fs::read_dir(base.join(pasta)) else { continue };
        for e in entradas.flatten() {
            let caminho = e.path();
            let Some(nome) = caminho.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            if !caminho.is_file() || nome.ends_with(".disabled") || nome.starts_with('.') || nome == "ligeirinho.jar" {
                continue;
            }
            match origens.get(&nome).and_then(|o| o.url.clone()) {
                Some(url) if url_permitida(&url) => {
                    let (sha1, sha512, tamanho) = hashes(&caminho).map_err(|er| Erro::io(&caminho, er))?;
                    arquivos.push(ArquivoMrpack {
                        path: format!("{pasta}/{nome}"),
                        hashes: BTreeMap::from([("sha1".into(), sha1), ("sha512".into(), sha512)]),
                        env: Some(BTreeMap::from([("client".into(), "required".into()), ("server".into(), "optional".into())])),
                        downloads: vec![url],
                        file_size: tamanho,
                    });
                }
                _ => extras.push((format!("{pasta}/{nome}"), caminho)),
            }
        }
    }
    // config/ inteira vai junto (sem ela, os mods voltam para o padrão).
    fn juntar(base: &Path, pasta: &Path, extras: &mut Vec<(String, PathBuf)>) {
        let Ok(entradas) = std::fs::read_dir(pasta) else { return };
        for e in entradas.flatten() {
            let p = e.path();
            if p.is_dir() {
                juntar(base, &p, extras);
            } else if let Ok(rel) = p.strip_prefix(base) {
                extras.push((rel.to_string_lossy().replace('\\', "/"), p));
            }
        }
    }
    juntar(&base, &base.join("config"), &mut extras);

    let indice = IndiceMrpack {
        format_version: 1,
        game: "minecraft".into(),
        version_id: inst.modpack.as_ref().map(|m| m.versao.clone()).unwrap_or_else(|| "1.0.0".into()),
        name: inst.nome.clone(),
        summary: Some("Exportado pelo Ligeirinho Launcher".into()),
        files: arquivos,
        dependencies: dependencias,
    };
    std::fs::create_dir_all(pasta_destino).map_err(|e| Erro::io(pasta_destino, e))?;
    let destino = destino_livre(pasta_destino, &inst.nome);
    let escrever = || -> std::io::Result<()> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&destino)?);
        let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(INDICE, op)?;
        zip.write_all(&serde_json::to_vec_pretty(&indice).map_err(std::io::Error::other)?)?;
        for (rel, caminho) in &extras {
            zip.start_file(format!("overrides/{rel}"), op)?;
            std::io::copy(&mut std::fs::File::open(caminho)?, &mut zip)?;
        }
        zip.finish()?;
        Ok(())
    };
    if let Err(e) = escrever() {
        let _ = std::fs::remove_file(&destino);
        return Err(Erro::io(&destino, e));
    }
    Ok(destino)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_caminhos_e_enderecos_perigosos() {
        let base = Path::new("/x");
        assert!(caminho_seguro(base, "mods/a.jar").is_ok());
        for ruim in ["../a.jar", "/etc/passwd", "mods/../../a", ""] {
            assert!(caminho_seguro(base, ruim).is_err(), "{ruim}");
        }
        assert!(url_permitida("https://cdn.modrinth.com/data/x/a.jar"));
        assert!(!url_permitida("http://cdn.modrinth.com/data/x/a.jar"));
        assert!(!url_permitida("https://malicioso.com/a.jar"));
    }

    #[test]
    fn loader_pelas_dependencias() {
        let d = |k: &str| BTreeMap::from([("minecraft".to_string(), "1.21.1".to_string()), (k.to_string(), "1".to_string())]);
        assert_eq!(loader_do_pack(&d("fabric-loader"), "1.21.1").unwrap(), "fabric");
        assert!(loader_do_pack(&d("neoforge"), "1.21.1").is_err());
        assert!(loader_do_pack(&d("forge"), "1.20.1").is_err());
        assert_eq!(loader_do_pack(&d("forge"), "1.12.2").unwrap(), "forge");
    }

    /// Rede de verdade: exporta uma instância com um mod do Modrinth + um manual e importa de volta.
    #[tokio::test]
    #[ignore]
    async fn exporta_e_importa_de_volta() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        let http = crate::net::cliente();
        let inst = instancias::criar(&p, "Meu pack", "26.3", "fabric", None).unwrap();
        let alvo = conteudo::Alvo { pasta: p.instancia(&inst.id), loader: "fabric", versao: "26.3".into() };
        conteudo::instalar(&http, &alvo, conteudo::Tipo::Mod, "sodium").await.unwrap();
        std::fs::write(p.instancia(&inst.id).join("mods/manual.jar"), b"manual").unwrap();
        std::fs::create_dir_all(p.instancia(&inst.id).join("config")).unwrap();
        std::fs::write(p.instancia(&inst.id).join("config/x.json"), b"{}").unwrap();

        let arq = exportar(&http, &p, &inst.id, &dir.path().join("saida")).await.unwrap();
        assert!(arq.ends_with("Meu pack.mrpack"));
        let nova = importar(&http, &p, &arq, None, None).await.unwrap();
        assert_eq!(nova.id, "meu-pack-2");
        let pasta = p.instancia(&nova.id);
        assert!(pasta.join("mods/manual.jar").is_file());
        assert!(pasta.join("config/x.json").is_file());
        assert!(std::fs::read_dir(pasta.join("mods")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("sodium")));

        // Um modpack de verdade do Modrinth (Fabulously Optimized).
        let fo = instalar(&http, &p, "1KVo5zza", None).await.unwrap();
        assert_eq!(fo.loader, "fabric");
        assert!(std::fs::read_dir(p.instancia(&fo.id).join("mods")).unwrap().count() > 5);
    }
}
