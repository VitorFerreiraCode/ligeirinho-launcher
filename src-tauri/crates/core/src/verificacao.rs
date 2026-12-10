//! Checagem de mods contra malware conhecido.
//!
//! - **Assinatura no jar:** o estágio 0 do fractureiser (2023) injeta numa classe um
//!   `new URLClassLoader(new URL[]{ new URL("http", host, 8080, caminho) }).loadClass("Utility")`.
//!   No constant pool isso deixa juntos `java/net/URLClassLoader`, o descritor do construtor
//!   `URL(String, String, int, String)` e o nome `Utility`: a combinação não aparece em mods normais.
//! - **Sistema:** os arquivos que o estágio 2 deixa para voltar a cada boot (lista oficial do
//!   repositório fractureiser-investigation).
//! - **Modrinth:** mods com o hash conhecido pelo Modrinth passaram pela checagem de lá.
//!   Os outros aparecem como "não conferidos" (não quer dizer perigosos).

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{Erro, Resultado, download};

const API: &str = "https://api.modrinth.com/v2";
/// Classes maiores que isso não são lidas (nenhuma classe injetada é tão grande).
const MAX_CLASSE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Estado {
    /// Achou a assinatura de malware: não deve rodar.
    Perigoso,
    /// O Modrinth conhece este arquivo exato.
    Modrinth,
    /// O próprio client do Ligeirinho (conferido pelo SHA-256 do manifesto).
    Ligeirinho,
    /// Nem perigo achado nem conhecido pelo Modrinth (mod baixado de outro lugar).
    NaoConferido,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checagem {
    pub arquivo: String,
    pub estado: Estado,
    pub motivo: Option<String>,
}

fn contem(dados: &[u8], agulha: &[u8]) -> bool {
    dados.windows(agulha.len()).any(|j| j == agulha)
}

/// Uma classe com a assinatura do estágio 0 do fractureiser.
fn classe_infectada(bytes: &[u8]) -> bool {
    contem(bytes, b"java/net/URLClassLoader")
        && contem(bytes, b"(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V")
        && contem(bytes, b"Utility")
}

/// Procura a assinatura em todas as classes do jar (inclusive jars dentro do jar, um nível).
pub fn verificar_jar(caminho: &Path) -> Resultado<Option<String>> {
    let arquivo = std::fs::File::open(caminho).map_err(|e| Erro::io(caminho, e))?;
    // Jar que nem abre como zip: o loader também não carrega, então não roda código.
    let Ok(mut zip) = zip::ZipArchive::new(arquivo) else { return Ok(None) };
    verificar_zip(&mut zip, 0)
}

fn verificar_zip<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, nivel: u8) -> Resultado<Option<String>> {
    for i in 0..zip.len() {
        let Ok(mut e) = zip.by_index(i) else { continue };
        let nome = e.name().to_string();
        if e.size() > MAX_CLASSE * 16 {
            continue;
        }
        if nome.ends_with(".class") && e.size() <= MAX_CLASSE {
            let mut b = Vec::with_capacity(e.size() as usize);
            if e.read_to_end(&mut b).is_ok() && classe_infectada(&b) {
                return Ok(Some(format!("assinatura do malware fractureiser em {nome}")));
            }
        } else if nivel == 0 && nome.ends_with(".jar") {
            // Jar-in-jar (Fabric e Forge embutem bibliotecas assim).
            let mut b = Vec::new();
            if e.read_to_end(&mut b).is_ok()
                && let Ok(mut dentro) = zip::ZipArchive::new(std::io::Cursor::new(b))
                && let Some(m) = verificar_zip(&mut dentro, 1)?
            {
                return Ok(Some(format!("{m} (dentro de {nome})")));
            }
        }
    }
    Ok(None)
}

/// Arquivos que o fractureiser deixa no sistema. Achou algum: o PC está infectado, além do mod.
pub fn rastros_no_sistema() -> Vec<PathBuf> {
    let mut candidatos = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(local) = dirs::data_local_dir() {
        candidatos.push(local.join("Microsoft Edge").join("libWebGL64.jar"));
        candidatos.push(local.join("Microsoft Edge").join("lib.dll"));
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(casa) = dirs::home_dir() {
        candidatos.push(casa.join(".config/.data/lib.jar"));
        candidatos.push(casa.join(".config/systemd/user/systemd-utility.service"));
        candidatos.push(PathBuf::from("/etc/systemd/system/systemd-utility.service"));
    }
    candidatos.into_iter().filter(|p| p.exists()).collect()
}

#[derive(serde::Deserialize)]
struct VersaoModrinth {
    #[allow(dead_code)]
    id: String,
}

/// Quais destes SHA-1 o Modrinth conhece (uma chamada só, para a pasta inteira).
async fn conhecidos_no_modrinth(http: &reqwest::Client, hashes: &[String]) -> Resultado<std::collections::HashSet<String>> {
    if hashes.is_empty() {
        return Ok(Default::default());
    }
    let url = format!("{API}/version_files");
    let r: HashMap<String, VersaoModrinth> = http
        .post(&url)
        .json(&serde_json::json!({ "hashes": hashes, "algorithm": "sha1" }))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|fonte| Erro::Rede { url: url.clone(), fonte })?
        .json()
        .await
        .map_err(|fonte| Erro::Rede { url, fonte })?;
    Ok(r.into_keys().map(|h| h.to_ascii_lowercase()).collect())
}

/// Verifica todos os `.jar` (ligados ou não) de uma pasta de mods.
/// Sem internet, a parte do Modrinth fica de fora (tudo que não é perigoso vira "não conferido").
pub async fn verificar_pasta(http: &reqwest::Client, pasta: &Path, protegido: &str) -> Resultado<Vec<Checagem>> {
    let p = pasta.to_path_buf();
    let protegido = protegido.to_string();
    let prot = protegido.clone();
    let locais: Vec<(String, Option<String>, Option<String>)> = tokio::task::spawn_blocking(move || {
        let Ok(d) = std::fs::read_dir(&p) else { return Vec::new() };
        d.flatten()
            .filter_map(|e| {
                let nome = e.file_name().to_string_lossy().to_string();
                let base = nome.strip_suffix(".disabled").unwrap_or(&nome);
                if !base.ends_with(".jar") || !e.path().is_file() {
                    return None;
                }
                if base == prot {
                    return Some((nome, None, None));
                }
                let perigo = verificar_jar(&e.path()).ok().flatten();
                let sha1 = download::sha1_arquivo(&e.path()).ok();
                Some((nome, sha1, perigo))
            })
            .collect()
    })
    .await
    .map_err(|e| Erro::Validacao(e.to_string()))?;

    let hashes: Vec<String> = locais.iter().filter_map(|(_, h, _)| h.clone()).collect();
    let conhecidos = conhecidos_no_modrinth(http, &hashes).await.unwrap_or_default();
    let mut lista: Vec<Checagem> = locais
        .into_iter()
        .map(|(arquivo, sha1, perigo)| {
            let base = arquivo.strip_suffix(".disabled").unwrap_or(&arquivo).to_string();
            let estado = if base == protegido {
                Estado::Ligeirinho
            } else if perigo.is_some() {
                Estado::Perigoso
            } else if sha1.is_some_and(|h| conhecidos.contains(&h)) {
                Estado::Modrinth
            } else {
                Estado::NaoConferido
            };
            Checagem { arquivo, estado, motivo: perigo }
        })
        .collect();
    // Perigosos primeiro, depois os não conferidos.
    let ordem = |e: &Estado| match e {
        Estado::Perigoso => 0,
        Estado::NaoConferido => 1,
        Estado::Modrinth => 2,
        Estado::Ligeirinho => 3,
    };
    lista.sort_by(|a, b| ordem(&a.estado).cmp(&ordem(&b.estado)).then(a.arquivo.cmp(&b.arquivo)));
    Ok(lista)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Write;

    fn jar(caminho: &Path, entradas: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(caminho).unwrap());
        for (nome, dados) in entradas {
            z.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(dados).unwrap();
        }
        z.finish().unwrap();
    }

    const INFECTADA: &[u8] = b"\xca\xfe\xba\xbe...java/net/URLClassLoader...(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V...Utility...run";
    const NORMAL: &[u8] = b"\xca\xfe\xba\xbe...java/net/URLClassLoader...net/fabricmc/loader/api/ModInitializer";

    #[test]
    fn acha_fractureiser_e_nao_acusa_mod_normal() {
        let dir = tempfile::tempdir().unwrap();
        let bom = dir.path().join("bom.jar");
        let ruim = dir.path().join("ruim.jar");
        jar(&bom, &[("fabric.mod.json", b"{}"), ("a/B.class", NORMAL)]);
        jar(&ruim, &[("fabric.mod.json", b"{}"), ("dev/x/Mod.class", INFECTADA)]);
        assert!(verificar_jar(&bom).unwrap().is_none());
        assert!(verificar_jar(&ruim).unwrap().unwrap().contains("dev/x/Mod.class"));
    }

    #[test]
    fn acha_dentro_de_jar_embutido() {
        let dir = tempfile::tempdir().unwrap();
        let interno = dir.path().join("interno.jar");
        jar(&interno, &[("x/Y.class", INFECTADA)]);
        let externo = dir.path().join("externo.jar");
        jar(&externo, &[("META-INF/jars/interno.jar", &std::fs::read(&interno).unwrap())]);
        assert!(verificar_jar(&externo).unwrap().unwrap().contains("META-INF/jars/interno.jar"));
    }

    #[tokio::test]
    async fn pasta_sem_internet_marca_perigoso_e_nao_conferido() {
        let dir = tempfile::tempdir().unwrap();
        jar(&dir.path().join("bom.jar"), &[("a/B.class", NORMAL)]);
        jar(&dir.path().join("ruim.jar.disabled"), &[("a/C.class", INFECTADA)]);
        jar(&dir.path().join("ligeirinho.jar"), &[("a/D.class", NORMAL)]);
        std::fs::write(dir.path().join("leia.txt"), "x").unwrap();
        let http = reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap()).build().unwrap();
        let r = verificar_pasta(&http, dir.path(), "ligeirinho.jar").await.unwrap();
        let estados: Vec<(&str, &Estado)> = r.iter().map(|x| (x.arquivo.as_str(), &x.estado)).collect();
        assert_eq!(estados, vec![("ruim.jar.disabled", &Estado::Perigoso), ("bom.jar", &Estado::NaoConferido), ("ligeirinho.jar", &Estado::Ligeirinho)]);
    }
}
