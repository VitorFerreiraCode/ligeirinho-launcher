//! JSON de versão (`client.json`): a descrição da Mojang de como baixar e iniciar uma versão.
//! Loaders (Fabric, Forge) usam o mesmo formato com `inheritsFrom`, veja [`VersionInfo::merge_onto`].
//!
//! Portado de `meta/version.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel e colaboradores),
//! com comentários traduzidos e mensagens de erro próprias.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{Erro, Resultado};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    pub inherits_from: Option<String>,
    pub main_class: Option<String>,
    /// Até a 1.12.2: uma string só, no lugar de `arguments`.
    pub minecraft_arguments: Option<String>,
    pub arguments: Option<Arguments>,
    pub asset_index: Option<AssetIndexRef>,
    pub assets: Option<String>,
    pub downloads: Option<VersionDownloads>,
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    pub logging: Option<Logging>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        match self {
            Self::One(s) => std::slice::from_ref(s).iter(),
            Self::Many(v) => v.iter(),
        }
        .map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    pub version: Option<String>,
}

/// Flags contra as quais `rules.features` é avaliado.
#[derive(Debug, Clone, Copy, Default)]
pub struct Features {
    pub demo_user: bool,
    pub custom_resolution: bool,
    /// Entrar direto num servidor (`--quickPlayMultiplayer`, a partir da 1.20).
    pub quick_play_multiplayer: bool,
}

impl Features {
    fn get(&self, name: &str) -> bool {
        match name {
            "is_demo_user" => self.demo_user,
            "has_custom_resolution" => self.custom_resolution,
            "is_quick_play_multiplayer" => self.quick_play_multiplayer,
            // Outros modos de Quick Play ainda não são usados.
            _ => false,
        }
    }
}

impl Rule {
    fn matches(&self, features: &Features) -> bool {
        let os_ok = self.os.as_ref().is_none_or(OsRule::matches_host);
        let features_ok = self
            .features
            .as_ref()
            .is_none_or(|f| f.iter().all(|(name, want)| features.get(name) == *want));
        os_ok && features_ok
    }
}

impl OsRule {
    /// `name` é `windows`, `linux` ou `osx`; `arch: "x86"` quer dizer 32 bits.
    fn matches_host(&self) -> bool {
        if self.name.as_deref().is_some_and(|n| n != crate::platform::MOJANG_OS) {
            return false;
        }
        if let Some(arch) = self.arch.as_deref() {
            let host = if cfg!(target_arch = "x86") { "x86" } else { std::env::consts::ARCH };
            if arch != host {
                return false;
            }
        }
        // Único caso nos dados da Mojang: `^10\.` (Windows 10 ou mais novo).
        // Só suportamos Windows 10+, então sempre vale; outros padrões contam como "não vale".
        self.version.as_deref().is_none_or(|v| v == r"^10\." && cfg!(windows))
    }
}

/// Semântica da Mojang: sem regras, permitido; com regras, vale a última que combinar.
pub fn rules_allow(rules: &[Rule], features: &Features) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule.matches(features) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<Artifact>,
    /// Servidor dedicado (não existe em versões muito antigas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    /// Repositório Maven, quando não há `downloads` (Fabric, Quilt, Forge antigo).
    pub url: Option<String>,
    /// Formato antigo de natives (até a 1.18): sistema → classifier.
    pub natives: Option<HashMap<String, String>>,
    pub extract: Option<Extract>,
    pub rules: Option<Vec<Rule>>,
}

/// `group:artifact:version[:classifier][@ext]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MavenCoord {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub ext: String,
}

impl MavenCoord {
    pub fn parse(name: &str) -> Resultado<Self> {
        let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
        let parts: Vec<&str> = coords.split(':').collect();
        let safe = |s: &str| {
            !s.is_empty()
                && !s.contains("..")
                && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        };
        if !(3..=4).contains(&parts.len()) || !parts.iter().all(|p| safe(p)) || !safe(ext) {
            return Err(Erro::Validacao(format!("coordenada de biblioteca inválida: {name}")));
        }
        Ok(Self {
            group: parts[0].into(),
            artifact: parts[1].into(),
            version: parts[2].into(),
            classifier: parts.get(3).map(|s| (*s).into()),
            ext: ext.into(),
        })
    }

    /// Caminho relativo no layout Maven, sempre com `/`.
    pub fn path(&self) -> String {
        let classifier = self.classifier.as_ref().map(|c| format!("-{c}")).unwrap_or_default();
        format!(
            "{}/{}/{}/{}-{}{}.{}",
            self.group.replace('.', "/"),
            self.artifact,
            self.version,
            self.artifact,
            self.version,
            classifier,
            self.ext
        )
    }

    /// Chave para remover duplicatas ao juntar com `inheritsFrom`.
    fn dedupe_key(&self) -> (String, String, Option<String>) {
        (self.group.clone(), self.artifact.clone(), self.classifier.clone())
    }
}

/// O que de fato é preciso de uma biblioteca.
#[derive(Debug, Clone)]
pub struct ResolvedLibrary {
    /// Caminho relativo a `libraries/`.
    pub path: String,
    /// Vazio quando o arquivo nasce localmente (Forge: extraído do instalador) — veja [`Self::is_local`].
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// Entra no classpath.
    pub on_classpath: bool,
    /// Precisa ser extraída na pasta de natives (formato antigo).
    pub extract: Option<Extract>,
}

impl ResolvedLibrary {
    /// Sem URL não há o que baixar; o arquivo já precisa existir.
    pub fn is_local(&self) -> bool {
        self.url.is_empty()
    }
}

const DEFAULT_LIBRARY_REPO: &str = "https://libraries.minecraft.net/";

impl Library {
    pub fn resolve(&self, features: &Features) -> Resultado<Vec<ResolvedLibrary>> {
        if let Some(rules) = &self.rules
            && !rules_allow(rules, features)
        {
            return Ok(Vec::new());
        }

        let coord = MavenCoord::parse(&self.name)?;
        let mut out = Vec::new();

        // Formato novo (1.19+): natives são entradas próprias; as regras só conhecem o sistema,
        // a arquitetura vem no classifier.
        if let Some(classifier) = &coord.classifier
            && classifier.starts_with("natives-")
            && classifier != host_natives_classifier()
        {
            return Ok(out);
        }

        let downloads = self.downloads.as_ref();
        let is_native_only = self.natives.is_some() && downloads.is_some_and(|d| d.artifact.is_none());

        if !is_native_only {
            match downloads.and_then(|d| d.artifact.as_ref()) {
                Some(a) => out.push(ResolvedLibrary {
                    path: checked_rel_path(a.path.clone().unwrap_or_else(|| coord.path()))?,
                    url: a.url.clone(),
                    sha1: a.sha1.clone(),
                    size: a.size,
                    on_classpath: true,
                    extract: None,
                }),
                // Sem `downloads`: monta a URL com o repositório + caminho Maven.
                None if downloads.is_none() => {
                    let base = self.url.as_deref().unwrap_or(DEFAULT_LIBRARY_REPO);
                    let base = if base.ends_with('/') { base.to_owned() } else { format!("{base}/") };
                    out.push(ResolvedLibrary {
                        path: coord.path(),
                        url: format!("{base}{}", coord.path()),
                        sha1: None,
                        size: None,
                        on_classpath: true,
                        extract: None,
                    });
                }
                None => {}
            }
        }

        if let Some(natives) = &self.natives
            && let Some(template) = natives.get(crate::platform::MOJANG_OS)
        {
            let bits = if cfg!(target_pointer_width = "64") { "64" } else { "32" };
            let classifier = template.replace("${arch}", bits);
            if let Some(a) = downloads.and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&classifier)) {
                let fallback = MavenCoord { classifier: Some(classifier.clone()), ..coord.clone() }.path();
                out.push(ResolvedLibrary {
                    path: checked_rel_path(a.path.clone().unwrap_or(fallback))?,
                    url: a.url.clone(),
                    sha1: a.sha1.clone(),
                    size: a.size,
                    on_classpath: false,
                    extract: Some(self.extract.clone().unwrap_or_default()),
                });
            }
        }

        Ok(out)
    }
}

fn host_natives_classifier() -> &'static str {
    crate::platform::classifier_natives()
}

/// Caminhos vindos de JSONs de terceiros não podem sair de `libraries/`.
fn checked_rel_path(path: String) -> Resultado<String> {
    let bad = path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..");
    if bad {
        Err(Erro::Validacao(format!("caminho de biblioteca inseguro: {path}")))
    } else {
        Ok(path)
    }
}

impl VersionInfo {
    /// Coloca `self` (filho, ex.: perfil do Fabric) por cima de `parent` (vanilla).
    pub fn merge_onto(self, parent: VersionInfo) -> VersionInfo {
        let mut seen = std::collections::HashSet::new();
        let mut libraries = Vec::with_capacity(self.libraries.len() + parent.libraries.len());
        // Filho primeiro: com o mesmo group:artifact, vale a versão do loader. Entradas que não valem
        // neste sistema saem antes; senão, na 1.14–1.18, o LWJGL 3.2.1 só de macOS tomaria o lugar do 3.2.2.
        let applies = |lib: &Library| lib.rules.as_deref().is_none_or(|r| rules_allow(r, &Features::default()));
        for lib in self.libraries.into_iter().chain(parent.libraries).filter(applies) {
            // Versões antigas listam o mesmo LWJGL duas vezes (jar e natives); a de natives não é duplicata.
            let key = MavenCoord::parse(&lib.name).map(|c| (c.dedupe_key(), lib.natives.is_some())).ok();
            if key.is_none_or(|k| seen.insert(k)) {
                libraries.push(lib);
            }
        }

        let arguments = match (parent.arguments, self.arguments) {
            (Some(mut p), Some(c)) => {
                p.game.extend(c.game);
                p.jvm.extend(c.jvm);
                Some(p)
            }
            (p, c) => c.or(p),
        };

        VersionInfo {
            id: self.id,
            inherits_from: None,
            main_class: self.main_class.or(parent.main_class),
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
            arguments,
            asset_index: self.asset_index.or(parent.asset_index),
            assets: self.assets.or(parent.assets),
            downloads: self.downloads.or(parent.downloads),
            java_version: self.java_version.or(parent.java_version),
            libraries,
            // O Forge escreve `"logging": {}` vazio; isso não pode apagar a configuração de log da Mojang.
            logging: self.logging.filter(|l| l.client.is_some()).or(parent.logging),
            kind: self.kind.or(parent.kind),
        }
    }
}
