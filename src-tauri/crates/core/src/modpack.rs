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
use crate::instancias::{self, Instancia, Modpack};
use crate::loaders::Loader;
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

/// Chave de cada loader nas `dependencies` do .mrpack.
const CHAVES_LOADER: [(&str, Loader); 4] = [("fabric-loader", Loader::Fabric), ("quilt-loader", Loader::Quilt), ("neoforge", Loader::NeoForge), ("forge", Loader::Forge)];

/// Loader do Ligeirinho e a versão dele que o .mrpack pede.
fn loader_do_pack(dep: &BTreeMap<String, String>) -> (&'static str, Option<String>) {
    CHAVES_LOADER
        .iter()
        .find_map(|(chave, l)| dep.get(*chave).map(|v| (l.nome(), Some(v.clone()).filter(|v| crate::texto::texto_seguro(v)))))
        .unwrap_or(("vanilla", None))
}

/// Cria uma instância a partir de um `.mrpack` no disco. Se algo falhar, a instância é apagada.
pub async fn importar(http: &reqwest::Client, pastas: &Pastas, arquivo: &Path, projeto: Option<String>, progresso: Option<AoProgredir>) -> Resultado<Instancia> {
    let (mut zip, indice) = abrir_mrpack(arquivo)?;
    let (jogo, loader, versao_loader) = jogo_e_loader(&indice)?;
    let nome: String = indice.name.chars().take(40).collect();
    let mut inst = instancias::criar(pastas, &nome, &jogo, loader, Some(Modpack { projeto, versao: indice.version_id.clone(), nome: indice.name.clone() }))?;
    let pasta = pastas.instancia(&inst.id);
    let resultado = async {
        // A versão do loader que o modpack pede (é com ela que os mods foram testados).
        if versao_loader.is_some() {
            inst = instancias::fixar_versao_loader(pastas, &inst.id, versao_loader.as_deref())?;
        }
        download::baixar_todos(http, tarefas_do_pack(&indice, &pasta)?, progresso).await?;
        aplicar_overrides(&mut zip, &pasta)
    }
    .await;
    if let Err(e) = resultado {
        let _ = std::fs::remove_dir_all(&pasta);
        return Err(e);
    }
    Ok(inst)
}

type Pacote = zip::ZipArchive<std::io::Cursor<Vec<u8>>>;

/// Abre o `.mrpack` e lê o `modrinth.index.json` de dentro dele.
fn abrir_mrpack(arquivo: &Path) -> Resultado<(Pacote, IndiceMrpack)> {
    let bytes = std::fs::read(arquivo).map_err(|e| Erro::io(arquivo, e))?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| Erro::Validacao("O arquivo não é um .mrpack válido.".into()))?;
    let indice = crate::arquivos::json_no_zip(&mut zip, INDICE, arquivo, "O arquivo não é um .mrpack válido (falta o modrinth.index.json).")?;
    Ok((zip, indice))
}

/// Versão do jogo, loader do Ligeirinho e versão do loader que o modpack pede.
fn jogo_e_loader(indice: &IndiceMrpack) -> Resultado<(String, &'static str, Option<String>)> {
    if indice.game != "minecraft" {
        return Err(Erro::Validacao("Este modpack não é de Minecraft.".into()));
    }
    let jogo = indice.dependencies.get("minecraft").cloned().ok_or_else(|| Erro::Validacao("O modpack não diz a versão do Minecraft.".into()))?;
    let (loader, versao) = loader_do_pack(&indice.dependencies);
    Ok((jogo, loader, versao))
}

/// Downloads dos arquivos do modpack que o cliente usa, só de endereços permitidos.
fn tarefas_do_pack(indice: &IndiceMrpack, pasta: &Path) -> Resultado<Vec<Tarefa>> {
    let mut tarefas = Vec::new();
    for f in &indice.files {
        if f.env.as_ref().and_then(|e| e.get("client")).is_some_and(|c| c == "unsupported") {
            continue;
        }
        let url = f.downloads.iter().find(|u| url_permitida(u)).ok_or_else(|| Erro::Validacao(format!("{} vem de um endereço não permitido.", f.path)))?;
        tarefas.push(Tarefa { url: url.clone(), caminho: caminho_seguro(pasta, &f.path)?, sha1: f.hashes.get("sha1").cloned(), tamanho: Some(f.file_size) });
    }
    Ok(tarefas)
}

/// overrides/ e depois client-overrides/ (este ganha quando os dois têm o mesmo arquivo).
fn aplicar_overrides(zip: &mut Pacote, pasta: &Path) -> Resultado<()> {
    for prefixo in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            extrair_override(zip, i, prefixo, pasta)?;
        }
    }
    Ok(())
}

fn extrair_override(zip: &mut Pacote, i: usize, prefixo: &str, pasta: &Path) -> Resultado<()> {
    let mut e = zip.by_index(i).map_err(|_| Erro::Validacao("O .mrpack está corrompido.".into()))?;
    let nome = e.name().to_string();
    let Some(relativo) = nome.strip_prefix(prefixo) else { return Ok(()) };
    if relativo.is_empty() || e.is_dir() {
        return Ok(());
    }
    let destino = caminho_seguro(pasta, relativo)?;
    crate::arquivos::copiar_para_arquivo(&mut e, &destino)
}

// --- Modrinth -------------------------------------------------------------

/// Loaders de modpack que o Ligeirinho instala (nomes do Modrinth).
const LOADERS_PACK: [&str; 4] = ["fabric", "quilt", "forge", "neoforge"];

/// Modpacks de Fabric, Quilt, Forge e NeoForge.
pub async fn buscar(http: &reqwest::Client, termo: &str, ordem: &str, offset: u32, quantidade: u32) -> Resultado<Pagina> {
    let facetas = vec![vec!["project_type:modpack".to_string()], LOADERS_PACK.iter().map(|l| format!("categories:{l}")).collect()];
    conteudo::pesquisar(&conteudo::Consulta { http, facetas: &facetas, termo, ordem }, offset, quantidade).await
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

/// Baixa a versão mais nova (de um loader que o Ligeirinho instala) de um modpack do Modrinth e cria a instância.
pub async fn instalar(http: &reqwest::Client, pastas: &Pastas, projeto: &str, progresso: Option<AoProgredir>) -> Resultado<Instancia> {
    if !projeto.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || projeto.is_empty() {
        return Err(Erro::Validacao("Projeto inválido.".into()));
    }
    let versoes: Vec<VersaoPack> = crate::net::json(http, &format!("{API}/project/{projeto}/version")).await?;
    let suportadas: Vec<&VersaoPack> = versoes.iter().filter(|v| v.loaders.iter().any(|l| LOADERS_PACK.contains(&l.as_str()))).collect();
    let versao = suportadas
        .iter()
        .find(|v| v.version_type == "release")
        .or(suportadas.first())
        .ok_or_else(|| Erro::Validacao("Este modpack não tem versão para Fabric, Quilt, Forge nem NeoForge.".into()))?;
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

/// Chave e versão do loader para o `dependencies` do .mrpack: a fixada na instância ou a que o
/// Ligeirinho instalaria agora.
async fn versao_do_loader(http: &reqwest::Client, inst: &Instancia) -> Resultado<Option<(String, String)>> {
    let Some(loader) = Loader::de_texto(&inst.loader).filter(|l| *l != Loader::Vanilla) else { return Ok(None) };
    let chave = CHAVES_LOADER.iter().find(|(_, l)| *l == loader).map(|(c, _)| c.to_string()).expect("todo loader tem chave");
    let versao = match &inst.versao_loader {
        Some(v) => Some(v.clone()),
        None => crate::loaders::versao_recomendada(http, loader, &inst.versao).await?,
    };
    Ok(versao.map(|v| (chave, v)))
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
    let (arquivos, mut extras) = conteudo_para_exportar(&base)?;
    // config/ inteira vai junto (sem ela, os mods voltam para o padrão).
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
    if let Err(e) = escrever_mrpack(&destino, &indice, &extras) {
        let _ = std::fs::remove_file(&destino);
        return Err(Erro::io(&destino, e));
    }
    Ok(destino)
}

type Extras = Vec<(String, PathBuf)>;

/// Mods, resource packs e shaders ligados: o que veio do Modrinth vira link; o resto vai como arquivo extra.
fn conteudo_para_exportar(base: &Path) -> Resultado<(Vec<ArquivoMrpack>, Extras)> {
    let origens = conteudo::origens(base);
    let mut arquivos = Vec::new();
    let mut extras: Extras = Vec::new();
    for pasta in PASTAS_CONTEUDO {
        for (_, caminho, nome) in crate::arquivos::entradas_com_nome(&base.join(pasta)) {
            if !vai_no_mrpack(&caminho, &nome) {
                continue;
            }
            let rel = format!("{pasta}/{nome}");
            match origens.get(&nome).and_then(|o| o.url.clone()) {
                Some(url) if url_permitida(&url) => arquivos.push(arquivo_com_link(rel, &caminho, url)?),
                _ => extras.push((rel, caminho)),
            }
        }
    }
    Ok((arquivos, extras))
}

/// Arquivo ligado e visível; o mod do Ligeirinho fica de fora.
fn vai_no_mrpack(caminho: &Path, nome: &str) -> bool {
    caminho.is_file() && !nome.ends_with(".disabled") && !nome.starts_with('.') && nome != "ligeirinho.jar"
}

fn arquivo_com_link(path: String, caminho: &Path, url: String) -> Resultado<ArquivoMrpack> {
    let (sha1, sha512, tamanho) = hashes(caminho).map_err(|er| Erro::io(caminho, er))?;
    Ok(ArquivoMrpack {
        path,
        hashes: BTreeMap::from([("sha1".into(), sha1), ("sha512".into(), sha512)]),
        env: Some(BTreeMap::from([("client".into(), "required".into()), ("server".into(), "optional".into())])),
        downloads: vec![url],
        file_size: tamanho,
    })
}

/// Junta os arquivos de `pasta` (recursivo) com o caminho relativo a `base`.
fn juntar(base: &Path, pasta: &Path, extras: &mut Extras) {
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

fn escrever_mrpack(destino: &Path, indice: &IndiceMrpack, extras: &Extras) -> std::io::Result<()> {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(destino)?);
    let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(INDICE, op)?;
    zip.write_all(&serde_json::to_vec_pretty(indice).map_err(std::io::Error::other)?)?;
    for (rel, caminho) in extras {
        zip.start_file(format!("overrides/{rel}"), op)?;
        std::io::copy(&mut std::fs::File::open(caminho)?, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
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
        let d = |k: &str| BTreeMap::from([("minecraft".to_string(), "1.21.1".to_string()), (k.to_string(), "47.3.0".to_string())]);
        assert_eq!(loader_do_pack(&d("fabric-loader")), ("fabric", Some("47.3.0".into())));
        assert_eq!(loader_do_pack(&d("quilt-loader")).0, "quilt");
        assert_eq!(loader_do_pack(&d("neoforge")).0, "neoforge");
        assert_eq!(loader_do_pack(&d("forge")), ("forge", Some("47.3.0".into())));
        assert_eq!(loader_do_pack(&d("outra-coisa")), ("vanilla", None));
        let ruim = BTreeMap::from([("forge".to_string(), "../x".to_string())]);
        assert_eq!(loader_do_pack(&ruim), ("forge", None));
    }

    /// Rede de verdade: exporta uma instância com um mod do Modrinth + um manual e importa de volta.
    #[tokio::test]
    #[ignore]
    async fn exporta_e_importa_de_volta() {
        let (dir, p) = Pastas::temporarias();
        let http = crate::net::cliente();
        let inst = instancias::criar(&p, "Meu pack", "26.3", "fabric", None).unwrap();
        let alvo = conteudo::Alvo { pasta: p.instancia(&inst.id), loader: "fabric", versao: "26.3".into() };
        conteudo::instalar(&http, &alvo, conteudo::Tipo::Mod, "sodium").await.unwrap();
        // Um mod posto à mão e uma config: vão dentro do .mrpack.
        crate::arquivos::escrever(&alvo.pasta, &[("mods/manual.jar", b"manual"), ("config/x.json", b"{}")]);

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
