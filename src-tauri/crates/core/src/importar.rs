//! Importar instâncias de outros launchers: Prism Launcher, MultiMC, CurseForge e o launcher oficial.
//!
//! Só lê as pastas dos outros launchers. Importar cria uma instância nova do Ligeirinho com a mesma
//! versão e loader e copia mods, resource packs, shaders, mundos, configs, opções e servidores.
//! Nada é apagado nem alterado na origem.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::instancias::{self, Instancia};
use crate::paths::Pastas;
use crate::{Erro, Resultado};

/// O que é copiado da pasta do jogo da origem (o resto, como logs e caches, fica para trás).
const COPIAR: [&str; 9] = ["mods", "resourcepacks", "shaderpacks", "saves", "config", "options.txt", "optionsof.txt", "servers.dat", "screenshots"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Encontrada {
    /// "Prism Launcher", "MultiMC", "CurseForge", "Minecraft oficial".
    pub launcher: String,
    pub nome: String,
    pub versao: String,
    /// `vanilla`, `fabric`, `forge`, ou o que o outro launcher usa (`quilt`, `neoforge`) quando não dá para importar.
    pub loader: String,
    /// Pasta do jogo na origem (a que tem `mods/`, `saves/`...).
    pub pasta: PathBuf,
    pub mods: usize,
    pub mundos: usize,
    /// Por que não dá para importar (loader que o Ligeirinho não instala).
    pub motivo: Option<String>,
}

fn contar(pasta: &Path) -> usize {
    std::fs::read_dir(pasta).map(|d| d.flatten().count()).unwrap_or(0)
}

fn encontrada(launcher: &str, nome: String, versao: String, loader: &str, pasta: PathBuf) -> Encontrada {
    let motivo = (!matches!(loader, "vanilla" | "fabric" | "forge")).then(|| format!("O Ligeirinho ainda não instala {loader}."));
    Encontrada {
        launcher: launcher.into(),
        nome,
        versao,
        loader: loader.into(),
        mods: contar(&pasta.join("mods")),
        mundos: contar(&pasta.join("saves")),
        pasta,
        motivo,
    }
}

// --- Prism Launcher e MultiMC --------------------------------------------

/// `instance.cfg` (INI sem seções que importem aqui): `name=...`.
fn nome_do_cfg(texto: &str) -> Option<String> {
    texto.lines().find_map(|l| l.strip_prefix("name=")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// `mmc-pack.json`: componentes com `uid` e `version`.
fn versao_e_loader_mmc(json: &serde_json::Value) -> Option<(String, &'static str)> {
    let comps = json.get("components")?.as_array()?;
    let uid = |u: &str| comps.iter().find(|c| c.get("uid").and_then(|x| x.as_str()) == Some(u));
    let versao = uid("net.minecraft")?.get("version")?.as_str()?.to_string();
    let loader = if uid("net.fabricmc.fabric-loader").is_some() {
        "fabric"
    } else if uid("net.minecraftforge").is_some() {
        "forge"
    } else if uid("net.neoforged").is_some() {
        "neoforge"
    } else if uid("org.quiltmc.quilt-loader").is_some() {
        "quilt"
    } else {
        "vanilla"
    };
    Some((versao, loader))
}

fn ler_mmc(launcher: &str, instancias: &Path) -> Vec<Encontrada> {
    let Ok(d) = std::fs::read_dir(instancias) else { return Vec::new() };
    d.flatten()
        .filter_map(|e| {
            let dir = e.path();
            let pack: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("mmc-pack.json")).ok()?).ok()?;
            let (versao, loader) = versao_e_loader_mmc(&pack)?;
            let nome = std::fs::read_to_string(dir.join("instance.cfg")).ok().and_then(|t| nome_do_cfg(&t)).unwrap_or_else(|| e.file_name().to_string_lossy().into());
            // Prism usa `minecraft/`; MultiMC antigo, `.minecraft/`.
            let jogo = [dir.join("minecraft"), dir.join(".minecraft")].into_iter().find(|p| p.is_dir()).unwrap_or(dir.join("minecraft"));
            Some(encontrada(launcher, nome, versao, loader, jogo))
        })
        .collect()
}

// --- CurseForge ----------------------------------------------------------

/// `minecraftinstance.json`: `name`, `gameVersion` e `baseModLoader.name` ("fabric-0.16.9", "forge-11.15.1.2318").
fn ler_curseforge(instancias: &Path) -> Vec<Encontrada> {
    let Ok(d) = std::fs::read_dir(instancias) else { return Vec::new() };
    d.flatten()
        .filter_map(|e| {
            let dir = e.path();
            let j: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("minecraftinstance.json")).ok()?).ok()?;
            let nome = j.get("name").and_then(|x| x.as_str()).map(str::to_string).unwrap_or_else(|| e.file_name().to_string_lossy().into());
            let versao = j.get("gameVersion").and_then(|x| x.as_str())?.to_string();
            let base = j.pointer("/baseModLoader/name").and_then(|x| x.as_str()).unwrap_or("");
            let loader = match base.split('-').next().unwrap_or("") {
                "" => "vanilla",
                "fabric" => "fabric",
                "forge" => "forge",
                "neoforge" => "neoforge",
                "quilt" => "quilt",
                _ => "desconhecido",
            };
            Some(encontrada("CurseForge", nome, versao, loader, dir))
        })
        .collect()
}

// --- Launcher oficial ----------------------------------------------------

/// `lastVersionId` do launcher oficial → (versão do jogo, loader).
/// "1.21.1", "fabric-loader-0.16.9-1.21.1", "1.8.9-forge1.8.9-11.15.1.2318-1.8.9", "quilt-loader-0.26.0-1.21.1".
fn versao_oficial(id: &str) -> Option<(String, &'static str)> {
    if let Some(resto) = id.strip_prefix("fabric-loader-") {
        return Some((resto.split_once('-')?.1.to_string(), "fabric"));
    }
    if let Some(resto) = id.strip_prefix("quilt-loader-") {
        return Some((resto.split_once('-')?.1.to_string(), "quilt"));
    }
    if id.starts_with("neoforge-") {
        return Some((String::new(), "neoforge"));
    }
    if let Some((mc, _)) = id.split_once("-forge") {
        return Some((mc.to_string(), "forge"));
    }
    // Só números e pontos: vanilla release. Snapshots e "latest-release" ficam de fora.
    (id.chars().all(|c| c.is_ascii_digit() || c == '.') && id.contains('.')).then(|| (id.to_string(), "vanilla"))
}

fn ler_oficial(minecraft: &Path) -> Vec<Encontrada> {
    let Ok(b) = std::fs::read(minecraft.join("launcher_profiles.json")) else { return Vec::new() };
    let Ok(j) = serde_json::from_slice::<serde_json::Value>(&b) else { return Vec::new() };
    let Some(perfis) = j.get("profiles").and_then(|p| p.as_object()) else { return Vec::new() };
    let mut lista: Vec<Encontrada> = perfis
        .values()
        .filter_map(|p| {
            let (versao, loader) = versao_oficial(p.get("lastVersionId")?.as_str()?)?;
            let pasta = p.get("gameDir").and_then(|x| x.as_str()).map(PathBuf::from).unwrap_or_else(|| minecraft.to_path_buf());
            let nome = p.get("name").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{versao} {loader}"));
            Some(encontrada("Minecraft oficial", nome, versao, loader, pasta))
        })
        .collect();
    lista.sort_by(|a, b| a.nome.cmp(&b.nome));
    lista
}

/// Onde cada launcher guarda as coisas neste sistema.
fn locais() -> Vec<(&'static str, PathBuf)> {
    let mut l = Vec::new();
    let dados = dirs::data_dir();
    let casa = dirs::home_dir();
    if let Some(d) = &dados {
        l.push(("prism", d.join("PrismLauncher/instances")));
        l.push(("multimc", d.join("multimc/instances")));
        l.push(("oficial", d.join(if cfg!(target_os = "macos") { "minecraft" } else { ".minecraft" })));
    }
    if let Some(c) = &casa {
        l.push(("prism", c.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances")));
        l.push(("oficial", c.join(".minecraft")));
        l.push(("curseforge", c.join("curseforge/minecraft/Instances")));
        l.push(("curseforge", c.join("Documents/curseforge/minecraft/Instances")));
    }
    l.dedup_by(|a, b| a.1 == b.1);
    l
}

/// Todas as instâncias que dá para ver nos outros launchers deste computador.
pub fn procurar() -> Vec<Encontrada> {
    let mut vistos = std::collections::HashSet::new();
    let mut lista = Vec::new();
    for (qual, caminho) in locais() {
        if !caminho.is_dir() || !vistos.insert(caminho.clone()) {
            continue;
        }
        lista.extend(match qual {
            "prism" => ler_mmc("Prism Launcher", &caminho),
            "multimc" => ler_mmc("MultiMC", &caminho),
            "curseforge" => ler_curseforge(&caminho),
            _ => ler_oficial(&caminho),
        });
    }
    lista
}

/// Copia recursivamente (hardlink não: a origem é de outro programa, que pode mexer nos arquivos).
fn copiar(de: &Path, para: &Path) -> Resultado<()> {
    if de.is_file() {
        if let Some(pai) = para.parent() {
            std::fs::create_dir_all(pai).map_err(|e| Erro::io(pai, e))?;
        }
        std::fs::copy(de, para).map_err(|e| Erro::io(de, e))?;
        return Ok(());
    }
    std::fs::create_dir_all(para).map_err(|e| Erro::io(para, e))?;
    for e in std::fs::read_dir(de).map_err(|e| Erro::io(de, e))?.flatten() {
        // Links simbólicos ficam de fora (podem apontar para fora da pasta).
        if e.file_type().is_ok_and(|t| t.is_symlink()) {
            continue;
        }
        copiar(&e.path(), &para.join(e.file_name()))?;
    }
    Ok(())
}

/// Cria a instância do Ligeirinho e copia o conteúdo. A versão deve ter sido validada antes
/// (`instancias::validar`), porque a lista de versões vem da internet.
pub fn importar(p: &Pastas, origem: &Encontrada) -> Resultado<Instancia> {
    if let Some(m) = &origem.motivo {
        return Err(Erro::Validacao(m.clone()));
    }
    let i = instancias::criar(p, &origem.nome, &origem.versao, &origem.loader, None)?;
    let destino = p.instancia(&i.id);
    let r = COPIAR.iter().map(|n| origem.pasta.join(n)).filter(|c| c.exists()).try_for_each(|c| copiar(&c, &destino.join(c.file_name().expect("nome"))));
    if let Err(e) = r {
        // Pela metade não serve: some com a instância nova.
        let _ = instancias::remover(p, &i.id);
        return Err(e);
    }
    Ok(i)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entende_as_versoes_do_launcher_oficial() {
        assert_eq!(versao_oficial("1.21.1"), Some(("1.21.1".into(), "vanilla")));
        assert_eq!(versao_oficial("fabric-loader-0.16.9-1.21.1"), Some(("1.21.1".into(), "fabric")));
        assert_eq!(versao_oficial("1.8.9-forge1.8.9-11.15.1.2318-1.8.9"), Some(("1.8.9".into(), "forge")));
        assert_eq!(versao_oficial("quilt-loader-0.26.0-1.21.1"), Some(("1.21.1".into(), "quilt")));
        assert_eq!(versao_oficial("latest-release"), None);
        assert_eq!(versao_oficial("24w14a"), None);
    }

    #[test]
    fn le_prism_e_curseforge() {
        let dir = tempfile::tempdir().unwrap();
        let prism = dir.path().join("prism");
        let inst = prism.join("Survival");
        std::fs::create_dir_all(inst.join("minecraft/mods")).unwrap();
        std::fs::write(inst.join("minecraft/mods/sodium.jar"), "x").unwrap();
        std::fs::write(inst.join("instance.cfg"), "[General]\nname=Survival da galera\n").unwrap();
        std::fs::write(
            inst.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.9"}]}"#,
        )
        .unwrap();
        let quilt = prism.join("Q");
        std::fs::create_dir_all(&quilt).unwrap();
        std::fs::write(quilt.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"org.quiltmc.quilt-loader"}]}"#).unwrap();
        let mut l = ler_mmc("Prism Launcher", &prism);
        l.sort_by(|a, b| a.nome.cmp(&b.nome));
        assert_eq!((l[1].nome.as_str(), l[1].versao.as_str(), l[1].loader.as_str(), l[1].mods), ("Survival da galera", "1.21.1", "fabric", 1));
        assert!(l[0].motivo.is_some());

        let cf = dir.path().join("cf/Pack");
        std::fs::create_dir_all(&cf).unwrap();
        std::fs::write(cf.join("minecraftinstance.json"), r#"{"name":"All the PvP","gameVersion":"1.8.9","baseModLoader":{"name":"forge-11.15.1.2318"}}"#).unwrap();
        let l = ler_curseforge(&dir.path().join("cf"));
        assert_eq!((l[0].nome.as_str(), l[0].loader.as_str()), ("All the PvP", "forge"));
    }

    #[test]
    fn importa_copiando_sem_mexer_na_origem() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path().join("ligeirinho"));
        let origem = dir.path().join("origem");
        std::fs::create_dir_all(origem.join("mods")).unwrap();
        std::fs::create_dir_all(origem.join("saves/Mundo/region")).unwrap();
        std::fs::create_dir_all(origem.join("logs")).unwrap();
        std::fs::write(origem.join("mods/a.jar"), "a").unwrap();
        std::fs::write(origem.join("saves/Mundo/level.dat"), "l").unwrap();
        std::fs::write(origem.join("options.txt"), "fov:1").unwrap();
        std::fs::write(origem.join("logs/latest.log"), "x").unwrap();
        let e = encontrada("Prism Launcher", "Minha".into(), "1.21.1".into(), "fabric", origem.clone());
        let i = importar(&p, &e).unwrap();
        let d = p.instancia(&i.id);
        assert!(d.join("mods/a.jar").is_file() && d.join("saves/Mundo/level.dat").is_file() && d.join("options.txt").is_file());
        assert!(!d.join("logs").exists());
        assert!(origem.join("mods/a.jar").is_file());
        assert_eq!((i.versao.as_str(), i.loader.as_str()), ("1.21.1", "fabric"));
    }
}
