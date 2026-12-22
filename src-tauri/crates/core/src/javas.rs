//! Os Javas instalados no computador e a escolha de qual Java abre cada instância.
//!
//! Por padrão vale o automático (`java.rs`: o da Mojang ou, sem ele, o do Adoptium) com o número
//! que a versão do jogo pede. O jogador pode apontar um Java próprio nas Configurações (um por
//! versão do Java) ou só para uma instância; o launcher sempre confere a versão dele e, se não
//! servir para a instância, avisa e usa o automático.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;

use crate::paths::Pastas;

/// Um Java achado no computador (ou escolhido pelo jogador).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JavaEncontrado {
    /// Executável (`java`, ou `javaw.exe` no Windows).
    pub caminho: String,
    /// Versão maior: 8, 17, 21, 25…
    pub maior: u32,
    /// Versão completa, como o próprio Java diz ("1.8.0_432", "21.0.5").
    pub versao: String,
    /// De quem é o build (Eclipse Adoptium, Oracle…), quando o Java diz.
    pub fornecedor: Option<String>,
    /// Onde foi achado: `JAVA_HOME`, `PATH`, `sistema` ou `ligeirinho` (baixado pelo launcher).
    pub origem: &'static str,
}

// --- Versão de um Java ----------------------------------------------------------------------

/// "1.8.0_432" → 8, "17.0.2" → 17, "21" → 21, "25-ea" → 25.
pub fn maior_da_versao(v: &str) -> Option<u32> {
    let v = v.trim().trim_matches('"');
    let numero = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok();
    let mut partes = v.split('.');
    let primeiro = numero(partes.next()?)?;
    if primeiro == 1 { partes.next().and_then(numero) } else { Some(primeiro) }.filter(|&m| (5..=99).contains(&m))
}

/// `JAVA_VERSION` e `IMPLEMENTOR` do arquivo `release` da pasta do Java.
fn ler_release(texto: &str) -> Option<(String, Option<String>)> {
    let valor = |chave: &str| {
        texto.lines().find_map(|l| l.strip_prefix(chave).and_then(|r| r.strip_prefix('=')).map(|r| r.trim().trim_matches('"').to_string()))
    };
    Some((valor("JAVA_VERSION").filter(|v| !v.is_empty())?, valor("IMPLEMENTOR").filter(|v| !v.is_empty())))
}

/// A versão na saída de `java -version` (`openjdk version "21.0.5" 2024-10-15`).
fn versao_do_comando(saida: &str) -> Option<String> {
    saida.lines().find_map(|l| {
        let resto = &l[l.find(" version \"")? + 10..];
        Some(resto[..resto.find('"')?].to_string())
    })
}

/// Pasta do Java (a de cima de `bin/`) de um executável.
fn pasta_do_java(exe: &Path) -> Option<&Path> {
    exe.parent().filter(|b| b.file_name().is_some_and(|n| n == "bin")).and_then(Path::parent)
}

/// No Windows, `java.exe` abre uma janela de console junto com o jogo: usa o `javaw.exe` do lado.
fn executavel(caminho: &Path) -> PathBuf {
    if caminho.is_dir() {
        let bin = caminho.join("bin").join(crate::platform::JAVA_BIN);
        let mac = caminho.join("Contents").join("Home").join("bin").join(crate::platform::JAVA_BIN);
        return if bin.is_file() || !mac.is_file() { bin } else { mac };
    }
    if cfg!(windows) && caminho.file_name().is_some_and(|n| n.eq_ignore_ascii_case("java.exe")) {
        let w = caminho.with_file_name("javaw.exe");
        if w.is_file() {
            return w;
        }
    }
    caminho.to_path_buf()
}

/// Parece um executável do Java (e não outro programa qualquer).
fn nome_de_java(caminho: &Path) -> bool {
    caminho.file_name().and_then(|n| n.to_str()).is_some_and(|n| matches!(n.to_ascii_lowercase().as_str(), "java" | "javaw" | "java.exe" | "javaw.exe"))
}

/// Roda `java -version`, sem travar se o Java não responder.
fn rodar_versao(exe: &Path) -> Option<String> {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("-version").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut filho = cmd.spawn().ok()?;
    let limite = Instant::now() + Duration::from_secs(5);
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < limite => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = filho.kill();
                let _ = filho.wait();
                return None;
            }
        }
    }
    let mut saida = String::new();
    std::io::Read::read_to_string(&mut filho.stderr.take()?, &mut saida).ok()?;
    versao_do_comando(&saida)
}

type Lido = Option<(u32, String, Option<String>)>;

/// Inspeções já feitas (por caminho e data do arquivo): rodar o Java custa ~100 ms.
fn cache_inspecao() -> &'static Mutex<HashMap<PathBuf, (Option<SystemTime>, Lido)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (Option<SystemTime>, Lido)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Versão de um Java: pelo arquivo `release` (rápido) ou rodando `java -version`.
fn ler_versao(exe: &Path) -> Lido {
    let data = std::fs::metadata(exe).and_then(|m| m.modified()).ok();
    if let Some((d, lido)) = cache_inspecao().lock().unwrap().get(exe)
        && *d == data
    {
        return lido.clone();
    }
    let pelo_release = pasta_do_java(exe).and_then(|p| std::fs::read_to_string(p.join("release")).ok()).and_then(|t| ler_release(&t));
    let lido = match pelo_release {
        Some((v, f)) => maior_da_versao(&v).map(|m| (m, v, f)),
        None => rodar_versao(exe).and_then(|v| maior_da_versao(&v).map(|m| (m, v, None))),
    };
    cache_inspecao().lock().unwrap().insert(exe.to_path_buf(), (data, lido.clone()));
    lido
}

/// Confere um Java escolhido pelo jogador (o executável ou a pasta dele).
pub fn inspecionar(caminho: &Path) -> Option<JavaEncontrado> {
    inspecionar_com_origem(caminho, "escolhido")
}

fn inspecionar_com_origem(caminho: &Path, origem: &'static str) -> Option<JavaEncontrado> {
    let exe = executavel(caminho);
    if !exe.is_file() || !nome_de_java(&exe) {
        return None;
    }
    let (maior, versao, fornecedor) = ler_versao(&exe)?;
    Some(JavaEncontrado { caminho: exe.display().to_string(), maior, versao, fornecedor, origem })
}

// --- Procurar no computador ---------------------------------------------------------------------

/// Subpastas de `pai` que são Javas (cada uma com `bin/java`).
fn filhas(pai: &Path, sufixo: &[&str]) -> Vec<PathBuf> {
    let Ok(d) = std::fs::read_dir(pai) else { return Vec::new() };
    d.flatten().map(|e| sufixo.iter().fold(e.path(), |p, s| p.join(s))).collect()
}

/// Onde os Javas costumam ficar em cada sistema.
fn candidatos() -> Vec<(PathBuf, &'static str)> {
    let mut l: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(home) = std::env::var_os("JAVA_HOME").filter(|h| !h.is_empty()) {
        l.push((PathBuf::from(home), "JAVA_HOME"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            l.push((d.join(crate::platform::JAVA_BIN), "PATH"));
        }
    }
    let casa = dirs::home_dir();
    let mut pastas: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for base in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(std::env::var_os) {
            let base = PathBuf::from(base);
            for marca in ["Java", "Eclipse Adoptium", "Eclipse Foundation", "AdoptOpenJDK", "Zulu", "Microsoft", "Amazon Corretto", "BellSoft", "Semeru", "ojdkbuild"] {
                pastas.extend(filhas(&base.join(marca), &[]));
            }
        }
    } else if cfg!(target_os = "macos") {
        for base in [PathBuf::from("/Library/Java/JavaVirtualMachines")].into_iter().chain(casa.iter().map(|c| c.join("Library/Java/JavaVirtualMachines"))) {
            pastas.extend(filhas(&base, &["Contents", "Home"]));
        }
        pastas.extend(filhas(Path::new("/opt/homebrew/opt"), &["libexec", "openjdk.jdk", "Contents", "Home"]));
    } else {
        for base in ["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt/java", "/opt/jdk", "/opt"] {
            pastas.extend(filhas(Path::new(base), &[]));
        }
    }
    if let Some(c) = &casa {
        for base in [c.join(".jdks"), c.join(".sdkman/candidates/java"), c.join(".asdf/installs/java")] {
            pastas.extend(filhas(&base, &[]));
        }
    }
    l.extend(pastas.into_iter().map(|p| (p, "sistema")));
    l
}

/// Os Javas que o próprio Ligeirinho baixou (`runtimes/`).
fn do_ligeirinho(pastas: &Pastas) -> Vec<(PathBuf, &'static str)> {
    filhas(&pastas.runtimes(), &[]).into_iter().filter(|p| p.join(".ligeirinho-runtime").is_file()).map(|p| (p, "ligeirinho")).collect()
}

fn procurar(lista: Vec<(PathBuf, &'static str)>) -> Vec<JavaEncontrado> {
    let mut vistos = std::collections::HashSet::new();
    let mut achados: Vec<JavaEncontrado> = Vec::new();
    for (caminho, origem) in lista {
        let exe = executavel(&caminho);
        // /usr/bin/java costuma ser link para um de /usr/lib/jvm: conta uma vez só.
        let real = std::fs::canonicalize(&exe).unwrap_or_else(|_| exe.clone());
        if !exe.is_file() || !vistos.insert(real) {
            continue;
        }
        if let Some(j) = inspecionar_com_origem(&exe, origem) {
            achados.push(j);
        }
    }
    achados.sort_by(|a, b| b.maior.cmp(&a.maior).then_with(|| a.caminho.cmp(&b.caminho)));
    achados
}

/// Lista guardada por alguns minutos: abrir as Configurações não procura tudo de novo.
fn cache_lista() -> &'static Mutex<Option<(Instant, Vec<JavaEncontrado>)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Vec<JavaEncontrado>)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

const VALIDADE: Duration = Duration::from_secs(300);

/// Os Javas do computador (e os baixados pelo Ligeirinho), do mais novo ao mais velho.
/// Bloqueia (lê pastas e pode rodar `java -version`): chame fora da thread da tela.
pub fn detectar(pastas: Option<&Pastas>, forcar: bool) -> Vec<JavaEncontrado> {
    if !forcar
        && let Some((quando, lista)) = cache_lista().lock().unwrap().as_ref()
        && quando.elapsed() < VALIDADE
    {
        return lista.clone();
    }
    let mut todos = pastas.map(do_ligeirinho).unwrap_or_default();
    todos.extend(candidatos());
    let lista = procurar(todos);
    *cache_lista().lock().unwrap() = Some((Instant::now(), lista.clone()));
    lista
}

/// Um Java do computador com exatamente a versão `maior` (para quando a Mojang não tem).
pub fn do_sistema(maior: u32) -> Option<JavaEncontrado> {
    detectar(None, false).into_iter().find(|j| j.maior == maior)
}

// --- Qual Java serve para a instância -------------------------------------------------------------

/// Versões do Java com que a instância abre: de `minimo` até `maximo` (sem teto = qualquer mais nova).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Faixa {
    pub minimo: u32,
    pub maximo: Option<u32>,
}

impl Faixa {
    pub fn aceita(&self, maior: u32) -> bool {
        maior >= self.minimo && self.maximo.is_none_or(|m| maior <= m)
    }
}

/// "1.16.5" → Some(16). As versões novas ("26.3") e os snapshots ficam sem.
fn versao_menor_do_jogo(versao: &str) -> Option<u32> {
    let mut p = versao.split('.');
    (p.next()? == "1").then(|| p.next()?.parse().ok()).flatten()
}

/// Java que uma versão do jogo pede, para quando o JSON dela ainda não foi baixado.
pub fn pedido_pela_versao(versao: &str) -> u32 {
    if let Some(menor) = versao_menor_do_jogo(versao) {
        let patch: u32 = versao.split('.').nth(2).and_then(|x| x.parse().ok()).unwrap_or(0);
        return match menor {
            0..=16 => 8,
            17 => 16,
            18 | 19 => 17,
            20 if patch < 5 => 17,
            _ => 21,
        };
    }
    // 26.1 em diante (o novo jeito de numerar) pede o Java 25; snapshots antigos, o 21.
    match versao.split('.').next().and_then(|x| x.parse::<u32>().ok()) {
        Some(ano) if ano >= 26 => 25,
        _ => 21,
    }
}

fn familia_forge(loader: &str) -> bool {
    matches!(loader, "forge" | "neoforge")
}

/// Quais versões do Java abrem a instância, pelo Java que a versão pede, pelo loader e pela versão.
/// Conservador: o que sabidamente quebra fica de fora (o Forge antigo só abre no Java 8, o Forge
/// 1.16.5 vai até o 16, o Forge 1.18–1.19 só no 17…).
pub fn faixa(pedido: u32, loader: &str, versao: &str) -> Faixa {
    let forge = familia_forge(loader);
    let menor = versao_menor_do_jogo(versao);
    let ate = |m| Faixa { minimo: pedido, maximo: Some(m) };
    let livre = Faixa { minimo: pedido, maximo: None };
    match pedido {
        0..=8 => match menor {
            Some(16) if forge => Faixa { minimo: 8, maximo: Some(16) },
            Some(13..=16) if !forge => Faixa { minimo: 8, maximo: Some(17) },
            _ => Faixa { minimo: 8, maximo: Some(8) },
        },
        9..=16 if forge => ate(17),
        17 if forge => match menor {
            Some(20) => ate(21),
            _ => ate(17),
        },
        18..=21 if forge => ate(21),
        _ => livre,
    }
}

/// Um Java escolhido que não serve (a tela mostra o porquê).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recusado {
    pub caminho: String,
    /// `None` = o arquivo não existe ou não é um Java.
    pub maior: Option<u32>,
}

/// O Java que vai abrir a instância.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "tipo")]
pub enum Escolha {
    /// O que o launcher baixa (Mojang ou Adoptium), com a versão pedida pelo jogo.
    Automatico {
        maior: u32,
        /// O Java escolhido pelo jogador que não serviu, se havia um.
        recusado: Option<Recusado>,
    },
    /// Um Java do jogador. `de`: `instancia` ou `global` (Configurações).
    Proprio { caminho: String, maior: u32, versao: String, de: &'static str },
}

impl Escolha {
    pub fn maior(&self) -> u32 {
        match self {
            Escolha::Automatico { maior, .. } | Escolha::Proprio { maior, .. } => *maior,
        }
    }
}

/// O Java próprio que vale: o da instância; senão, o das Configurações com o mesmo número do
/// pedido; senão, o das Configurações mais perto do pedido que esteja na faixa.
fn escolhido<'a>(pedido: u32, faixa: Faixa, da_instancia: Option<&'a str>, globais: &'a BTreeMap<u32, String>) -> Option<(&'a str, &'static str)> {
    if let Some(c) = da_instancia.filter(|c| !c.trim().is_empty()) {
        return Some((c, "instancia"));
    }
    let global = globais.get(&pedido).or_else(|| {
        globais.iter().filter(|(m, _)| faixa.aceita(**m)).min_by_key(|(m, _)| m.abs_diff(pedido)).map(|(_, c)| c)
    });
    global.filter(|c| !c.trim().is_empty()).map(|c| (c.as_str(), "global"))
}

/// Decide o Java da partida. `inspecionar` confere o Java escolhido (nos testes, sem rodar nada).
pub fn escolher(
    pedido: u32,
    faixa: Faixa,
    da_instancia: Option<&str>,
    globais: &BTreeMap<u32, String>,
    inspecionar: impl Fn(&Path) -> Option<JavaEncontrado>,
) -> Escolha {
    let Some((caminho, de)) = escolhido(pedido, faixa, da_instancia, globais) else {
        return Escolha::Automatico { maior: pedido, recusado: None };
    };
    match inspecionar(Path::new(caminho.trim())) {
        Some(j) if faixa.aceita(j.maior) => Escolha::Proprio { caminho: j.caminho, maior: j.maior, versao: j.versao, de },
        j => Escolha::Automatico { maior: pedido, recusado: Some(Recusado { caminho: caminho.to_string(), maior: j.map(|j| j.maior) }) },
    }
}

/// De onde vem o Java automático neste computador: `mojang` ou `adoptium` (sem o da Mojang).
pub fn fonte_automatica(pedido: u32) -> &'static str {
    match crate::platform::plataforma_java() {
        None => "adoptium",
        // A Mojang só tem o Java 8 para Linux 32 bits e nada de 8 para Windows ARM.
        Some("linux-i386") if pedido > 8 => "adoptium",
        Some("windows-arm64") if pedido <= 8 => "adoptium",
        Some(_) => "mojang",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_a_versao_maior() {
        for (v, m) in [("1.8.0_432", 8), ("\"17.0.2\"", 17), ("21", 21), ("25-ea", 25), ("11.0.25+9", 11), ("1.7.0_80", 7)] {
            assert_eq!(maior_da_versao(v), Some(m), "{v}");
        }
        assert_eq!(maior_da_versao("abc"), None);
        assert_eq!(maior_da_versao(""), None);
    }

    #[test]
    fn le_release_e_saida_do_java() {
        let r = "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.5\"\nOS_NAME=\"Linux\"\n";
        assert_eq!(ler_release(r), Some(("21.0.5".into(), Some("Eclipse Adoptium".into()))));
        assert_eq!(ler_release("JAVA_VERSION_DATE=\"x\""), None);
        let saida = "openjdk version \"1.8.0_432\"\nOpenJDK Runtime Environment (Temurin)(build 1.8.0_432-b06)\n";
        assert_eq!(versao_do_comando(saida).as_deref(), Some("1.8.0_432"));
        assert_eq!(versao_do_comando("java version \"25\" 2025-09-16 LTS"), Some("25".into()));
        assert_eq!(versao_do_comando("bash: java: comando não encontrado"), None);
    }

    #[test]
    fn inspeciona_pelo_release_sem_rodar() {
        let d = tempfile::tempdir().unwrap();
        crate::arquivos::escrever(d.path(), &[("jdk/release", b"JAVA_VERSION=\"17.0.13\"\n"), (&format!("jdk/bin/{}", crate::platform::JAVA_BIN), b"")]);
        let j = inspecionar(&d.path().join("jdk")).unwrap();
        assert_eq!((j.maior, j.versao.as_str()), (17, "17.0.13"));
        assert!(j.caminho.ends_with(crate::platform::JAVA_BIN));
        // Outro programa qualquer não vale.
        crate::arquivos::escrever(d.path(), &[("jdk/bin/firefox", b"")]);
        assert!(inspecionar(&d.path().join("jdk/bin/firefox")).is_none());
        assert!(inspecionar(&d.path().join("nada")).is_none());
        // A lista acha a pasta e não repete o mesmo Java.
        let l = procurar(vec![(d.path().join("jdk"), "sistema"), (d.path().join("jdk/bin").join(crate::platform::JAVA_BIN), "PATH")]);
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn java_pedido_pela_versao_do_jogo() {
        for (v, m) in [("1.7.10", 8), ("1.8.9", 8), ("1.12.2", 8), ("1.16.5", 8), ("1.17.1", 16), ("1.18.2", 17), ("1.20.4", 17), ("1.20.5", 21), ("1.21.1", 21), ("1.21.11", 21), ("26.1", 25), ("26.3", 25), ("25w14a", 21)] {
            assert_eq!(pedido_pela_versao(v), m, "{v}");
        }
    }

    #[test]
    fn faixa_pelo_loader_e_versao() {
        let f = |p, l, v| {
            let x = faixa(p, l, v);
            (x.minimo, x.maximo)
        };
        // Forge antigo: só Java 8.
        assert_eq!(f(8, "forge", "1.8.9"), (8, Some(8)));
        assert_eq!(f(8, "forge", "1.12.2"), (8, Some(8)));
        assert_eq!(f(8, "vanilla", "1.12.2"), (8, Some(8)));
        // Forge 1.16.5: do 8 ao 16. Fabric e vanilla 1.16 aguentam o 17.
        assert_eq!(f(8, "forge", "1.16.5"), (8, Some(16)));
        assert_eq!(f(8, "fabric", "1.16.5"), (8, Some(17)));
        assert_eq!(f(16, "forge", "1.17.1"), (16, Some(17)));
        assert_eq!(f(16, "fabric", "1.17.1"), (16, None));
        assert_eq!(f(17, "forge", "1.18.2"), (17, Some(17)));
        assert_eq!(f(17, "neoforge", "1.20.4"), (17, Some(21)));
        assert_eq!(f(17, "fabric", "1.20.1"), (17, None));
        assert_eq!(f(21, "neoforge", "1.21.1"), (21, Some(21)));
        assert_eq!(f(21, "quilt", "1.21.1"), (21, None));
        assert_eq!(f(25, "fabric", "26.3"), (25, None));
        assert_eq!(f(25, "neoforge", "26.1"), (25, None));
    }

    fn java(caminho: &str, maior: u32) -> JavaEncontrado {
        JavaEncontrado { caminho: caminho.into(), maior, versao: maior.to_string(), fornecedor: None, origem: "escolhido" }
    }

    /// Finge os Javas do computador: `/jdk<N>/bin/java` é o Java N.
    fn falso(p: &Path) -> Option<JavaEncontrado> {
        let s = p.to_str()?;
        let n = s.strip_prefix("/jdk")?.split('/').next()?.parse().ok()?;
        Some(java(s, n))
    }

    #[test]
    fn escolhe_o_java_com_prioridade_e_conferencia() {
        let sem: BTreeMap<u32, String> = BTreeMap::new();
        let f17 = faixa(17, "forge", "1.18.2");
        // Nada escolhido: automático.
        assert_eq!(escolher(17, f17, None, &sem, falso), Escolha::Automatico { maior: 17, recusado: None });
        // O da instância vale sobre o das Configurações.
        let globais = BTreeMap::from([(17, "/jdk17/bin/java".to_string()), (21, "/jdk21/bin/java".to_string()), (8, "/jdk8/bin/java".to_string())]);
        assert!(matches!(escolher(17, f17, None, &globais, falso), Escolha::Proprio { maior: 17, de: "global", .. }));
        let f = faixa(17, "fabric", "1.20.1");
        assert!(matches!(escolher(17, f, Some("/jdk21/bin/java"), &globais, falso), Escolha::Proprio { maior: 21, de: "instancia", .. }));
        // Java errado para a instância: avisa e usa o automático.
        let e = escolher(17, f17, Some("/jdk21/bin/java"), &globais, falso);
        assert_eq!(e, Escolha::Automatico { maior: 17, recusado: Some(Recusado { caminho: "/jdk21/bin/java".into(), maior: Some(21) }) });
        let e = escolher(8, faixa(8, "forge", "1.8.9"), Some("/sumiu/java"), &sem, falso);
        assert_eq!(e, Escolha::Automatico { maior: 8, recusado: Some(Recusado { caminho: "/sumiu/java".into(), maior: None }) });
        // Um "Java 17" das Configurações que na verdade é o 11: recusado.
        let mentira = BTreeMap::from([(17, "/jdk11/bin/java".to_string())]);
        assert!(matches!(escolher(17, f, None, &mentira, falso), Escolha::Automatico { recusado: Some(_), .. }));
        // 1.17 pede o 16: sem um "Java 16", vale o das Configurações mais perto que serve (o 17).
        assert!(matches!(escolher(16, faixa(16, "fabric", "1.17.1"), None, &globais, falso), Escolha::Proprio { maior: 17, .. }));
        // O Java 8 das Configurações não serve para o 1.18 e nem é tentado.
        let so8 = BTreeMap::from([(8, "/jdk8/bin/java".to_string())]);
        assert_eq!(escolher(17, f17, None, &so8, falso), Escolha::Automatico { maior: 17, recusado: None });
        // Caminho vazio = automático.
        assert_eq!(escolher(17, f17, Some("  "), &sem, falso), Escolha::Automatico { maior: 17, recusado: None });
    }

    #[test]
    #[ignore = "procura os Javas deste computador de verdade"]
    fn detecta_os_javas_deste_pc() {
        let inicio = Instant::now();
        let l = detectar(None, true);
        println!("{l:#?}\nem {:?}", inicio.elapsed());
        assert!(l.iter().all(|j| j.maior >= 5 && Path::new(&j.caminho).is_file()));
        // A segunda vez vem do cache.
        let inicio = Instant::now();
        assert_eq!(detectar(None, false), l);
        assert!(inicio.elapsed() < Duration::from_millis(50));
    }
}
