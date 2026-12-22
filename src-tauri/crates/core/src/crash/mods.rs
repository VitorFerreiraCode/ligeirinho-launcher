//! Índice dos mods de uma instância para o Crash Doctor: de cada jar em `mods/`, os ids, nome,
//! versão, para que loader ele é, as configs de mixin e as raízes de pacote das classes (para
//! achar de que jar é uma linha do stack trace). Ler um jar é abrir o diretório do zip; o
//! resultado fica em memória por (caminho, tamanho, data), então o segundo crash é instantâneo.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Para que loader o jar foi feito (pelos arquivos de descrição que ele traz).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoaderJar {
    Fabric,
    Quilt,
    /// `META-INF/mods.toml`: Forge 1.13+ (e NeoForge até a 1.20.4).
    Forge,
    /// `META-INF/neoforge.mods.toml`: NeoForge 1.20.5+.
    NeoForge,
    /// `mcmod.info`: Forge até a 1.12.
    ForgeAntigo,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ModJar {
    /// Nome no disco (com `.disabled`, se desligado).
    pub arquivo: String,
    pub ativo: bool,
    /// Ids do mod (o primeiro é o principal).
    pub ids: Vec<String>,
    /// Ids que ele também "fornece" (`provides` do Fabric/Quilt).
    pub fornece: Vec<String>,
    pub nome: Option<String>,
    pub versao: Option<String>,
    pub loaders: Vec<LoaderJar>,
    /// Arquivos de config de mixin (`sodium.mixins.json`).
    pub mixins: Vec<String>,
    /// Raízes de pacote das classes, com ponto (`me.jellysquid.mods.sodium`).
    pub pacotes: Vec<String>,
}

impl ModJar {
    pub fn id(&self) -> Option<&str> {
        self.ids.first().map(String::as_str)
    }
    /// Nome para mostrar: o do mod, o id ou o arquivo.
    pub fn nome_visivel(&self) -> String {
        self.nome.clone().or_else(|| self.id().map(str::to_string)).unwrap_or_else(|| self.arquivo.clone())
    }
    pub fn tem_id(&self, id: &str) -> bool {
        self.ids.iter().chain(&self.fornece).any(|i| i.eq_ignore_ascii_case(id))
    }
    /// Arquivo sem o `.disabled`.
    pub fn arquivo_base(&self) -> &str {
        self.arquivo.strip_suffix(".disabled").unwrap_or(&self.arquivo)
    }
}

/// Pacotes que não são de mod nenhum: Java, o jogo, os loaders e bibliotecas comuns. Uma linha do
/// stack trace nesses pacotes não aponta culpado, e um jar que traz classes neles (o OptiFine traz
/// `net.minecraft`) não fica dono deles.
pub(crate) const PACOTES_DE_FORA: &[&str] = &[
    "java.", "javax.", "jdk.", "sun.", "com.sun.", "net.minecraft.", "com.mojang.", "net.fabricmc.", "org.quiltmc.",
    "net.minecraftforge.", "net.neoforged.", "cpw.mods.", "org.spongepowered.", "com.llamalad7.mixinextras.", "org.lwjgl.",
    "io.netty.", "com.google.", "org.apache.", "it.unimi.", "org.objectweb.", "kotlin.", "kotlinx.", "scala.", "org.slf4j.",
    "oshi.", "org.joml.", "com.electronwill.", "org.jline.", "joptsimple.", "net.jodah.", "com.ibm.icu.", "org.openjdk.",
    "com.github.benmanes.", "paulscode.", "org.jetbrains.", "MC_BOOTSTRAP", "fudge.notenoughcrashes.", "LZMA.", "org.yaml.",
    "org.json.", "javassist.", "net.java.", "org.w3c.", "org.xml.", "de.oceanlabs.", "com.typesafe.", "akka.",
];

pub(crate) fn pacote_de_fora(classe: &str) -> bool {
    PACOTES_DE_FORA.iter().any(|p| classe.starts_with(p))
}

/// Uma entrada de cache: tamanho e data do arquivo quando foi lido.
type Entrada = (u64, SystemTime, Arc<ModJar>);
static CACHE: Mutex<Option<HashMap<PathBuf, Entrada>>> = Mutex::new(None);

/// Todos os jars de `mods/` (ligados e desligados), em ordem de nome.
pub(crate) fn indexar(pasta_mods: &Path) -> Vec<Arc<ModJar>> {
    let Ok(entradas) = std::fs::read_dir(pasta_mods) else { return Vec::new() };
    let mut arquivos: Vec<(PathBuf, String, u64, SystemTime)> = entradas
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().into_owned();
            let base = nome.strip_suffix(".disabled").unwrap_or(&nome).to_ascii_lowercase();
            let meta = e.metadata().ok()?;
            (meta.is_file() && base.ends_with(".jar") && !nome.starts_with('.')).then(|| (e.path(), nome, meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
        })
        .collect();
    arquivos.sort_by(|a, b| a.1.cmp(&b.1));
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    arquivos
        .into_iter()
        .map(|(caminho, nome, tamanho, data)| {
            if let Some((t, d, m)) = cache.get(&caminho)
                && *t == tamanho
                && *d == data
                && m.arquivo == nome
            {
                return m.clone();
            }
            let m = Arc::new(ler_jar(&caminho, &nome));
            cache.insert(caminho, (tamanho, data, m.clone()));
            m
        })
        .collect()
}

/// Lê o que interessa de um jar. Jar quebrado vira um mod só com o nome do arquivo.
pub(crate) fn ler_jar(caminho: &Path, arquivo: &str) -> ModJar {
    let mut m = ModJar { arquivo: arquivo.to_string(), ativo: !arquivo.ends_with(".disabled"), ..Default::default() };
    let Ok(f) = std::fs::File::open(caminho) else { return m };
    let Ok(mut zip) = zip::ZipArchive::new(f) else { return m };
    let nomes: Vec<String> = zip.file_names().map(str::to_string).collect();
    let mut ler = |nome: &str| -> Option<String> {
        let mut e = zip.by_name(nome).ok()?;
        let mut s = String::new();
        e.by_ref().take(1024 * 1024).read_to_string(&mut s).ok()?;
        Some(s)
    };
    if let Some(v) = ler("fabric.mod.json").and_then(|t| json_tolerante(&t)) {
        m.loaders.push(LoaderJar::Fabric);
        do_fabric(&mut m, &v);
    }
    if let Some(v) = ler("quilt.mod.json").and_then(|t| json_tolerante(&t)) {
        m.loaders.push(LoaderJar::Quilt);
        do_quilt(&mut m, &v);
    }
    if let Some(t) = ler("META-INF/neoforge.mods.toml") {
        m.loaders.push(LoaderJar::NeoForge);
        do_toml(&mut m, &t);
    }
    if let Some(t) = ler("META-INF/mods.toml") {
        m.loaders.push(LoaderJar::Forge);
        do_toml(&mut m, &t);
    }
    if let Some(v) = ler("mcmod.info").and_then(|t| json_tolerante(&t)) {
        m.loaders.push(LoaderJar::ForgeAntigo);
        do_mcmod(&mut m, &v);
    }
    // Forge lista as configs de mixin no MANIFEST.MF.
    if let Some(t) = ler("META-INF/MANIFEST.MF") {
        for l in t.lines() {
            if let Some(v) = l.strip_prefix("MixinConfigs:") {
                m.mixins.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
            }
        }
    }
    for n in &nomes {
        if !n.contains('/') && n.ends_with(".json") && n.to_ascii_lowercase().contains("mixin") && !n.contains("refmap") {
            m.mixins.push(n.clone());
        }
    }
    m.mixins.sort();
    m.mixins.dedup();
    m.ids.dedup();
    m.pacotes = raizes(&nomes);
    m
}

/// O `mcmod.info` de muitos mods velhos tem quebra de linha crua dentro de texto: troca por espaço.
fn json_tolerante(t: &str) -> Option<serde_json::Value> {
    serde_json::from_str(t).ok().or_else(|| serde_json::from_str(&t.replace(['\n', '\r', '\t'], " ")).ok())
}

fn texto(v: &serde_json::Value, chave: &str) -> Option<String> {
    v.get(chave).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty() && !s.contains("${")).map(str::to_string)
}

fn mixins_json(v: Option<&serde_json::Value>, m: &mut ModJar) {
    let lista = match v {
        Some(serde_json::Value::Array(l)) => l.clone(),
        Some(outro) => vec![outro.clone()],
        None => return,
    };
    for x in lista {
        let nome = x.as_str().map(str::to_string).or_else(|| texto(&x, "config"));
        m.mixins.extend(nome);
    }
}

fn do_fabric(m: &mut ModJar, v: &serde_json::Value) {
    m.ids.extend(texto(v, "id"));
    m.nome = m.nome.take().or_else(|| texto(v, "name"));
    m.versao = m.versao.take().or_else(|| texto(v, "version"));
    if let Some(l) = v.get("provides").and_then(|p| p.as_array()) {
        m.fornece.extend(l.iter().filter_map(|x| x.as_str().map(str::to_string)));
    }
    mixins_json(v.get("mixins"), m);
}

fn do_quilt(m: &mut ModJar, v: &serde_json::Value) {
    if let Some(q) = v.get("quilt_loader") {
        m.ids.extend(texto(q, "id"));
        m.versao = m.versao.take().or_else(|| texto(q, "version"));
        m.nome = m.nome.take().or_else(|| q.get("metadata").and_then(|x| texto(x, "name")));
        if let Some(l) = q.get("provides").and_then(|p| p.as_array()) {
            m.fornece.extend(l.iter().filter_map(|x| x.as_str().map(str::to_string).or_else(|| texto(x, "id"))));
        }
    }
    mixins_json(v.get("mixin"), m);
}

/// `mods.toml` sem biblioteca de TOML: só as chaves simples das seções `[[mods]]` e `[[mixins]]`.
fn do_toml(m: &mut ModJar, t: &str) {
    let mut secao = "";
    // Só o primeiro `[[mods]]` dá nome e versão.
    let mut quantos = 0;
    for l in t.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            secao = if l.starts_with("[[mods]]") {
                quantos += 1;
                "mods"
            } else if l.starts_with("[[mixins]]") {
                "mixins"
            } else {
                "outra"
            };
            continue;
        }
        let Some((chave, valor)) = l.split_once('=') else { continue };
        let Some(valor) = valor_toml(valor) else { continue };
        match (secao, chave.trim()) {
            ("mods", "modId") => m.ids.push(valor),
            ("mods", "displayName") if quantos == 1 && m.nome.is_none() => m.nome = Some(valor),
            ("mods", "version") if quantos == 1 && m.versao.is_none() => m.versao = Some(valor),
            ("mixins", "config") => m.mixins.push(valor),
            _ => {}
        }
    }
}

/// `"texto" # comentário` → `texto`. Valores com `${...}` (preenchidos no build) não servem.
fn valor_toml(v: &str) -> Option<String> {
    let v = v.trim();
    let aspas = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let resto = &v[1..];
    let fim = resto.find(aspas)?;
    Some(resto[..fim].trim().to_string()).filter(|s| !s.is_empty() && !s.contains("${"))
}

fn do_mcmod(m: &mut ModJar, v: &serde_json::Value) {
    let lista = v.as_array().or_else(|| v.get("modList").and_then(|l| l.as_array()));
    for (i, x) in lista.into_iter().flatten().enumerate() {
        m.ids.extend(texto(x, "modid"));
        if i == 0 {
            m.nome = m.nome.take().or_else(|| texto(x, "name"));
            m.versao = m.versao.take().or_else(|| texto(x, "version"));
        }
    }
}

/// Raízes de pacote das classes do jar: `a/b/C.class` e `a/b/c/D.class` dão só `a.b`. Pacotes
/// de Java, do jogo e de bibliotecas (ver [`PACOTES_DE_FORA`]) ficam de fora.
fn raizes(nomes: &[String]) -> Vec<String> {
    let mut pastas: Vec<String> = nomes
        .iter()
        .filter(|n| n.ends_with(".class") && !n.starts_with("META-INF/"))
        .filter_map(|n| n.rsplit_once('/').map(|(p, _)| p.replace('/', ".")))
        .collect();
    pastas.sort();
    pastas.dedup();
    let mut raizes: Vec<String> = Vec::new();
    for p in pastas {
        if pacote_de_fora(&format!("{p}.")) {
            continue;
        }
        if !raizes.iter().any(|r| p == *r || p.starts_with(&format!("{r}."))) {
            raizes.push(p);
        }
    }
    raizes
}

/// Versão do jogo `1.x.y` → `x` (26.1 e afins → 100).
pub(crate) fn menor_do_jogo(versao: &str) -> u32 {
    let mut partes = versao.split('.');
    match (partes.next(), partes.next()) {
        (Some("1"), Some(m)) => m.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0),
        _ => 100,
    }
}

/// O jar não serve para esta instância (loader errado ou feito para outra geração do Forge).
/// Jars sem descrição nenhuma são bibliotecas e passam.
pub(crate) fn loader_errado(m: &ModJar, loader: &str, versao: &str) -> bool {
    use LoaderJar::*;
    if m.loaders.is_empty() {
        return false;
    }
    let moderno = menor_do_jogo(versao) >= 13;
    let serve = |l: &LoaderJar| match (loader, l) {
        ("fabric", Fabric) => true,
        ("quilt", Fabric | Quilt) => true,
        ("forge", Forge) => moderno,
        ("forge", ForgeAntigo) => !moderno,
        ("neoforge", Forge | NeoForge) => true,
        _ => false,
    };
    matches!(loader, "fabric" | "quilt" | "forge" | "neoforge") && !m.loaders.iter().any(serve)
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use std::io::Write;

    pub(crate) fn jar(caminho: &Path, entradas: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(caminho).unwrap());
        for (nome, dados) in entradas {
            z.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(dados.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn le_fabric_forge_neoforge_quilt_e_mcmod() {
        let d = tempfile::tempdir().unwrap();
        let mods = d.path();
        jar(&mods.join("sodium.jar"), &[
            ("fabric.mod.json", r#"{"id":"sodium","name":"Sodium","version":"0.5.8","provides":["indium-compat"],"mixins":["sodium.mixins.json",{"config":"sodium-extra.mixins.json","environment":"client"}]}"#),
            ("me/jellysquid/mods/sodium/client/SodiumClientMod.class", ""),
            ("me/jellysquid/mods/sodium/client/render/Foo.class", ""),
            ("net/caffeinemc/mods/sodium/api/Api.class", ""),
            ("net/minecraft/client/Patch.class", ""),
        ]);
        jar(&mods.join("create-1.20.1.jar"), &[
            ("META-INF/mods.toml", "modLoader=\"javafml\"\n[[mods]] # o mod\nmodId=\"create\" # id\nversion=\"${file.jarVersion}\"\ndisplayName='Create'\n[[dependencies.create]]\nmodId=\"forge\"\n"),
            ("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\nMixinConfigs: create.mixins.json, flywheel.mixins.json\n"),
            ("com/simibubi/create/Create.class", ""),
        ]);
        jar(&mods.join("jei-neo.jar.disabled"), &[("META-INF/neoforge.mods.toml", "[[mods]]\nmodId=\"jei\"\nversion=\"19.0\"\n[[mixins]]\nconfig=\"jei.mixins.json\"\n")]);
        jar(&mods.join("qsl.jar"), &[("quilt.mod.json", r#"{"quilt_loader":{"id":"qsl","version":"7.0","metadata":{"name":"QSL"}},"mixin":"qsl.mixins.json"}"#)]);
        jar(&mods.join("old.jar"), &[("mcmod.info", "[{\"modid\":\"oldmod\",\"name\":\"Old\nMod\",\"version\":\"1.0\"},{\"modid\":\"oldcore\"}]")]);
        std::fs::write(mods.join("quebrado.jar"), b"nao e zip").unwrap();
        std::fs::write(mods.join("leia-me.txt"), b"x").unwrap();

        let lista = indexar(mods);
        let nomes: Vec<&str> = lista.iter().map(|m| m.arquivo.as_str()).collect();
        assert_eq!(nomes, ["create-1.20.1.jar", "jei-neo.jar.disabled", "old.jar", "qsl.jar", "quebrado.jar", "sodium.jar"]);
        let s = &lista[5];
        assert_eq!((s.id(), s.nome.as_deref(), s.versao.as_deref()), (Some("sodium"), Some("Sodium"), Some("0.5.8")));
        assert!(s.tem_id("indium-compat") && s.loaders == [LoaderJar::Fabric]);
        assert_eq!(s.mixins, ["sodium-extra.mixins.json", "sodium.mixins.json"]);
        assert_eq!(s.pacotes, ["me.jellysquid.mods.sodium.client", "net.caffeinemc.mods.sodium.api"]);
        let c = &lista[0];
        assert_eq!((c.id(), c.nome.as_deref(), c.versao.as_deref()), (Some("create"), Some("Create"), None));
        assert_eq!(c.mixins, ["create.mixins.json", "flywheel.mixins.json"]);
        assert_eq!(c.pacotes, ["com.simibubi.create"]);
        let j = &lista[1];
        assert!(!j.ativo && j.loaders == [LoaderJar::NeoForge] && j.mixins == ["jei.mixins.json"] && j.versao.as_deref() == Some("19.0"));
        assert_eq!(lista[2].ids, ["oldmod", "oldcore"]);
        assert_eq!(lista[3].nome.as_deref(), Some("QSL"));
        assert!(lista[4].ids.is_empty() && lista[4].nome_visivel() == "quebrado.jar");

        // Mesmo arquivo, mesmo tamanho e data: vem do cache (o mesmo Arc).
        let de_novo = indexar(mods);
        assert!(Arc::ptr_eq(&lista[5], &de_novo[5]));
    }

    #[test]
    fn sabe_quando_o_jar_e_de_outro_loader() {
        let com = |l: Vec<LoaderJar>| ModJar { loaders: l, ..Default::default() };
        use LoaderJar::*;
        assert!(loader_errado(&com(vec![Forge]), "fabric", "1.20.1"));
        assert!(!loader_errado(&com(vec![Fabric]), "quilt", "1.20.1"));
        assert!(loader_errado(&com(vec![Forge]), "forge", "1.8.9"));
        assert!(loader_errado(&com(vec![ForgeAntigo]), "forge", "1.20.1"));
        assert!(!loader_errado(&com(vec![ForgeAntigo]), "forge", "1.12.2"));
        assert!(!loader_errado(&com(vec![Forge]), "neoforge", "1.20.1"));
        assert!(loader_errado(&com(vec![NeoForge]), "forge", "1.20.4"));
        assert!(!loader_errado(&com(vec![Fabric, Forge]), "forge", "1.20.1"));
        assert!(!loader_errado(&com(vec![]), "fabric", "1.20.1"));
        assert!(!loader_errado(&com(vec![Forge]), "vanilla", "1.20.1"));
    }
}
