//! Crash Doctor: lê o crash report e os logs da partida e aponta o que derrubou o jogo (qual mod,
//! que dependência falta, memória, Java, driver), com as linhas que provam e o que fazer.
//!
//! As regras vão da mais certeira para a mais vaga; a primeira que acha algo decide. Tudo é busca
//! de texto simples, sem regex: roda em milissegundos mesmo com log grande.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::mods::{self, ModJar};

/// O tipo do problema. A tela monta o texto (traduzido) a partir dele.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Problema {
    /// Um mod deu erro (stack trace, "Suspected Mods", erro na fase de carregamento).
    ModComErro,
    /// Mixin de um mod falhou ao aplicar.
    Mixin,
    DependenciaFaltando,
    /// Um mod pede outra versão de outro mod (ou do loader).
    VersaoDeMod,
    /// O mod é para outra versão do Minecraft.
    VersaoDoJogo,
    /// Dois mods que não funcionam juntos.
    Incompativeis,
    Duplicado,
    /// Jar de outro loader (Forge numa instância Fabric etc.) ou de outra geração do Forge.
    LoaderErrado,
    MemoriaPouca,
    /// O Java não conseguiu reservar a memória pedida.
    MemoriaDemais,
    JavaErrado,
    DriverDeVideo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confianca {
    Alta,
    Media,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModCulpado {
    pub nome: String,
    pub id: Option<String>,
    /// Nome do jar em `mods/` (com `.disabled`, se já estiver desligado). `None`: não achou o jar.
    pub arquivo: Option<String>,
    pub versao: Option<String>,
    pub ativo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostico {
    pub problema: Problema,
    pub confianca: Confianca,
    /// Os mods em que mexer, o principal primeiro.
    pub culpados: Vec<ModCulpado>,
    /// O que falta ou o que é pedido: dependências, versão do jogo, fabricante da placa.
    #[serde(default)]
    pub requisitos: Vec<String>,
    /// Java que o jogo ou o mod precisa.
    #[serde(default)]
    pub java: Option<u32>,
    /// Linhas do crash report/log que mostram o problema (já limpas por `logs::ler`).
    #[serde(default)]
    pub evidencias: Vec<String>,
    /// O que fazer, em pt-BR (a tela traduz pelo `problema`; isto vai no relatório).
    pub sugestao: String,
}

/// O que o doutor lê.
pub(crate) struct Entrada<'a> {
    pub relatorio: Option<&'a str>,
    /// `latest.log`, `debug.log`, a saída do processo e o `hs_err` juntos.
    pub log: &'a str,
    pub loader: &'a str,
    pub versao: &'a str,
    pub mods: &'a [Arc<ModJar>],
}

const MAX_EVIDENCIAS: usize = 6;

pub(crate) fn diagnosticar(e: &Entrada) -> Option<Diagnostico> {
    let linhas: Vec<&str> = e.relatorio.unwrap_or("").lines().chain(e.log.lines()).collect();
    let regras: [fn(&Entrada, &[&str]) -> Option<Achado>; 10] = [
        java_errado,
        dependencias,
        duplicado_no_log,
        mixin,
        erro_ao_carregar,
        memoria,
        driver,
        pelo_stack_trace,
        duplicado_na_pasta,
        loader_errado,
    ];
    let a = regras.iter().find_map(|r| r(e, &linhas))?;
    Some(a.fechar(e))
}

/// Resultado de uma regra, antes de achar os jars e escrever a sugestão.
struct Achado {
    problema: Problema,
    confianca: Confianca,
    /// (id, nome visto no log) ou o jar já achado.
    culpados: Vec<Quem>,
    requisitos: Vec<String>,
    java: Option<u32>,
    evidencias: Vec<String>,
}

enum Quem {
    Id(String, Option<String>),
    Jar(Arc<ModJar>),
}

impl Achado {
    fn novo(problema: Problema, confianca: Confianca) -> Self {
        Achado { problema, confianca, culpados: Vec::new(), requisitos: Vec::new(), java: None, evidencias: Vec::new() }
    }
    fn prova(mut self, linha: &str) -> Self {
        self.provar(linha);
        self
    }
    fn provar(&mut self, linha: &str) {
        let l = super::cortar(linha.trim(), 300);
        if !l.is_empty() && !self.evidencias.contains(&l) && self.evidencias.len() < MAX_EVIDENCIAS {
            self.evidencias.push(l);
        }
    }
    fn por_id(&mut self, id: &str, nome: Option<&str>) {
        self.culpados.push(Quem::Id(id.to_string(), nome.map(str::to_string)));
    }
    fn requer(&mut self, r: &str) {
        let r = r.trim().to_string();
        if !r.is_empty() && !self.requisitos.contains(&r) {
            self.requisitos.push(r);
        }
    }

    fn fechar(self, e: &Entrada) -> Diagnostico {
        let mut culpados: Vec<ModCulpado> = Vec::new();
        for q in self.culpados {
            let c = match q {
                Quem::Jar(m) => do_jar(&m),
                Quem::Id(id, nome) => match achar_jar(e.mods, &id) {
                    Some(m) => do_jar(&m),
                    None => ModCulpado { nome: nome.unwrap_or_else(|| id.clone()), id: Some(id), arquivo: None, versao: None, ativo: true },
                },
            };
            // Duplicado traz o mesmo id em arquivos diferentes: aí conta o arquivo.
            if !culpados.iter().any(|x| x.arquivo.is_some() && x.arquivo == c.arquivo || x.arquivo.is_none() && c.arquivo.is_none() && x.id == c.id) {
                culpados.push(c);
            }
        }
        let sugestao = sugestao(self.problema, &culpados, &self.requisitos, self.java, e.versao);
        Diagnostico { problema: self.problema, confianca: self.confianca, culpados, requisitos: self.requisitos, java: self.java, evidencias: self.evidencias, sugestao }
    }
}

fn do_jar(m: &ModJar) -> ModCulpado {
    ModCulpado { nome: m.nome_visivel(), id: m.id().map(str::to_string), arquivo: Some(m.arquivo.clone()), versao: m.versao.clone(), ativo: m.ativo }
}

/// O jar com este id (o ligado primeiro).
fn achar_jar(mods: &[Arc<ModJar>], id: &str) -> Option<Arc<ModJar>> {
    let com_id = || mods.iter().filter(|m| m.tem_id(id));
    com_id().find(|m| m.ativo).or_else(|| com_id().next()).cloned()
}

fn lista(nomes: &[String]) -> String {
    match nomes {
        [] => String::new(),
        [um] => um.clone(),
        [inicio @ .., ultimo] => format!("{} e {ultimo}", inicio.join(", ")),
    }
}

/// A sugestão em pt-BR (a tela tem a mesma lógica com `t()`).
pub(crate) fn sugestao(p: Problema, culpados: &[ModCulpado], requisitos: &[String], java: Option<u32>, versao: &str) -> String {
    let nomes: Vec<String> = culpados.iter().map(|c| c.nome.clone()).collect();
    let x = if nomes.is_empty() { "o mod".to_string() } else { lista(&nomes) };
    let primeiro = nomes.first().cloned().unwrap_or_else(|| "o mod".into());
    let req = lista(requisitos);
    let varios = nomes.len() > 1;
    let (precisa, e_de) = if varios { ("precisam", "são") } else { ("precisa", "é") };
    match p {
        Problema::ModComErro => format!("Desative {primeiro} e tente de novo. Se o jogo abrir, atualize {primeiro} ou avise o autor."),
        Problema::Mixin => format!("{primeiro} não combina com esta versão do jogo ou com outro mod. Atualize {primeiro} ou desative e tente de novo."),
        Problema::DependenciaFaltando => format!("Instale {req}, que {x} {precisa}."),
        Problema::VersaoDeMod => format!("Atualize {x}: precisa de outra versão de {req}."),
        Problema::VersaoDoJogo => format!("{x} {e_de} de outra versão do Minecraft. Troque por uma versão para {versao} ou desative."),
        Problema::Incompativeis => format!("{x} não funcionam juntos. Remova um dos dois."),
        Problema::Duplicado => format!("{primeiro} está instalado mais de uma vez. Remova um dos arquivos."),
        Problema::LoaderErrado => format!("{x} {e_de} de outro loader ou de outra versão do jogo. Desative e instale a versão certa."),
        Problema::MemoriaPouca => "O jogo ficou sem memória. Aumente a memória da instância.".into(),
        Problema::MemoriaDemais => "O Java não conseguiu reservar a memória pedida. Diminua a memória da instância ou feche outros programas.".into(),
        Problema::JavaErrado => match (java, culpados.is_empty()) {
            (Some(j), false) => format!("{primeiro} precisa do Java {j}: deve ser de outra versão do jogo. Troque ou desative."),
            (Some(j), true) => format!("Este jogo precisa do Java {j}. Escolha o Java {j} nas configurações da instância."),
            (None, _) => "A versão do Java não serve para este jogo. Use o Java automático da instância.".into(),
        },
        Problema::DriverDeVideo if req.is_empty() => "O driver de vídeo falhou. Atualize o driver da placa de vídeo.".into(),
        Problema::DriverDeVideo => format!("O driver de vídeo ({req}) falhou. Atualize o driver da placa de vídeo."),
    }
}

// --- Leitura de texto ------------------------------------------------------

/// Caracteres de um id de mod.
fn id_valido(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn primeiro_id(s: &str) -> &str {
    let s = s.trim_start();
    let fim = s.find(|c: char| !id_valido(c)).unwrap_or(s.len());
    s[..fim].trim_end_matches('.')
}

/// `'Nome' (id) resto` → (nome, id, resto). Aceita o que vem antes do primeiro `'`.
fn nome_e_id(s: &str) -> Option<(String, String, &str)> {
    let a = s.find('\'')?;
    let resto = &s[a + 1..];
    let fecha = resto.find("' (")?;
    let nome = resto[..fecha].to_string();
    let depois = &resto[fecha + 3..];
    let f = depois.find(')')?;
    let id = depois[..f].trim().to_string();
    (!id.is_empty() && id.chars().all(id_valido)).then_some((nome, id, &depois[f + 1..]))
}

/// Valor entre aspas simples depois de `rotulo` (`Mod ID: 'geckolib'`).
fn entre_aspas<'a>(l: &'a str, rotulo: &str) -> Option<&'a str> {
    let i = l.find(rotulo)? + rotulo.len();
    let resto = l[i..].trim_start().strip_prefix('\'')?;
    Some(&resto[..resto.find('\'')?])
}

fn nivel_baixo(l: &str) -> bool {
    l.contains("/INFO]") || l.contains("/WARN]") || l.contains("/DEBUG]") || l.contains("[INFO]") || l.contains("[WARN]")
}

// --- Regras ----------------------------------------------------------------

/// `UnsupportedClassVersionError` (diz a versão da classe), ASM sem suporte à classe nova, e o
/// Forge antigo num Java novo (`AppClassLoader cannot be cast to URLClassLoader`).
fn java_errado(e: &Entrada, linhas: &[&str]) -> Option<Achado> {
    for l in linhas {
        let (java, classe) = if l.contains("UnsupportedClassVersionError") {
            let i = l.find("class file version ")? + "class file version ".len();
            let major: u32 = l[i..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
            let classe = l.find(" has been compiled").map(|f| l[..f].rsplit([' ', ':']).next().unwrap_or("").replace('/', "."));
            (major.checked_sub(44)?, classe)
        } else if let Some(i) = l.find("Unsupported class file major version ") {
            let n: u32 = primeiro_id(&l[i + 37..]).parse().ok()?;
            (n.checked_sub(44)?, None)
        } else if l.contains("AppClassLoader cannot be cast to") && l.contains("URLClassLoader") {
            (8, None)
        } else {
            continue;
        };
        let mut a = Achado::novo(Problema::JavaErrado, Confianca::Alta).prova(l);
        a.java = Some(java);
        if let Some(m) = classe.as_deref().and_then(|c| jar_da_classe(e.mods, c)) {
            a.culpados.push(Quem::Jar(m));
        }
        return Some(a);
    }
    None
}

/// Fabric/Quilt ("Mod 'X' (x) requires ..."), Forge/NeoForge 1.13+ ("Mod ID: 'y', Requested by:
/// 'x'") e Forge até a 1.12 (`MissingModsException`). Quando há vários tipos, vale o mais grave.
fn dependencias(_: &Entrada, linhas: &[&str]) -> Option<Achado> {
    let mut achados: Vec<(Problema, String, Option<String>, Vec<(String, String)>, String, Option<u32>)> = Vec::new();
    for (n, l) in linhas.iter().enumerate() {
        if let Some(d) = dep_fabric(l) {
            achados.push(d);
        } else if let (Some(dep), Some(quem)) = (entre_aspas(l, "Mod ID:"), entre_aspas(l, "Requested by:")) {
            let atual = entre_aspas(l, "Actual version:").unwrap_or("");
            let pedido = entre_aspas(l, "Expected range:").unwrap_or("");
            let p = match dep {
                _ if atual.contains("MISSING") => Problema::DependenciaFaltando,
                "minecraft" => Problema::VersaoDoJogo,
                _ => Problema::VersaoDeMod,
            };
            let req = if p == Problema::VersaoDoJogo { pedido.to_string() } else { dep.to_string() };
            achados.push((p, quem.to_string(), None, vec![(req, String::new())], l.to_string(), None));
        } else if let Some(i) = l.find("MissingModsException: Mod ") {
            let resto = &l[i + 26..];
            let quem = primeiro_id(resto);
            let nome = resto.find('(').and_then(|a| resto[a + 1..].split(')').next()).map(str::to_string);
            let dep = resto.find("requires [").map(|r| primeiro_id(resto[r + 10..].split('@').next().unwrap_or(""))).unwrap_or("");
            if !quem.is_empty() && !dep.is_empty() {
                achados.push((Problema::DependenciaFaltando, quem.to_string(), nome, vec![(dep.to_string(), String::new())], l.to_string(), None));
            }
        } else if let Some(dep) = l.trim().strip_prefix("Currently, ").and_then(|r| r.strip_suffix(" is not installed")) {
            // NeoForge na tela de erro: "Mod x requires y 1.0 or above" / "Currently, y is not installed".
            let antes = n.checked_sub(1).map(|i| linhas[i].trim()).unwrap_or("");
            if let Some(r) = antes.strip_prefix("Mod ") {
                achados.push((Problema::DependenciaFaltando, primeiro_id(r).to_string(), None, vec![(dep.to_string(), String::new())], format!("{antes} {l}"), None));
            }
        }
    }
    let ordem = [Problema::JavaErrado, Problema::DependenciaFaltando, Problema::VersaoDoJogo, Problema::Incompativeis, Problema::VersaoDeMod];
    let p = ordem.into_iter().find(|p| achados.iter().any(|a| a.0 == *p))?;
    let mut a = Achado::novo(p, Confianca::Alta);
    // A mesma dependência pode vir como `fabric-api` e como 'Fabric API' (fabric-api).
    let mut vistas: Vec<&str> = Vec::new();
    for (_, quem, nome, deps, linha, java) in achados.iter().filter(|x| x.0 == p) {
        a.por_id(quem, nome.as_deref());
        for (dep, id_dep) in deps {
            let chave = if id_dep.is_empty() { dep.as_str() } else { id_dep.as_str() };
            if p == Problema::Incompativeis {
                a.por_id(id_dep, Some(dep));
            } else if p != Problema::JavaErrado && !vistas.contains(&chave) {
                vistas.push(chave);
                a.requer(dep);
            }
        }
        a.java = a.java.or(*java);
        a.provar(linha);
    }
    Some(a)
}

type DepFabric = (Problema, String, Option<String>, Vec<(String, String)>, String, Option<u32>);

/// Uma linha "Mod 'X' (x) 1.0 requires ..." / "is incompatible with ..." do Fabric/Quilt.
fn dep_fabric(l: &str) -> Option<DepFabric> {
    let i = l.find("Mod '")?;
    let (nome, id, resto) = nome_e_id(&l[i..])?;
    if let Some(r) = resto.find(" requires ") {
        let pedido = &resto[r + 10..];
        let pedido = pedido.split(", ").next().unwrap_or(pedido);
        let alvo = pedido.rfind(" of ").map_or(pedido, |o| &pedido[o + 4..]);
        let alvo = alvo.strip_prefix("mod ").unwrap_or(alvo);
        let (dep_nome, dep_id) = match nome_e_id(alvo) {
            Some((n, i, _)) => (n, i),
            None => (primeiro_id(alvo).to_string(), primeiro_id(alvo).to_string()),
        };
        if dep_id.is_empty() {
            return None;
        }
        let versao_pedida = pedido.strip_prefix("version ").map(|v| v.split(" of ").next().unwrap_or("").to_string());
        let (p, req, java) = match dep_id.as_str() {
            _ if resto.contains("missing") => (Problema::DependenciaFaltando, dep_nome, None),
            "java" => (Problema::JavaErrado, String::new(), versao_pedida.as_deref().and_then(|v| primeiro_id(v).split('.').next()?.parse().ok())),
            "minecraft" => (Problema::VersaoDoJogo, versao_pedida.unwrap_or_default(), None),
            _ => (Problema::VersaoDeMod, dep_nome, None),
        };
        return Some((p, id, Some(nome), vec![(req, dep_id)], l.to_string(), java));
    }
    let r = resto.find(" is incompatible with ").or_else(|| resto.find(" breaks "))?;
    let alvo = &resto[r..];
    let (dep_nome, dep_id, _) = nome_e_id(alvo)?;
    Some((Problema::Incompativeis, id, Some(nome), vec![(dep_nome, dep_id)], l.to_string(), None))
}

/// O loader disse que há mod repetido (Forge: "Found duplicate mods", Fabric: "duplicate").
fn duplicado_no_log(e: &Entrada, linhas: &[&str]) -> Option<Achado> {
    let mut a = Achado::novo(Problema::Duplicado, Confianca::Alta);
    let mut ids: Vec<String> = Vec::new();
    let mut arquivos: Vec<String> = Vec::new();
    for l in linhas {
        let baixo = l.to_ascii_lowercase();
        let fala = baixo.contains("duplicate") && baixo.contains("mod") || l.contains("from mod files:");
        if !fala || l.contains("/INFO]") || l.contains("/DEBUG]") {
            continue;
        }
        a.provar(l);
        if let Some(id) = entre_aspas(l, "Mod ID:") {
            ids.push(id.to_string());
        } else if let Some((_, id, _)) = nome_e_id(l) {
            ids.push(id);
        }
        if let Some(f) = l.find("mod files:") {
            arquivos.extend(l[f + 10..].split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        }
    }
    if a.evidencias.is_empty() {
        return None;
    }
    let repetidos = repetidos_na_pasta(e.mods);
    for m in e.mods.iter().filter(|m| m.ativo) {
        let pelo_id = m.id().is_some_and(|i| ids.iter().any(|x| x == i));
        let pelo_arquivo = arquivos.iter().any(|f| f.eq_ignore_ascii_case(&m.arquivo));
        let sem_nome = ids.is_empty() && arquivos.is_empty() && repetidos.iter().any(|r| Arc::ptr_eq(r, m));
        if pelo_id || pelo_arquivo || sem_nome {
            a.culpados.push(Quem::Jar(m.clone()));
        }
    }
    if a.culpados.is_empty() {
        for id in &ids {
            a.por_id(id, None);
        }
    }
    Some(a)
}

/// Jars ligados que têm o mesmo id principal.
fn repetidos_na_pasta(mods: &[Arc<ModJar>]) -> Vec<Arc<ModJar>> {
    let ligados: Vec<&Arc<ModJar>> = mods.iter().filter(|m| m.ativo && m.id().is_some()).collect();
    ligados.iter().filter(|m| ligados.iter().filter(|o| o.id() == m.id()).count() > 1).map(|m| (*m).clone()).collect()
}

/// Mixin que falhou: "Mixin apply for mod x failed", "FAILED during APPLY", "Critical injection
/// failure". O mod vem do "from mod x" ou da config (`x.mixins.json`).
fn mixin(e: &Entrada, linhas: &[&str]) -> Option<Achado> {
    const FALHAS: [&str; 9] = [
        "Mixin apply", "FAILED during", "Critical injection failure", "InvalidMixinException", "InvalidInjectionException",
        "MixinApplyError", "MixinPrepareError", "InjectionError", "Mixin prepare for mod",
    ];
    for l in linhas {
        if nivel_baixo(l) || !FALHAS.iter().any(|f| l.contains(f)) {
            continue;
        }
        let id = l.find("from mod ").map(|i| primeiro_id(&l[i + 9..]).to_string()).filter(|s| !s.is_empty());
        let quem = match id {
            Some(id) => Some(Quem::Id(id, None)),
            None => config_de_mixin(l).and_then(|c| jar_da_config(e.mods, &c).map(Quem::Jar).or_else(|| Some(Quem::Id(id_da_config(&c), None)))),
        };
        if let Some(q) = quem {
            let mut a = Achado::novo(Problema::Mixin, Confianca::Alta).prova(l);
            a.culpados.push(q);
            return Some(a);
        }
    }
    None
}

/// O primeiro `algo.json` da linha que não é refmap (`sodium.mixins.json:Foo` → `sodium.mixins.json`).
fn config_de_mixin(l: &str) -> Option<String> {
    l.match_indices(".json").find_map(|(i, _)| {
        let fim = i + 5;
        let inicio = l[..fim].rfind(|c: char| !(id_valido(c) || c == '/')).map_or(0, |i| i + 1);
        let c = l[inicio..fim].rsplit('/').next().unwrap_or("");
        (c.len() > 5 && !c.contains("refmap")).then(|| c.to_string())
    })
}

fn jar_da_config(mods: &[Arc<ModJar>], config: &str) -> Option<Arc<ModJar>> {
    mods.iter().find(|m| m.mixins.iter().any(|x| x == config)).cloned()
}

/// `mixins.sodium.json` / `sodium.mixins.json` / `sodium-common.mixins.json` → `sodium`.
fn id_da_config(config: &str) -> String {
    let s = config.trim_end_matches(".json");
    let s = s.strip_prefix("mixins.").unwrap_or(s);
    let s = s.strip_suffix(".mixins").or_else(|| s.strip_suffix("-mixins")).unwrap_or(s);
    s.split(['.', '-']).next().unwrap_or(s).to_string()
}

/// O loader diz quem quebrou ao carregar: Forge/NeoForge "Nome (id) encountered an error during
/// the X event phase", Forge antigo "Caught exception from Nome (id)", Fabric "Could not execute
/// entrypoint stage 'main' due to errors, provided by 'id'".
fn erro_ao_carregar(_: &Entrada, linhas: &[&str]) -> Option<Achado> {
    for l in linhas {
        let achou = if let Some(i) = l.find(" encountered an error during the") {
            let antes = &l[..i];
            antes.strip_suffix(')').and_then(|a| a.rsplit_once(" (")).map(|(nome, id)| {
                let nome = nome.rsplit(": ").next().unwrap_or(nome).trim();
                (id.to_string(), Some(nome.to_string()))
            })
        } else if let Some(i) = l.find("Caught exception from ") {
            let resto = &l[i + 22..];
            resto.rfind(" (").map(|a| (primeiro_id(&resto[a + 2..]).to_string(), Some(resto[..a].trim().to_string())))
        } else if let Some(i) = l.find("due to errors, provided by '") {
            Some((primeiro_id(&l[i + 28..]).to_string(), None))
        } else {
            None
        };
        if let Some((id, nome)) = achou.filter(|(id, _)| !id.is_empty()) {
            let mut a = Achado::novo(Problema::ModComErro, Confianca::Alta).prova(l);
            a.por_id(&id, nome.as_deref());
            return Some(a);
        }
    }
    None
}

fn memoria(_: &Entrada, linhas: &[&str]) -> Option<Achado> {
    const DEMAIS: [&str; 5] = [
        "Could not reserve enough space for",
        "Invalid maximum heap size",
        "Initial heap size set to a larger value than the maximum",
        "insufficient memory for the Java Runtime Environment",
        "Native memory allocation (mmap) failed",
    ];
    if let Some(l) = linhas.iter().find(|l| DEMAIS.iter().any(|d| l.contains(d))) {
        return Some(Achado::novo(Problema::MemoriaDemais, Confianca::Alta).prova(l));
    }
    let l = linhas.iter().find(|l| l.contains("java.lang.OutOfMemoryError"))?;
    Some(Achado::novo(Problema::MemoriaPouca, Confianca::Alta).prova(l))
}

/// Bibliotecas do driver de vídeo (Windows e Linux) → fabricante.
const DRIVERS: [(&str, &str); 16] = [
    ("atio6axx", "AMD"), ("atioglxx", "AMD"), ("atig6pxx", "AMD"), ("amdxc64", "AMD"), ("radeonsi_dri", "AMD"), ("amdgpu_dri", "AMD"),
    ("ig9icd", "Intel"), ("ig7icd", "Intel"), ("ig75icd", "Intel"), ("ig8icd", "Intel"), ("igxelpicd", "Intel"), ("ig4icd", "Intel"),
    ("iris_dri", "Intel"), ("nvoglv", "NVIDIA"), ("libnvidia-glcore", "NVIDIA"), ("libGLX_nvidia", "NVIDIA"),
];

/// Crash nativo dentro do driver (o "Problematic frame" do Java) ou o GLFW sem OpenGL.
fn driver(_: &Entrada, linhas: &[&str]) -> Option<Achado> {
    for l in linhas {
        // "# C  [atio6axx.dll+0x1234]": o quadro nativo onde o Java caiu.
        if l.contains("C  [") || l.contains("Problematic frame") {
            if let Some((_, fab)) = DRIVERS.iter().find(|(lib, _)| l.contains(lib)) {
                let mut a = Achado::novo(Problema::DriverDeVideo, Confianca::Alta).prova(l);
                a.requer(fab);
                if let Some(x) = linhas.iter().find(|x| x.contains("EXCEPTION_ACCESS_VIOLATION") || x.contains("SIGSEGV")) {
                    a.provar(x);
                }
                return Some(a);
            }
        }
        if l.contains("GLFW error 65542") || l.contains("GLFW error 65543") || l.contains("Pixel format not accelerated") || l.contains("does not appear to support OpenGL") {
            return Some(Achado::novo(Problema::DriverDeVideo, Confianca::Alta).prova(l));
        }
    }
    None
}

/// Prefixos de métodos que o Mixin cola nas classes do jogo; no Fabric o nome traz o id do mod:
/// `handler$zbn000$sodium$onRender`.
const HANDLERS: [&str; 12] = [
    "handler", "redirect", "modify", "localvar", "wrapOperation", "wrapWithCondition", "modifyExpressionValue", "modifyReturnValue",
    "modifyArg", "modifyArgs", "modifyVariable", "constant",
];

/// De que jar é uma linha "at ..." do stack trace: pelo módulo do Forge (`TRANSFORMER/create@0.5/`),
/// pelo jar entre colchetes (`~[create.jar%23160!/:0.5]`), pelo método do Mixin ou pelo pacote.
fn jar_do_frame(mods: &[Arc<ModJar>], linha: &str) -> Option<Arc<ModJar>> {
    let f = linha.trim().strip_prefix("at ")?;
    let (antes, depois) = f.split_once('(').unwrap_or((f, ""));
    let (modulo, qualificado) = antes.rsplit_once('/').map_or((None, antes), |(m, q)| (Some(m), q));
    if let Some(m) = modulo {
        let nome = m.rsplit('/').next().unwrap_or(m).split('@').next().unwrap_or("");
        if !matches!(nome, "minecraft" | "forge" | "neoforge" | "" ) && !nome.starts_with("java.") && !nome.starts_with("jdk.")
            && let Some(j) = achar_jar(mods, nome)
        {
            return Some(j);
        }
    }
    if let Some(a) = depois.find('[') {
        let dentro = &depois[a + 1..];
        if let Some(fim) = dentro.find(".jar") {
            let arquivo = &dentro[..fim + 4];
            if let Some(j) = mods.iter().find(|m| m.arquivo_base().eq_ignore_ascii_case(arquivo)) {
                return Some(j.clone());
            }
        }
    }
    let (classe, metodo) = qualificado.rsplit_once('.').unwrap_or((qualificado, ""));
    let partes: Vec<&str> = metodo.split('$').collect();
    if partes.len() >= 4 && HANDLERS.contains(&partes[0]) && let Some(j) = achar_jar(mods, partes[2]) {
        return Some(j);
    }
    jar_da_classe(mods, classe)
}

/// O jar dono do pacote da classe (a raiz mais longa ganha).
fn jar_da_classe(mods: &[Arc<ModJar>], classe: &str) -> Option<Arc<ModJar>> {
    if mods::pacote_de_fora(classe) {
        return None;
    }
    mods.iter()
        .flat_map(|m| m.pacotes.iter().map(move |p| (p, m)))
        .filter(|(p, _)| classe.starts_with(p.as_str()) && classe[p.len()..].starts_with('.'))
        .max_by_key(|(p, _)| p.len())
        .map(|(_, m)| m.clone())
}

/// As linhas do stack trace principal: do crash report, até o "A detailed walkthrough"; sem ele,
/// o último bloco de exceção do log.
fn frames<'a>(e: &Entrada<'a>) -> Vec<&'a str> {
    if let Some(r) = e.relatorio {
        let fim = r.find("A detailed walkthrough").unwrap_or(r.len());
        let f: Vec<&str> = r[..fim].lines().filter(|l| l.trim_start().starts_with("at ")).collect();
        if !f.is_empty() {
            return f;
        }
    }
    let linhas: Vec<&str> = e.log.lines().collect();
    let Some(ultimo) = linhas.iter().rposition(|l| l.trim_start().starts_with("at ")) else { return Vec::new() };
    let mut inicio = ultimo;
    while inicio > 0 {
        let l = linhas[inicio - 1].trim_start();
        if l.starts_with("at ") || l.starts_with("Caused by") || l.starts_with("...") || l.starts_with("Suppressed") {
            inicio -= 1;
        } else {
            break;
        }
    }
    linhas[inicio..=ultimo].iter().copied().filter(|l| l.trim_start().starts_with("at ")).collect()
}

/// Seção "Suspected Mod(s)" do crash report do Forge/NeoForge: "Nome (id), Version: x".
fn suspeitos<'a>(relatorio: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut lista = Vec::new();
    let mut dentro = false;
    for l in relatorio.lines() {
        if l.starts_with("Suspected Mod") {
            dentro = !l.contains("NONE");
            continue;
        }
        if dentro {
            if !l.starts_with(['\t', ' ']) {
                dentro = false;
                continue;
            }
            if let Some(v) = l.find("), Version:")
                && let Some(a) = l[..v].rfind(" (")
            {
                lista.push((l[..a].trim(), &l[a + 2..v]));
            }
        }
    }
    lista
}

/// O primeiro mod que aparece no stack trace (de cima para baixo: onde o erro estourou). Sem
/// nenhum, o "Suspected Mods" do Forge e, por último, os mixins listados no crash report.
fn pelo_stack_trace(e: &Entrada, _: &[&str]) -> Option<Achado> {
    let frames = frames(e);
    let suspeitos = e.relatorio.map(suspeitos).unwrap_or_default();
    let mut a = Achado::novo(Problema::ModComErro, Confianca::Media);
    let mut primeiro_em = None;
    for (i, l) in frames.iter().enumerate() {
        if let Some(m) = jar_do_frame(e.mods, l) {
            if a.culpados.iter().any(|q| matches!(q, Quem::Jar(x) if Arc::ptr_eq(x, &m))) {
                continue;
            }
            primeiro_em.get_or_insert(i);
            a.provar(l);
            a.culpados.push(Quem::Jar(m));
            if a.culpados.len() == 3 {
                break;
            }
        }
    }
    if let Some(i) = primeiro_em {
        let do_primeiro = match a.culpados.first() {
            Some(Quem::Jar(m)) => suspeitos.iter().any(|(_, id)| m.tem_id(id)),
            _ => false,
        };
        // Perto do topo da pilha, ou o Forge suspeita do mesmo mod.
        if i < 10 || do_primeiro {
            a.confianca = Confianca::Alta;
        }
        if let Some(ex) = excecao_de(e) {
            a.evidencias.insert(0, ex);
            a.evidencias.truncate(MAX_EVIDENCIAS);
        }
        return Some(a);
    }
    if !suspeitos.is_empty() {
        for (nome, id) in suspeitos.iter().take(3) {
            a.por_id(id, Some(nome));
        }
        a.provar(&format!("Suspected Mods: {}", suspeitos.iter().map(|(n, i)| format!("{n} ({i})")).collect::<Vec<_>>().join(", ")));
        return Some(a);
    }
    // "Mixins in Stacktrace": mixins de mods nas classes do stack trace.
    let r = e.relatorio?;
    let i = r.find("Mixins in Stacktrace")?;
    for l in r[i..].lines().skip(1).take_while(|l| l.starts_with(['\t', ' ']) || l.is_empty()) {
        let id = l.find("from mod ").map(|f| primeiro_id(&l[f + 9..]).to_string());
        let quem = match id {
            Some(id) if !id.is_empty() => achar_jar(e.mods, &id),
            _ => config_de_mixin(l).and_then(|c| jar_da_config(e.mods, &c)),
        };
        if let Some(m) = quem {
            a.provar(l);
            a.culpados.push(Quem::Jar(m));
            return Some(a);
        }
    }
    None
}

/// A linha da exceção (a primeira depois do "Description:" no crash report).
fn excecao_de(e: &Entrada) -> Option<String> {
    let r = e.relatorio?;
    let mut l = r.lines().skip_while(|l| !l.starts_with("Description:")).skip(1);
    l.find(|x| !x.trim().is_empty()).map(|x| super::cortar(x.trim(), 300))
}

fn duplicado_na_pasta(e: &Entrada, _: &[&str]) -> Option<Achado> {
    let repetidos = repetidos_na_pasta(e.mods);
    let primeiro = repetidos.first()?.id()?.to_string();
    let mut a = Achado::novo(Problema::Duplicado, Confianca::Media);
    for m in repetidos.iter().filter(|m| m.id() == Some(primeiro.as_str())) {
        a.provar(&format!("{primeiro}: {}", m.arquivo));
        a.culpados.push(Quem::Jar(m.clone()));
    }
    Some(a)
}

fn loader_errado(e: &Entrada, _: &[&str]) -> Option<Achado> {
    let mut a = Achado::novo(Problema::LoaderErrado, Confianca::Media);
    for m in e.mods.iter().filter(|m| m.ativo && mods::loader_errado(m, e.loader, e.versao)).take(5) {
        a.provar(&m.arquivo);
        a.culpados.push(Quem::Jar(m.clone()));
    }
    (!a.culpados.is_empty()).then_some(a)
}

#[cfg(test)]
mod testes {
    use super::mods::LoaderJar;
    use super::*;

    fn jar(arquivo: &str, id: &str, nome: &str, loader: LoaderJar, pacotes: &[&str], mixins: &[&str]) -> Arc<ModJar> {
        Arc::new(ModJar {
            arquivo: arquivo.into(),
            ativo: !arquivo.ends_with(".disabled"),
            ids: vec![id.into()],
            nome: Some(nome.into()),
            versao: Some("1.0".into()),
            loaders: vec![loader],
            pacotes: pacotes.iter().map(|p| p.to_string()).collect(),
            mixins: mixins.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        })
    }

    /// Mods de uma instância Fabric 1.20.1 de exemplo.
    fn fabric() -> Vec<Arc<ModJar>> {
        use LoaderJar::Fabric;
        vec![
            jar("sodium-fabric-0.5.8+mc1.20.1.jar", "sodium", "Sodium", Fabric, &["me.jellysquid.mods.sodium"], &["sodium.mixins.json"]),
            jar("iris-1.7.0+mc1.20.1.jar", "iris", "Iris", Fabric, &["net.coderbot.iris", "net.irisshaders"], &["mixins.iris.json"]),
            jar("sodium-extra-0.5.1.jar", "sodium-extra", "Sodium Extra", Fabric, &["me.flashyreese.mods.sodiumextra"], &[]),
            jar("entityculling-fabric-1.6.2.jar", "entityculling", "EntityCulling", Fabric, &["dev.tr7zw.entityculling"], &[]),
            jar("optifabric-1.13.jar.disabled", "optifabric", "OptiFabric", Fabric, &["me.modmuss50.optifabric"], &[]),
        ]
    }

    fn forge() -> Vec<Arc<ModJar>> {
        use LoaderJar::Forge;
        vec![
            jar("create-1.20.1-0.5.1.f.jar", "create", "Create", Forge, &["com.simibubi.create"], &["create.mixins.json"]),
            jar("mowziesmobs-1.6.4.jar", "mowziesmobs", "Mowzie's Mobs", Forge, &["com.bobmowzie.mowziesmobs"], &[]),
            jar("oculus-mc1.20.1-1.6.9.jar", "oculus", "Oculus", Forge, &["net.coderbot.iris"], &["mixins.oculus.json"]),
            jar("jei-1.20.1-forge-15.2.0.27.jar", "jei", "Just Enough Items", Forge, &["mezz.jei"], &[]),
            jar("jei-1.20.1-forge-15.3.0.4.jar", "jei", "Just Enough Items", Forge, &["mezz.jei"], &[]),
        ]
    }

    fn rodar(relatorio: Option<&str>, log: &str, loader: &str, versao: &str, mods: &[Arc<ModJar>]) -> Option<Diagnostico> {
        diagnosticar(&Entrada { relatorio, log, loader, versao, mods })
    }

    fn arquivos(d: &Diagnostico) -> Vec<&str> {
        d.culpados.iter().map(|c| c.arquivo.as_deref().unwrap_or("?")).collect()
    }

    const FABRIC_FALTANDO: &str = "[21:30:01] [main/ERROR]: Incompatible mods found!
net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!
A potential solution has been determined, this may resolve your problem:
\t - Install fabric-api, any version.
More details:
\t - Mod 'Iris' (iris) 1.7.0+mc1.20.1 requires any version of fabric-api, which is missing!
\t - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires any version of mod 'Fabric API' (fabric-api), which is missing!
\t - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires version 0.5.0 or later of mod 'Sodium' (sodium), but only the wrong version is present: 0.4.9!
\tat net.fabricmc.loader.impl.FormattedException.ofLocalized(FormattedException.java:51) ~[fabric-loader-0.15.11.jar:?]
\tat net.fabricmc.loader.impl.FabricLoaderImpl.load(FabricLoaderImpl.java:195) ~[fabric-loader-0.15.11.jar:?]";

    #[test]
    fn fabric_dependencia_faltando() {
        let d = rodar(None, FABRIC_FALTANDO, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.problema, d.confianca), (Problema::DependenciaFaltando, Confianca::Alta));
        assert_eq!(arquivos(&d), ["iris-1.7.0+mc1.20.1.jar", "sodium-extra-0.5.1.jar"]);
        assert_eq!(d.requisitos, ["fabric-api"]);
        assert_eq!(d.sugestao, "Instale fabric-api, que Iris e Sodium Extra precisam.");
        assert!(d.evidencias[0].contains("Mod 'Iris' (iris)"));
    }

    #[test]
    fn fabric_versoes_e_incompativeis() {
        let mods = fabric();
        let versao = "\t - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires version 0.5.0 or later of mod 'Sodium' (sodium), but only the wrong version is present: 0.4.9!";
        let d = rodar(None, versao, "fabric", "1.20.1", &mods).unwrap();
        assert_eq!((d.problema, arquivos(&d), d.requisitos.as_slice()), (Problema::VersaoDeMod, vec!["sodium-extra-0.5.1.jar"], &["Sodium".to_string()][..]));

        let jogo = "\t - Mod 'Iris' (iris) 1.7.0 requires version 1.20.1 of 'Minecraft' (minecraft), but only the wrong version is present: 1.20.4!";
        let d = rodar(None, jogo, "fabric", "1.20.4", &mods).unwrap();
        assert_eq!((d.problema, d.requisitos[0].as_str()), (Problema::VersaoDoJogo, "1.20.1"));
        assert_eq!(d.sugestao, "Iris é de outra versão do Minecraft. Troque por uma versão para 1.20.4 ou desative.");

        let briga = "\t - Mod 'EntityCulling' (entityculling) 1.6.2 is incompatible with any version of mod 'Sodium' (sodium), but it is present!";
        let d = rodar(None, briga, "fabric", "1.20.1", &mods).unwrap();
        assert_eq!((d.problema, arquivos(&d)), (Problema::Incompativeis, vec!["entityculling-fabric-1.6.2.jar", "sodium-fabric-0.5.8+mc1.20.1.jar"]));

        let java = "\t - Mod 'Sodium' (sodium) 0.6.0 requires version 21 or later of 'OpenJDK 64-Bit Server VM' (java), but only the wrong version is present: 17.0.9!";
        let d = rodar(None, java, "fabric", "1.21", &mods).unwrap();
        assert_eq!((d.problema, d.java, d.culpados[0].nome.as_str()), (Problema::JavaErrado, Some(21), "Sodium"));
    }

    #[test]
    fn forge_e_neoforge_dependencias() {
        let log = "[21:30:00] [main/ERROR] [net.minecraftforge.fml.loading.ModSorter/LOADING]: Missing or unsupported mandatory dependencies:
\tMod ID: 'minecraft', Requested by: 'create', Expected range: '[1.20.1,1.20.2)', Actual version: '1.20.4'
\tMod ID: 'geckolib', Requested by: 'mowziesmobs', Expected range: '[4.2,)', Actual version: '[MISSING]'";
        let d = rodar(None, log, "forge", "1.20.4", &forge()).unwrap();
        assert_eq!((d.problema, arquivos(&d), d.requisitos.as_slice()), (Problema::DependenciaFaltando, vec!["mowziesmobs-1.6.4.jar"], &["geckolib".to_string()][..]));

        // Só a versão do jogo errada.
        let d = rodar(None, log.lines().take(2).collect::<Vec<_>>().join("\n").as_str(), "forge", "1.20.4", &forge()).unwrap();
        assert_eq!((d.problema, d.requisitos[0].as_str()), (Problema::VersaoDoJogo, "[1.20.1,1.20.2)"));

        // NeoForge, texto da tela de erro.
        let neo = "net.neoforged.fml.ModLoadingException: Loading errors encountered:\n\tMod mowziesmobs requires geckolib 4.4 or above\n\tCurrently, geckolib is not installed";
        let d = rodar(None, neo, "neoforge", "1.21.1", &forge()).unwrap();
        assert_eq!((d.problema, d.culpados[0].nome.as_str(), d.requisitos[0].as_str()), (Problema::DependenciaFaltando, "Mowzie's Mobs", "geckolib"));

        // Forge 1.12.
        let velho = "net.minecraftforge.fml.common.MissingModsException: Mod pixelmon (Pixelmon) requires [forge@[14.23.5.2847,)]";
        let d = rodar(None, velho, "forge", "1.12.2", &[]).unwrap();
        assert_eq!(d.culpados[0], ModCulpado { nome: "Pixelmon".into(), id: Some("pixelmon".into()), arquivo: None, versao: None, ativo: true });
        assert_eq!(d.requisitos, ["forge"]);
    }

    #[test]
    fn mods_duplicados() {
        let log = "[21:30:00] [main/ERROR] [net.minecraftforge.fml.loading.ModSorter/LOADING]: Found duplicate mods:
\tMod ID: 'jei' from mod files: jei-1.20.1-forge-15.2.0.27.jar, jei-1.20.1-forge-15.3.0.4.jar";
        let d = rodar(None, log, "forge", "1.20.1", &forge()).unwrap();
        assert_eq!((d.problema, d.confianca), (Problema::Duplicado, Confianca::Alta));
        assert_eq!(arquivos(&d), ["jei-1.20.1-forge-15.2.0.27.jar", "jei-1.20.1-forge-15.3.0.4.jar"]);
        assert_eq!(d.sugestao, "Just Enough Items está instalado mais de uma vez. Remova um dos arquivos.");

        // Fabric sem dizer qual: vale o que está repetido na pasta.
        let mut mods = fabric();
        mods.push(jar("sodium-fabric-0.5.3.jar", "sodium", "Sodium", LoaderJar::Fabric, &["me.jellysquid.mods.sodium"], &[]));
        let d = rodar(None, "[main/ERROR]: Duplicate mods found!", "fabric", "1.20.1", &mods).unwrap();
        assert_eq!(arquivos(&d), ["sodium-fabric-0.5.8+mc1.20.1.jar", "sodium-fabric-0.5.3.jar"]);

        // Sem nada no log, a pasta ainda denuncia (com confiança média).
        let d = rodar(None, "[main/INFO]: Loading 5 mods", "fabric", "1.20.1", &mods).unwrap();
        assert_eq!((d.problema, d.confianca, d.culpados.len()), (Problema::Duplicado, Confianca::Media, 2));
    }

    #[test]
    fn mixin_que_falhou() {
        let log = "[21:30:02] [main/WARN]: @Mixin target net.minecraft.class_9999 was not found mixins.iris.json:MixinFoo
[21:30:03] [main/ERROR]: Mixin apply for mod sodium failed sodium.mixins.json:features.render.MixinWorldRenderer from mod sodium -> net.minecraft.class_761: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException Critical injection failure: @Inject annotation on onRender could not find any targets matching 'render' [PREINJECT Applicator Phase -> sodium.mixins.json:features.render.MixinWorldRenderer from mod sodium]";
        let d = rodar(None, log, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.problema, arquivos(&d)), (Problema::Mixin, vec!["sodium-fabric-0.5.8+mc1.20.1.jar"]));

        // Forge: sem "from mod", pela config do mixin no jar.
        let forge_log = "Caused by: org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered
Caused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [mixins.oculus.json:MixinLevelRenderer] from phase [DEFAULT] in config [mixins.oculus.json] FAILED during APPLY";
        let d = rodar(None, forge_log, "forge", "1.20.1", &forge()).unwrap();
        assert_eq!((d.problema, d.culpados[0].nome.as_str()), (Problema::Mixin, "Oculus"));

        // Config de um mod que não está na pasta: o id sai do nome da config.
        let d = rodar(None, "Critical injection failure: @Inject on x could not find any targets. Using refmap foo-refmap.json [PREINJECT -> mixins.embeddium.json:Foo]", "forge", "1.20.1", &[]).unwrap();
        assert_eq!(d.culpados[0].id.as_deref(), Some("embeddium"));
    }

    const FORGE_RELATORIO: &str = "---- Minecraft Crash Report ----
// Daisy, daisy...

Time: 2026-12-20 21:30:00
Description: Mod loading error has occurred

java.lang.Exception: Mod Loading has failed
\tat net.minecraftforge.logging.CrashReportExtender.dumpModLoadingCrashReport(CrashReportExtender.java:60) ~[forge-1.20.1-47.2.0-universal.jar%23192!/:?] {re:classloading}

A detailed walkthrough of the error, its code path and all known details is as follows:
---------------------------------------------------------------------------------------

-- Head --
Thread: Render thread
Suspected Mod: NONE
Stacktrace:
\tat net.minecraftforge.logging.CrashReportExtender.dumpModLoadingCrashReport(CrashReportExtender.java:60) ~[forge-1.20.1-47.2.0-universal.jar%23192!/:?] {re:classloading}

-- MOD create --
Details:
\tCaused by 0: java.lang.NullPointerException: Cannot invoke \"Object.toString()\" because \"x\" is null
\t\tat TRANSFORMER/create@0.5.1.f/com.simibubi.create.Create.init(Create.java:120) ~[create-1.20.1-0.5.1.f.jar%23160!/:0.5.1.f] {re:classloading}
\tMod File: /mods/create-1.20.1-0.5.1.f.jar
\tFailure message: Create (create) encountered an error during the common_setup event phase
\tMod Version: 0.5.1.f
";

    #[test]
    fn mod_que_quebrou_ao_carregar() {
        let d = rodar(Some(FORGE_RELATORIO), "", "forge", "1.20.1", &forge()).unwrap();
        assert_eq!((d.problema, d.confianca, arquivos(&d)), (Problema::ModComErro, Confianca::Alta, vec!["create-1.20.1-0.5.1.f.jar"]));
        assert!(d.evidencias[0].contains("encountered an error during the common_setup"));

        let fabric_log = "java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'iris' at 'net.coderbot.iris.Iris'!";
        let d = rodar(None, fabric_log, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!(arquivos(&d), ["iris-1.7.0+mc1.20.1.jar"]);

        let velho = "net.minecraftforge.fml.common.LoaderExceptionModCrash: Caught exception from Patcher (patcher)";
        let d = rodar(None, velho, "forge", "1.8.9", &[]).unwrap();
        assert_eq!((d.culpados[0].nome.as_str(), d.culpados[0].id.as_deref()), ("Patcher", Some("patcher")));
    }

    #[test]
    fn memoria_java_e_driver() {
        let vanilla = "---- Minecraft Crash Report ----\nDescription: Unexpected error\n\njava.lang.OutOfMemoryError: Java heap space\n\tat net.minecraft.client.renderer.LevelRenderer.a(SourceFile:12)\n";
        let d = rodar(Some(vanilla), "", "vanilla", "1.20.1", &[]).unwrap();
        assert_eq!((d.problema, d.culpados.len()), (Problema::MemoriaPouca, 0));
        assert_eq!(d.sugestao, "O jogo ficou sem memória. Aumente a memória da instância.");

        let d = rodar(None, "Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap", "vanilla", "1.8.9", &[]).unwrap();
        assert_eq!(d.problema, Problema::MemoriaDemais);

        let jogo = "Error: LinkageError occurred while loading main class net.minecraft.client.main.Main\n\tjava.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0";
        let d = rodar(None, jogo, "vanilla", "1.20.5", &[]).unwrap();
        assert_eq!((d.problema, d.java, d.culpados.len()), (Problema::JavaErrado, Some(21), 0));
        assert_eq!(d.sugestao, "Este jogo precisa do Java 21. Escolha o Java 21 nas configurações da instância.");

        let do_mod = "java.lang.UnsupportedClassVersionError: me/jellysquid/mods/sodium/client/SodiumClientMod has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0";
        let d = rodar(None, do_mod, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.java, arquivos(&d)), (Some(21), vec!["sodium-fabric-0.5.8+mc1.20.1.jar"]));

        let forge_189 = "java.lang.ClassCastException: class jdk.internal.loader.ClassLoaders$AppClassLoader cannot be cast to class java.net.URLClassLoader (jdk.internal.loader.ClassLoaders$AppClassLoader and java.net.URLClassLoader are in module java.base of loader 'bootstrap')";
        assert_eq!(rodar(None, forge_189, "forge", "1.8.9", &[]).unwrap().java, Some(8));

        let hs_err = "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffb1c2bd3c0, pid=1234, tid=5678\n#\n# Problematic frame:\n# C  [atio6axx.dll+0x1bd3c0]\n";
        let d = rodar(None, hs_err, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.problema, d.requisitos.as_slice()), (Problema::DriverDeVideo, &["AMD".to_string()][..]));
        assert_eq!(d.evidencias.len(), 2);

        let glfw = "[21:30:00] [Render thread/ERROR]: GLFW error during init: [0x10007]65542: WGL: The driver does not appear to support OpenGL";
        assert_eq!(rodar(None, glfw, "vanilla", "1.20.1", &[]).unwrap().problema, Problema::DriverDeVideo);
    }

    #[test]
    fn culpado_pelo_stack_trace() {
        // Fabric: o método que o Mixin colou na classe do jogo traz o id do mod.
        let relatorio = "---- Minecraft Crash Report ----
// Who set us up the TNT?

Time: 2026-12-20 21:30:00
Description: Rendering entity in world

java.lang.NullPointerException: Cannot invoke \"net.minecraft.class_1297.method_5864()\" because \"entity\" is null
\tat net.minecraft.class_898.handler$zfk000$entityculling$onRender(class_898.java:1234)
\tat net.minecraft.class_898.method_3954(class_898.java:140)
\tat me.jellysquid.mods.sodium.client.render.SodiumWorldRenderer.renderEntities(SodiumWorldRenderer.java:300)
\tat net.minecraft.class_761.method_22710(class_761.java:1400)

A detailed walkthrough of the error, its code path and all known details is as follows:
---------------------------------------------------------------------------------------

-- System Details --
Fabric Mods:
\tsodium: Sodium 0.5.8
";
        let d = rodar(Some(relatorio), "", "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.problema, d.confianca), (Problema::ModComErro, Confianca::Alta));
        assert_eq!(arquivos(&d), ["entityculling-fabric-1.6.2.jar", "sodium-fabric-0.5.8+mc1.20.1.jar"]);
        assert!(d.evidencias[0].starts_with("java.lang.NullPointerException"), "{:?}", d.evidencias);
        assert_eq!(d.sugestao, "Desative EntityCulling e tente de novo. Se o jogo abrir, atualize EntityCulling ou avise o autor.");

        // Forge: o módulo do frame é o id do mod; o "Suspected Mods" confirma.
        let forge_rel = "Description: Ticking entity

java.lang.NullPointerException: Ticking entity
\tat TRANSFORMER/minecraft@1.20.1/net.minecraft.world.entity.Entity.tick(Entity.java:400) ~[forge-1.20.1-47.2.0.jar:?]
\tat TRANSFORMER/create@0.5.1.f/com.simibubi.create.content.contraptions.Foo.tick(Foo.java:30) ~[create-1.20.1-0.5.1.f.jar%23160!/:0.5.1.f] {re:classloading}

A detailed walkthrough of the error
-- Head --
Suspected Mods:
\tCreate (create), Version: 0.5.1.f
\t\tat TRANSFORMER/create@0.5.1.f/com.simibubi.create.content.contraptions.Foo.tick(Foo.java:30)
Stacktrace:
";
        let d = rodar(Some(forge_rel), "", "forge", "1.20.1", &forge()).unwrap();
        assert_eq!((d.confianca, arquivos(&d)), (Confianca::Alta, vec!["create-1.20.1-0.5.1.f.jar"]));

        // Só o "Suspected Mods" (o jar não está no índice): confiança média.
        let d = rodar(Some(forge_rel), "", "forge", "1.20.1", &[]).unwrap();
        assert_eq!((d.confianca, d.culpados[0].nome.as_str(), d.culpados[0].arquivo.clone()), (Confianca::Media, "Create", None));

        // Sem crash report: o último bloco de exceção do log, achado pelo jar entre colchetes.
        let log = "[21:29:00] [Render thread/INFO]: ok
[21:30:00] [Render thread/ERROR]: Unreported exception thrown!
java.lang.IllegalStateException: boom
\tat net.minecraft.class_310.method_1523(class_310.java:10) ~[client-intermediary.jar:?]
\tat net.irisshaders.iris.pipeline.Foo.bar(Foo.java:1) ~[iris-1.7.0+mc1.20.1.jar:?]
[21:30:01] [Render thread/INFO]: Stopping!";
        let d = rodar(None, log, "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!(arquivos(&d), ["iris-1.7.0+mc1.20.1.jar"]);

        // Mod só lá no fundo da pilha: média.
        let fundo: String = (0..12).map(|i| format!("\tat net.minecraft.class_{i}.a(x.java:1)\n")).collect::<String>() + "\tat me.flashyreese.mods.sodiumextra.Foo.b(Foo.java:2)\n";
        let d = rodar(None, &format!("java.lang.RuntimeException: x\n{fundo}"), "fabric", "1.20.1", &fabric()).unwrap();
        assert_eq!((d.confianca, arquivos(&d)), (Confianca::Media, vec!["sodium-extra-0.5.1.jar"]));

        // Vanilla, só classes do jogo: nada a apontar.
        let vanilla = "Description: Unexpected error\n\njava.lang.NullPointerException\n\tat net.minecraft.client.Minecraft.run(Minecraft.java:1)\n";
        assert!(rodar(Some(vanilla), "", "vanilla", "1.20.1", &[]).is_none());
    }

    #[test]
    fn jar_de_outro_loader() {
        let mut mods = fabric();
        mods.push(jar("jei-1.20.1-forge-15.2.0.27.jar", "jei", "Just Enough Items", LoaderJar::Forge, &["mezz.jei"], &[]));
        let d = rodar(None, "[main/ERROR]: algo deu errado", "fabric", "1.20.1", &mods).unwrap();
        assert_eq!((d.problema, d.confianca, arquivos(&d)), (Problema::LoaderErrado, Confianca::Media, vec!["jei-1.20.1-forge-15.2.0.27.jar"]));
        assert!(rodar(None, "[main/ERROR]: algo deu errado", "fabric", "1.20.1", &fabric()).is_none());
    }
}
