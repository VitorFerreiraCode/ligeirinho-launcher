//! Instâncias: as duas prontas (PvP clássico e Mais recente) e as criadas pelo jogador.
//!
//! Cada instância criada tem a pasta `instancias/<id>/` com `instancia-ligeirinho.json`
//! (nome, versão, loader). As prontas vivem no código e não podem ser apagadas.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::Pastas;
use crate::{Erro, Resultado};

const ARQUIVO: &str = "instancia-ligeirinho.json";

/// Forge antigo que o núcleo sabe instalar (instalador legado, 1.7–1.12.2).
pub const VERSOES_FORGE: [&str; 3] = ["1.12.2", "1.8.9", "1.7.10"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modpack {
    /// Projeto no Modrinth, quando veio de lá.
    pub projeto: Option<String>,
    pub versao: String,
    pub nome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instancia {
    pub id: String,
    pub nome: String,
    pub versao: String,
    /// `vanilla`, `fabric` ou `forge`.
    pub loader: String,
    #[serde(default)]
    pub descricao: String,
    /// Uma das duas prontas: não dá para renomear nem apagar.
    #[serde(default)]
    pub fixa: bool,
    #[serde(default)]
    pub criada_em: Option<String>,
    #[serde(default)]
    pub modpack: Option<Modpack>,
}

fn fixas() -> [Instancia; 2] {
    let f = |id: &str, nome: &str, versao: &str, loader: &str, descricao: &str| Instancia {
        id: id.into(),
        nome: nome.into(),
        versao: versao.into(),
        loader: loader.into(),
        descricao: descricao.into(),
        fixa: true,
        criada_em: None,
        modpack: None,
    };
    [
        f("pvp-classico", "PvP clássico", "1.8.9", "forge", "Ligeirinho Client com seus mods Forge de PvP."),
        f("mais-recente", "Mais recente", "26.3", "fabric", "A versão nova do jogo, com o Boost de desempenho."),
    ]
}

fn pasta_raiz(p: &Pastas) -> PathBuf {
    p.raiz.join("instancias")
}

fn ler(pasta: &Path) -> Option<Instancia> {
    let bytes = std::fs::read(pasta.join(ARQUIVO)).ok()?;
    serde_json::from_slice::<Instancia>(&bytes).ok()
}

fn gravar(p: &Pastas, i: &Instancia) -> Resultado<()> {
    let pasta = p.instancia(&i.id);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    let json = serde_json::to_vec_pretty(i).map_err(|e| Erro::Validacao(e.to_string()))?;
    let destino = pasta.join(ARQUIVO);
    std::fs::write(&destino, json).map_err(|e| Erro::io(&destino, e))
}

/// As prontas primeiro, depois as criadas (mais novas primeiro).
pub fn listar(p: &Pastas) -> Vec<Instancia> {
    let mut lista: Vec<Instancia> = fixas().into();
    let mut proprias: Vec<Instancia> = std::fs::read_dir(pasta_raiz(p))
        .map(|d| d.flatten().filter_map(|e| ler(&e.path())).filter(|i| !lista.iter().any(|f| f.id == i.id)).collect())
        .unwrap_or_default();
    proprias.sort_by(|a, b| b.criada_em.cmp(&a.criada_em));
    lista.extend(proprias);
    lista
}

pub fn achar(p: &Pastas, id: &str) -> Option<Instancia> {
    if !id_seguro(id) {
        return None;
    }
    fixas().into_iter().find(|i| i.id == id).or_else(|| ler(&p.instancia(id)))
}

fn id_seguro(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// "Survival da Galera!" → "survival-da-galera" (sem acento), único na pasta.
fn gerar_id(p: &Pastas, nome: &str) -> String {
    let mut base = String::new();
    for c in nome.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if !base.ends_with('-') && !base.is_empty() {
            base.push('-');
        }
    }
    let base: String = base.trim_end_matches('-').chars().take(40).collect();
    let base = if base.is_empty() { "instancia".to_string() } else { base };
    let ocupado = |id: &str| fixas().iter().any(|f| f.id == id) || p.instancia(id).exists();
    if !ocupado(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !ocupado(id)).expect("sempre acha um id livre")
}

fn nome_valido(nome: &str) -> Resultado<String> {
    let nome = nome.trim();
    if nome.is_empty() || nome.chars().count() > 40 {
        return Err(Erro::Validacao("O nome precisa ter de 1 a 40 caracteres.".into()));
    }
    Ok(nome.to_string())
}

/// Confere o par versão + loader com o que o núcleo sabe instalar.
pub fn validar(loader: &str, versao: &str, disponiveis: &[String]) -> Resultado<()> {
    if !matches!(loader, "vanilla" | "fabric" | "forge") {
        return Err(Erro::Validacao("Loader desconhecido.".into()));
    }
    if !disponiveis.iter().any(|v| v == versao) {
        return Err(Erro::Validacao(format!("A versão {versao} não está disponível com esse loader.")));
    }
    Ok(())
}

pub fn criar(p: &Pastas, nome: &str, versao: &str, loader: &str, modpack: Option<Modpack>) -> Resultado<Instancia> {
    let nome = nome_valido(nome)?;
    let i = Instancia {
        id: gerar_id(p, &nome),
        nome,
        versao: versao.into(),
        loader: loader.into(),
        descricao: String::new(),
        fixa: false,
        criada_em: Some(chrono::Utc::now().to_rfc3339()),
        modpack,
    };
    gravar(p, &i)?;
    Ok(i)
}

fn editavel(p: &Pastas, id: &str) -> Resultado<Instancia> {
    let i = achar(p, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))?;
    if i.fixa {
        return Err(Erro::Validacao("As instâncias prontas do Ligeirinho não podem ser renomeadas nem apagadas. Duplique para ter uma sua.".into()));
    }
    Ok(i)
}

pub fn renomear(p: &Pastas, id: &str, nome: &str) -> Resultado<Instancia> {
    let mut i = editavel(p, id)?;
    i.nome = nome_valido(nome)?;
    gravar(p, &i)?;
    Ok(i)
}

pub fn remover(p: &Pastas, id: &str) -> Resultado<()> {
    editavel(p, id)?;
    let pasta = p.instancia(id);
    std::fs::remove_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))
}

/// Pastas que não vão para a cópia: geradas pelo jogo e grandes.
const NAO_COPIAR: [&str; 4] = ["logs", "crash-reports", ".fabric", "screenshots"];

fn copiar_pasta(de: &Path, para: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(para)?;
    for entrada in std::fs::read_dir(de)? {
        let entrada = entrada?;
        let nome = entrada.file_name();
        let tipo = entrada.file_type()?;
        if tipo.is_symlink() {
            continue;
        }
        if tipo.is_dir() {
            if NAO_COPIAR.iter().any(|n| nome == *n) {
                continue;
            }
            copiar_pasta(&entrada.path(), &para.join(&nome))?;
        } else {
            std::fs::copy(entrada.path(), para.join(&nome))?;
        }
    }
    Ok(())
}

/// Copia mods, configurações e mundos para uma instância nova. Duplicar uma pronta gera uma sua.
pub fn duplicar(p: &Pastas, id: &str) -> Resultado<Instancia> {
    let orig = achar(p, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))?;
    let nome: String = format!("{} (cópia)", orig.nome).chars().take(40).collect();
    let nova = criar(p, &nome, &orig.versao, &orig.loader, orig.modpack.clone())?;
    let de = p.instancia(&orig.id);
    if de.is_dir() {
        let para = p.instancia(&nova.id);
        copiar_pasta(&de, &para).map_err(|e| Erro::io(&para, e))?;
        // A cópia levou o arquivo da original; grava o da nova por cima.
        gravar(p, &nova)?;
        // O mod do Ligeirinho é instalado pelo launcher só na instância pronta.
        let _ = std::fs::remove_file(para.join("mods").join("ligeirinho.jar"));
    }
    Ok(nova)
}

// --- Versões disponíveis ------------------------------------------------------

#[derive(Deserialize)]
struct JogoFabric {
    version: String,
    stable: bool,
}

/// Versões que dá para criar com cada loader (só lançamentos, mais novas primeiro).
pub async fn versoes(http: &reqwest::Client, loader: &str) -> Resultado<Vec<String>> {
    match loader {
        "forge" => Ok(VERSOES_FORGE.iter().map(|v| v.to_string()).collect()),
        "fabric" => {
            let l: Vec<JogoFabric> = crate::net::json(http, "https://meta.fabricmc.net/v2/versions/game").await?;
            Ok(l.into_iter().filter(|v| v.stable).map(|v| v.version).collect())
        }
        "vanilla" => {
            let m = crate::meta::manifest::buscar(http).await?;
            Ok(m.versions.into_iter().filter(|v| v.tipo == "release").map(|v| v.id).collect())
        }
        _ => Err(Erro::Validacao("Loader desconhecido.".into())),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cria_renomeia_duplica_e_remove() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        let i = criar(&p, "Survival da Galera!", "26.3", "fabric", None).unwrap();
        assert_eq!(i.id, "survival-da-galera");
        let i2 = criar(&p, "Survival da Galera", "26.3", "fabric", None).unwrap();
        assert_eq!(i2.id, "survival-da-galera-2");

        std::fs::create_dir_all(p.instancia(&i.id).join("mods")).unwrap();
        std::fs::write(p.instancia(&i.id).join("mods/a.jar"), b"x").unwrap();
        std::fs::create_dir_all(p.instancia(&i.id).join("logs")).unwrap();
        let c = duplicar(&p, &i.id).unwrap();
        assert_eq!(c.nome, "Survival da Galera! (cópia)");
        assert!(p.instancia(&c.id).join("mods/a.jar").is_file());
        assert!(!p.instancia(&c.id).join("logs").exists());
        assert_eq!(achar(&p, &c.id).unwrap().nome, c.nome);

        renomear(&p, &i.id, "Mundo novo").unwrap();
        assert_eq!(achar(&p, &i.id).unwrap().nome, "Mundo novo");
        let lista = listar(&p);
        assert_eq!(lista.len(), 5);
        assert!(lista[0].fixa && lista[1].fixa);

        assert!(remover(&p, "pvp-classico").is_err());
        assert!(renomear(&p, "mais-recente", "x").is_err());
        remover(&p, &i.id).unwrap();
        assert!(achar(&p, &i.id).is_none());
        assert!(achar(&p, "../fora").is_none());
    }

    #[test]
    fn duplicar_pronta_vira_sua_sem_o_mod_do_ligeirinho() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        std::fs::create_dir_all(p.instancia("pvp-classico").join("mods")).unwrap();
        std::fs::write(p.instancia("pvp-classico").join("mods/ligeirinho.jar"), b"x").unwrap();
        std::fs::write(p.instancia("pvp-classico").join("mods/outro.jar"), b"x").unwrap();
        let c = duplicar(&p, "pvp-classico").unwrap();
        assert!(!c.fixa && c.loader == "forge" && c.versao == "1.8.9");
        assert!(!p.instancia(&c.id).join("mods/ligeirinho.jar").exists());
        assert!(p.instancia(&c.id).join("mods/outro.jar").exists());
    }

    #[test]
    fn valida_loader_e_versao() {
        let v = vec!["1.21.1".to_string()];
        assert!(validar("fabric", "1.21.1", &v).is_ok());
        assert!(validar("fabric", "1.2", &v).is_err());
        assert!(validar("quilt", "1.21.1", &v).is_err());
        assert!(nome_valido("   ").is_err());
    }
}
