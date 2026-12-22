//! Mods, resource packs e shaders de cada instância (Fase 5, tela "Mods e conteúdo").
//!
//! Os arquivos ficam nas pastas de sempre da instância (`mods/`, `resourcepacks/`, `shaderpacks/`).
//! Desativar = renomear para `<arquivo>.disabled`, como no Prism e no Modrinth App.
//! O que veio do Modrinth fica anotado em `<instância>/conteudo-ligeirinho.json`, para mostrar
//! nome e ícone, saber o que já está instalado e atualizar trocando o arquivo antigo.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::download::{self, Tarefa};
use crate::{Erro, Resultado};

pub(crate) const API: &str = "https://api.modrinth.com/v2";
const INDICE: &str = "conteudo-ligeirinho.json";
const DESATIVADO: &str = ".disabled";
/// O mod do Ligeirinho é instalado pelo launcher e não pode ser mexido pela tela.
const MOD_LIGEIRINHO: &str = "ligeirinho.jar";
/// Boost de desempenho: só o que deixa o jogo mais leve sem mudar o visual (decisões em
/// docs/boost.md). Fabric: Sodium no padrão desenha igual ao vanilla; os outros otimizam lógica,
/// memória, entidades escondidas e o FPS com a janela fora de foco.
pub const BOOST_FABRIC: [&str; 7] = ["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "dynamic-fps", "badoptimizations"];
/// 1.8.9 Forge: o EntityCulling tem versão própria. O resto do desempenho da 1.8.9 vem do mod do
/// Ligeirinho (C6) e da JVM.
pub const BOOST_FORGE_189: [&str; 1] = ["entityculling"];

/// Há Boost para esta instância (Fabric de qualquer versão e Forge 1.8.9).
pub fn boost_disponivel(alvo: &Alvo) -> bool {
    matches!((alvo.loader, alvo.versao.as_str()), ("fabric", _) | ("forge", "1.8.9"))
}

/// Mods que o Boost instala nesta instância. Na 1.8.9 com o Ligeirinho o EntityCulling fica de fora:
/// o Ligeirinho já tem culling próprio, e os dois juntos fariam o mesmo trabalho duas vezes.
pub fn mods_do_boost(alvo: &Alvo) -> &'static [&'static str] {
    match (alvo.loader, alvo.versao.as_str()) {
        ("fabric", _) => &BOOST_FABRIC,
        ("forge", "1.8.9") if tem_ligeirinho(alvo) => &[],
        ("forge", "1.8.9") => &BOOST_FORGE_189,
        _ => &[],
    }
}

fn tem_ligeirinho(alvo: &Alvo) -> bool {
    alvo.pasta_tipo(Tipo::Mod).join(MOD_LIGEIRINHO).is_file()
}

/// Id do mod dentro do jar (o mesmo que o loader usa para achar mod repetido) para cada mod do Boost.
fn id_do_mod(slug: &str) -> &str {
    match slug {
        "ferrite-core" => "ferritecore",
        "dynamic-fps" => "dynamic_fps",
        outro => outro,
    }
}

/// Mods que não funcionam junto com os do Boost (id → nome para a mensagem). O Boost não liga com eles.
const INCOMPATIVEIS_FABRIC: [(&str, &str); 3] = [
    ("optifabric", "OptiFabric (OptiFine no Fabric)"),
    ("vulkanmod", "VulkanMod"),
    ("canvas", "Canvas"),
];

/// Ids dos mods ligados na pasta `mods/` (de dentro de cada jar), para achar o que o modpack já trouxe.
fn ids_ligados(alvo: &Alvo) -> HashSet<String> {
    let mut ids = HashSet::new();
    let Ok(entradas) = std::fs::read_dir(alvo.pasta_tipo(Tipo::Mod)) else { return ids };
    for e in entradas.flatten() {
        let caminho = e.path();
        let ligado = caminho.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar"));
        if ligado && let Some(id) = id_do_jar(&caminho) {
            ids.insert(id);
        }
    }
    ids
}

/// Descrição do mod dentro do jar: o `fabric.mod.json` ou o primeiro mod do `mcmod.info`.
enum Manifesto {
    Fabric(serde_json::Value),
    McMod(serde_json::Value),
}

fn manifesto_do_jar(caminho: &Path) -> Option<Manifesto> {
    let mut zip = crate::arquivos::abrir_zip(caminho, |e| e.to_string()).ok()?;
    let mut ler = |nome: &str| -> Option<serde_json::Value> { crate::arquivos::json_no_zip(&mut zip, nome, caminho, "").ok() };
    if let Some(v) = ler("fabric.mod.json") {
        return Some(Manifesto::Fabric(v));
    }
    // mcmod.info: uma lista de mods, ou { "modList": [...] } no formato 2.
    let v = ler("mcmod.info")?;
    let primeiro = v.as_array().and_then(|l| l.first().cloned()).or_else(|| v.get("modList").and_then(|l| l.as_array()).and_then(|l| l.first().cloned()))?;
    Some(Manifesto::McMod(primeiro))
}

fn texto_json(v: &serde_json::Value, chave: &str) -> Option<String> {
    v.get(chave).and_then(|x| x.as_str()).map(str::to_string)
}

/// `id` do `fabric.mod.json` ou `modid` do `mcmod.info`.
fn id_do_jar(caminho: &Path) -> Option<String> {
    match manifesto_do_jar(caminho)? {
        Manifesto::Fabric(v) => texto_json(&v, "id"),
        Manifesto::McMod(primeiro) => texto_json(&primeiro, "modid"),
    }
}

/// Quantos mods estão ligados na instância (para a memória).
pub fn quantos_mods_ligados(alvo: &Alvo) -> usize {
    listar(alvo, Tipo::Mod).map(|l| l.iter().filter(|i| i.ativo).count()).unwrap_or(0)
}

/// Arquivo que guarda se o Boost está ligado (na 1.8.9 com o Ligeirinho ele não tem mod próprio).
const MARCA_BOOST: &str = "boost-ligeirinho.json";

/// Opções do jogo que o Boost ajusta: invisíveis ou quase.
fn opcoes_do_boost(alvo: &Alvo) -> &'static [(&'static str, &'static str)] {
    match alvo.loader {
        // simulationDistance 8: o que está longe continua aparecendo, só para de ser simulado.
        // biomeBlendRadius 1: transição de cor entre biomas um pouco mais curta; chunks montam bem mais rápido.
        "fabric" => &[("simulationDistance", "8"), ("biomeBlendRadius", "1")],
        // useVbo: a placa de vídeo guarda a geometria dos chunks (só desempenho, imagem igual).
        "forge" => &[("useVbo", "true")],
        _ => &[],
    }
}

/// Java com o Boost: G1 com pausas curtas (menos travadinhas) e sem as coletas forçadas por mods.
/// Validadas no Java 8 (1.8.9) e no Java 25 (26.x).
pub const JVM_BOOST: [&str; 9] = [
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=50",
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:G1NewSizePercent=20",
    "-XX:G1ReservePercent=20",
    "-XX:G1HeapRegionSize=8M",
    "-XX:+PerfDisableSharedMem",
    "-XX:+DisableExplicitGC",
];

/// Dynamic FPS: o padrão do mod derruba para 1 FPS e abaixa o som para 25% quando você clica em
/// outra janela (ex.: Discord), e baixa bibliotecas da internet para ler a bateria. No Boost:
/// fora de foco 30 FPS com o som normal; minimizado 0 FPS com o som normal (para ouvir a fila do
/// servidor); sem baixar nada.
fn dynamic_fps() -> String {
    const INICIO: &str = r#"{
    "enabled": true,
    "uncap_menu_frame_rate": false,
    "ignore_initial_click": "disabled",
    "idle": { "timeout": 300, "condition": "vanilla" },
    "battery_tracker": {
        "enabled": false, "critical_level": 10, "switch_states": false, "notifications": true, "show_when_debug": false,
        "display": { "condition": "critical", "placement": "top_left" }
    },
    "volume_transition_speed": { "up": 1.0, "down": 0.5 },
    "states": {
"#;
    const FIM: &str = r#"
    },
    "download_natives": false,
    "mock_battery_data": false
}
"#;
    // (estado, FPS, vsync, avisos na tela)
    let estados: [(&str, i32, bool, bool); 5] =
        [("hovered", 60, false, true), ("unfocused", 30, false, false), ("invisible", 0, false, false), ("unplugged", -1, true, true), ("abandoned", 10, false, false)];
    let linhas: Vec<String> = estados
        .iter()
        .map(|(nome, fps, vsync, avisos)| {
            format!(r#"        "{nome}": {{ "frame_rate_target": {fps}, "enable_vsync": "{vsync}", "volume_multipliers": {{}}, "graphics_state": "default", "show_toasts": {avisos}, "run_garbage_collector": false }}"#)
        })
        .collect();
    format!("{INICIO}{}{FIM}", linhas.join(",\n"))
}

/// Uma só operação de escrita por vez (o índice é um arquivo só por instância).
static TRAVA: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Mod,
    Resourcepack,
    Shader,
}

impl Tipo {
    pub fn de_texto(s: &str) -> Option<Self> {
        crate::texto::por_chave(&[("mod", Self::Mod), ("resourcepack", Self::Resourcepack), ("shader", Self::Shader)], s)
    }
    pub fn pasta(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::Resourcepack => "resourcepacks",
            Self::Shader => "shaderpacks",
        }
    }
    fn modrinth(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Resourcepack => "resourcepack",
            Self::Shader => "shader",
        }
    }
    fn extensoes(self) -> &'static [&'static str] {
        match self {
            Self::Mod => &["jar"],
            Self::Resourcepack | Self::Shader => &["zip"],
        }
    }
}

/// Instância onde o conteúdo vai: pasta, loader (`forge`/`fabric`) e versão do jogo.
#[derive(Debug, Clone)]
pub struct Alvo {
    pub pasta: PathBuf,
    pub loader: &'static str,
    pub versao: String,
}

impl Alvo {
    /// Shaders precisam do Iris (Fabric, Quilt e NeoForge). No Forge só com OptiFine ou Oculus,
    /// que o Ligeirinho não instala.
    pub fn aceita_shaders(&self) -> bool {
        matches!(self.loader, "fabric" | "quilt" | "neoforge")
    }
    fn pasta_tipo(&self, tipo: Tipo) -> PathBuf {
        self.pasta.join(tipo.pasta())
    }
    /// Vanilla só aceita resource packs.
    fn aceita(&self, tipo: Tipo) -> Resultado<()> {
        if self.loader == "vanilla" && tipo != Tipo::Resourcepack {
            return Err(Erro::Validacao("Instâncias vanilla não aceitam mods nem shaders. Crie uma instância com Fabric.".into()));
        }
        Ok(())
    }
    /// Valores de `loaders` no Modrinth para este tipo de conteúdo.
    fn loaders(&self, tipo: Tipo) -> Vec<&'static str> {
        match tipo {
            Tipo::Mod => loaders_de_mod(self.loader, &self.versao),
            Tipo::Resourcepack => vec!["minecraft"],
            Tipo::Shader => vec!["iris"],
        }
    }
}

/// Loaders de mod que a instância carrega: o Quilt roda mods de Fabric e o NeoForge da 1.20.1
/// ainda roda os de Forge.
pub fn loaders_de_mod(loader: &'static str, versao: &str) -> Vec<&'static str> {
    match (loader, versao) {
        ("quilt", _) => vec!["quilt", "fabric"],
        ("neoforge", "1.20.1") => vec!["neoforge", "forge"],
        (l, _) => vec![l],
    }
}

/// De onde veio um arquivo instalado pelo Modrinth. Os campos são uma palavra só: o nome no JSON é
/// o mesmo do Rust (camelCase não mudaria nada).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Origem {
    pub projeto: String,
    pub slug: String,
    pub titulo: String,
    pub icone: Option<String>,
    pub versao: String,
    /// Link do arquivo no CDN do Modrinth (para exportar .mrpack sem embutir o jar).
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Indice {
    /// Nome do arquivo (sem `.disabled`) → origem.
    arquivos: BTreeMap<String, Origem>,
}

fn ler_indice(pasta: &Path) -> Indice {
    crate::arquivos::ler_json_ou_padrao(&pasta.join(INDICE))
}

/// O que veio do Modrinth nesta instância (arquivo → origem), para exportar .mrpack.
pub fn origens(pasta_instancia: &Path) -> BTreeMap<String, Origem> {
    ler_indice(pasta_instancia).arquivos
}

fn salvar_indice(pasta: &Path, indice: &Indice) -> Resultado<()> {
    let json = serde_json::to_vec_pretty(indice).map_err(|e| Erro::Validacao(e.to_string()))?;
    crate::arquivos::gravar_na_pasta(pasta, INDICE, json)
}

/// O nome vem do webview: só um nome de arquivo, nunca um caminho.
pub(crate) fn nome_seguro(nome: &str) -> Resultado<&str> {
    let ok = !nome.is_empty() && nome != "." && nome != ".." && !nome.contains(['/', '\\', '\0']) && !nome.starts_with('.');
    if ok { Ok(nome) } else { Err(Erro::Validacao(format!("Nome de arquivo inválido: {nome}"))) }
}

fn sem_desativado(nome: &str) -> &str {
    nome.strip_suffix(DESATIVADO).unwrap_or(nome)
}

fn extensao_aceita(tipo: Tipo, nome: &str) -> bool {
    let base = sem_desativado(nome).to_ascii_lowercase();
    tipo.extensoes().iter().any(|e| base.ends_with(&format!(".{e}")))
}

// --- Instalados ----------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instalado {
    /// Nome no disco (com `.disabled` se desativado).
    pub arquivo: String,
    pub nome: String,
    pub versao: Option<String>,
    pub ativo: bool,
    pub tamanho: u64,
    /// O mod do Ligeirinho: não dá para desativar nem remover.
    pub protegido: bool,
    pub origem: Option<Origem>,
}

/// Nome e versão de dentro do jar (`fabric.mod.json` ou `mcmod.info`), para arquivos que não vieram do Modrinth.
fn metadados_jar(caminho: &Path) -> Option<(String, Option<String>)> {
    match manifesto_do_jar(caminho)? {
        Manifesto::Fabric(v) => Some((texto_json(&v, "name").or_else(|| texto_json(&v, "id"))?, texto_json(&v, "version"))),
        Manifesto::McMod(primeiro) => {
            let versao = texto_json(&primeiro, "version").filter(|s| !s.contains("${"));
            Some((texto_json(&primeiro, "name")?, versao))
        }
    }
}

/// "sodium-fabric-0.6.0.jar" → "sodium-fabric-0.6.0".
fn nome_do_arquivo(nome: &str) -> String {
    let base = sem_desativado(nome);
    base.rsplit_once('.').map_or(base, |(n, _)| n).to_string()
}

/// Entra na lista: arquivo com a extensão do tipo (resource packs e shaders também podem ser pastas).
fn entra_na_lista(tipo: Tipo, arquivo: &str, meta: &std::fs::Metadata) -> bool {
    let pasta_de_pacote = meta.is_dir() && tipo != Tipo::Mod;
    !arquivo.starts_with('.') && (pasta_de_pacote || (meta.is_file() && extensao_aceita(tipo, arquivo)))
}

/// Nome e versão para mostrar: o Ligeirinho, o que o Modrinth disse, o de dentro do jar ou o do arquivo.
fn nome_e_versao(tipo: Tipo, protegido: bool, origem: Option<&Origem>, caminho: &Path, arquivo: &str) -> (String, Option<String>) {
    if protegido {
        return ("Ligeirinho".to_string(), None);
    }
    if let Some(o) = origem {
        return (o.titulo.clone(), Some(o.versao.clone()));
    }
    let do_jar = if tipo == Tipo::Mod { metadados_jar(caminho) } else { None };
    do_jar.unwrap_or_else(|| (nome_do_arquivo(arquivo), None))
}

pub fn listar(alvo: &Alvo, tipo: Tipo) -> Resultado<Vec<Instalado>> {
    let indice = ler_indice(&alvo.pasta);
    let mut lista = Vec::new();
    for (entrada, caminho, arquivo) in crate::arquivos::entradas_com_nome(&alvo.pasta_tipo(tipo)) {
        let Ok(meta) = entrada.metadata() else { continue };
        if !entra_na_lista(tipo, &arquivo, &meta) {
            continue;
        }
        let ativo = !arquivo.ends_with(DESATIVADO);
        let protegido = tipo == Tipo::Mod && arquivo == MOD_LIGEIRINHO;
        let origem = indice.arquivos.get(sem_desativado(&arquivo)).cloned();
        let (nome, versao) = nome_e_versao(tipo, protegido, origem.as_ref(), &caminho, &arquivo);
        lista.push(Instalado { arquivo, nome, versao, ativo, tamanho: meta.len(), protegido, origem });
    }
    // Ligeirinho primeiro, depois por nome.
    lista.sort_by(|a, b| b.protegido.cmp(&a.protegido).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    Ok(lista)
}

fn conferir_mexivel(tipo: Tipo, arquivo: &str) -> Resultado<()> {
    nome_seguro(arquivo)?;
    if tipo == Tipo::Mod && sem_desativado(arquivo) == MOD_LIGEIRINHO {
        return Err(Erro::Validacao("O mod do Ligeirinho faz parte do launcher e fica sempre ligado.".into()));
    }
    Ok(())
}

/// Liga ou desliga renomeando para/de `.disabled`. Devolve o novo nome.
pub async fn alternar(alvo: &Alvo, tipo: Tipo, arquivo: &str, ativo: bool) -> Resultado<String> {
    conferir_mexivel(tipo, arquivo)?;
    let _t = TRAVA.lock().await;
    let pasta = alvo.pasta_tipo(tipo);
    let base = sem_desativado(arquivo);
    let novo = if ativo { base.to_string() } else { format!("{base}{DESATIVADO}") };
    if novo != arquivo {
        std::fs::rename(pasta.join(arquivo), pasta.join(&novo)).map_err(|e| erro_em_uso(&pasta.join(arquivo), e))?;
    }
    Ok(novo)
}

/// No Windows o jogo aberto trava os jars: a mensagem diz o que fazer.
fn erro_em_uso(caminho: &Path, e: std::io::Error) -> Erro {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        Erro::Validacao("O arquivo está em uso. Feche o jogo e tente de novo.".into())
    } else {
        Erro::io(caminho, e)
    }
}

pub async fn remover(alvo: &Alvo, tipo: Tipo, arquivo: &str) -> Resultado<()> {
    conferir_mexivel(tipo, arquivo)?;
    let _t = TRAVA.lock().await;
    let caminho = alvo.pasta_tipo(tipo).join(arquivo);
    if caminho.is_dir() {
        std::fs::remove_dir_all(&caminho).map_err(|e| erro_em_uso(&caminho, e))?;
    } else {
        std::fs::remove_file(&caminho).map_err(|e| erro_em_uso(&caminho, e))?;
    }
    let mut indice = ler_indice(&alvo.pasta);
    if indice.arquivos.remove(sem_desativado(arquivo)).is_some() {
        salvar_indice(&alvo.pasta, &indice)?;
    }
    Ok(())
}

/// Copia arquivos do PC (arrastados para a janela) para a pasta do tipo. Devolve os nomes copiados.
pub async fn adicionar(alvo: &Alvo, tipo: Tipo, origens: &[PathBuf]) -> Resultado<Vec<String>> {
    let _t = TRAVA.lock().await;
    let pasta = alvo.pasta_tipo(tipo);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    let mut copiados = Vec::new();
    for origem in origens {
        let Some(nome) = origem.file_name().and_then(|n| n.to_str()) else { continue };
        if !origem.is_file() || !extensao_aceita(tipo, nome) || sem_desativado(nome) == MOD_LIGEIRINHO {
            continue;
        }
        let destino = pasta.join(nome);
        std::fs::copy(origem, &destino).map_err(|e| Erro::io(&destino, e))?;
        copiados.push(nome.to_string());
    }
    if copiados.is_empty() {
        let ext = tipo.extensoes().join(", .");
        return Err(Erro::Validacao(format!("Nenhum arquivo .{ext} para adicionar aqui.")));
    }
    Ok(copiados)
}

// --- Modrinth -------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoBusca {
    pub projeto: String,
    pub slug: String,
    pub titulo: String,
    pub descricao: String,
    pub autor: String,
    pub icone: Option<String>,
    pub downloads: u64,
    pub categorias: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pagina {
    pub itens: Vec<ResultadoBusca>,
    pub total: u64,
}

#[derive(Deserialize)]
struct BuscaModrinth {
    hits: Vec<HitModrinth>,
    total_hits: u64,
}

#[derive(Deserialize)]
struct HitModrinth {
    project_id: String,
    slug: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    display_categories: Vec<String>,
}

/// Ordem da busca: `relevance`, `downloads` ou `updated`.
pub async fn buscar(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo, termo: &str, ordem: &str, offset: u32, quantidade: u32) -> Resultado<Pagina> {
    alvo.aceita(tipo)?;
    let mut facetas = vec![vec![format!("project_type:{}", tipo.modrinth())], vec![format!("versions:{}", alvo.versao)]];
    match tipo {
        Tipo::Mod => facetas.push(alvo.loaders(tipo).iter().map(|l| format!("categories:{l}")).collect()),
        Tipo::Shader => facetas.push(vec!["categories:iris".into()]),
        Tipo::Resourcepack => {}
    }
    pesquisar(&Consulta { http, facetas: &facetas, termo, ordem }, offset, quantidade).await
}

/// Uma busca no Modrinth: facetas prontas, termo e ordem.
pub(crate) struct Consulta<'a> {
    pub http: &'a reqwest::Client,
    pub facetas: &'a [Vec<String>],
    pub termo: &'a str,
    pub ordem: &'a str,
}

/// Quantos resultados por página o jogador pode escolher.
pub const QUANTIDADES: [u32; 4] = [25, 50, 100, 200];

/// Quantidade pedida, ou a menor permitida.
pub fn quantidade_valida(q: u32) -> u32 {
    if QUANTIDADES.contains(&q) { q } else { QUANTIDADES[0] }
}

/// Busca no Modrinth com as facetas prontas (também usada pelos modpacks). O Modrinth devolve
/// no máximo 100 por pedido: 200 viram dois pedidos seguidos.
pub(crate) async fn pesquisar(consulta: &Consulta<'_>, offset: u32, quantidade: u32) -> Resultado<Pagina> {
    let quantidade = quantidade_valida(quantidade);
    let mut pagina = Pagina { itens: Vec::new(), total: 0 };
    let mut feitos = 0;
    while feitos < quantidade {
        let lote = (quantidade - feitos).min(100);
        let p = consulta.lote(offset + feitos, lote).await?;
        let veio = p.itens.len() as u32;
        pagina.total = p.total;
        pagina.itens.extend(p.itens);
        feitos += lote;
        if veio < lote || u64::from(offset + feitos) >= pagina.total {
            break;
        }
    }
    Ok(pagina)
}

impl Consulta<'_> {
    /// Um pedido só (até 100 resultados).
    async fn lote(&self, offset: u32, limite: u32) -> Resultado<Pagina> {
        let ordem = match self.ordem {
            "downloads" | "updated" => self.ordem,
            _ => "relevance",
        };
        let mut url = url::Url::parse(&format!("{API}/search")).expect("url fixa");
        url.query_pairs_mut()
            .append_pair("query", self.termo.trim())
            .append_pair("facets", &serde_json::to_string(self.facetas).expect("facetas"))
            .append_pair("index", ordem)
            .append_pair("limit", &limite.to_string())
            .append_pair("offset", &offset.to_string());
        let r: BuscaModrinth = crate::net::json(self.http, url.as_str()).await?;
        Ok(pagina_da_busca(r))
    }
}

fn pagina_da_busca(r: BuscaModrinth) -> Pagina {
    let itens = r
        .hits
        .into_iter()
        .map(|h| ResultadoBusca {
            projeto: h.project_id,
            slug: h.slug,
            titulo: h.title,
            descricao: h.description,
            autor: h.author,
            icone: h.icon_url.filter(|u| !u.is_empty()),
            downloads: h.downloads,
            categorias: h.display_categories,
        })
        .collect();
    Pagina { itens, total: r.total_hits }
}

// --- Detalhes completos de um projeto (tela de detalhes) -------------------------

#[derive(Deserialize)]
struct ProjetoCompletoModrinth {
    id: String,
    slug: String,
    title: String,
    #[serde(default)]
    project_type: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    body: String,
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    followers: u64,
    #[serde(default)]
    published: String,
    #[serde(default)]
    updated: String,
    license: Option<LicencaModrinth>,
    source_url: Option<String>,
    issues_url: Option<String>,
    wiki_url: Option<String>,
    discord_url: Option<String>,
    #[serde(default)]
    gallery: Vec<ImagemModrinth>,
}

#[derive(Deserialize)]
struct LicencaModrinth {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct ImagemModrinth {
    url: String,
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    ordering: i64,
}

#[derive(Deserialize)]
struct VersaoListaModrinth {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    version_type: String,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    date_published: String,
    #[serde(default)]
    downloads: u64,
}

#[derive(Serialize, Clone)]
pub struct ImagemProjeto {
    pub url: String,
    pub titulo: Option<String>,
    pub descricao: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct LinksProjeto {
    pub site: String,
    pub codigo: Option<String>,
    pub issues: Option<String>,
    pub wiki: Option<String>,
    pub discord: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct VersaoProjeto {
    pub id: String,
    pub nome: String,
    pub numero: String,
    pub tipo: String,
    pub loaders: Vec<String>,
    pub jogo: Vec<String>,
    pub data: String,
    pub downloads: u64,
}

#[derive(Serialize, Clone)]
pub struct ProjetoCompleto {
    pub projeto: String,
    pub slug: String,
    pub titulo: String,
    pub descricao: String,
    pub corpo: String,
    pub icone: Option<String>,
    pub downloads: u64,
    pub seguidores: u64,
    pub publicado: String,
    pub atualizado: String,
    pub licenca: Option<String>,
    pub links: LinksProjeto,
    pub galeria: Vec<ImagemProjeto>,
    pub versoes: Vec<VersaoProjeto>,
}

/// Cache em memória (10 min): abrir o mesmo mod de novo, ou voltar e reabrir, não refaz os pedidos.
static CACHE_PROJETOS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, ProjetoCompleto)>>> =
    std::sync::LazyLock::new(Default::default);
const VALIDADE_CACHE: std::time::Duration = std::time::Duration::from_secs(600);

fn so_https(u: Option<String>) -> Option<String> {
    u.filter(|u| u.starts_with("https://"))
}

/// Projeto completo do Modrinth (descrição longa em markdown, galeria, links) com as versões.
/// `id_ou_slug` aceita só o que o Modrinth usa em ids e slugs.
pub async fn projeto_completo(http: &reqwest::Client, id_ou_slug: &str) -> Resultado<ProjetoCompleto> {
    let id = id_ou_slug.trim();
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(Erro::Validacao("Projeto inválido.".into()));
    }
    if let Some((quando, p)) = CACHE_PROJETOS.lock().expect("cache").get(id) {
        if quando.elapsed() < VALIDADE_CACHE {
            return Ok(p.clone());
        }
    }
    let url_projeto = format!("{API}/project/{id}");
    let url_versoes = format!("{API}/project/{id}/version");
    let (p, versoes) = tokio::try_join!(
        crate::net::json::<ProjetoCompletoModrinth>(http, &url_projeto),
        crate::net::json::<Vec<VersaoListaModrinth>>(http, &url_versoes),
    )?;
    let tipo_site = match p.project_type.as_str() {
        "resourcepack" | "shader" | "modpack" | "plugin" | "datapack" => p.project_type.as_str(),
        _ => "mod",
    };
    let mut galeria = p.gallery;
    galeria.sort_by_key(|g| g.ordering);
    let completo = ProjetoCompleto {
        projeto: p.id,
        links: LinksProjeto {
            site: format!("https://modrinth.com/{tipo_site}/{}", p.slug),
            codigo: so_https(p.source_url),
            issues: so_https(p.issues_url),
            wiki: so_https(p.wiki_url),
            discord: so_https(p.discord_url),
        },
        slug: p.slug,
        titulo: p.title,
        descricao: p.description,
        corpo: p.body,
        icone: p.icon_url.filter(|u| !u.is_empty()),
        downloads: p.downloads,
        seguidores: p.followers,
        publicado: p.published,
        atualizado: p.updated,
        licenca: p.license.map(|l| if l.name.is_empty() { l.id } else { l.name }).filter(|l| !l.is_empty()),
        galeria: galeria
            .into_iter()
            .filter(|g| g.url.starts_with("https://"))
            .map(|g| ImagemProjeto { url: g.url, titulo: g.title.filter(|t| !t.is_empty()), descricao: g.description.filter(|t| !t.is_empty()) })
            .collect(),
        versoes: versoes
            .into_iter()
            .map(|v| VersaoProjeto {
                nome: if v.name.is_empty() { v.version_number.clone() } else { v.name },
                id: v.id,
                numero: v.version_number,
                tipo: v.version_type,
                loaders: v.loaders,
                jogo: v.game_versions,
                data: v.date_published,
                downloads: v.downloads,
            })
            .collect(),
    };
    CACHE_PROJETOS.lock().expect("cache").insert(id.to_string(), (std::time::Instant::now(), completo.clone()));
    Ok(completo)
}

#[derive(Deserialize)]
struct ProjetoModrinth {
    id: String,
    slug: String,
    title: String,
    icon_url: Option<String>,
}

#[derive(Deserialize)]
struct VersaoModrinth {
    version_number: String,
    version_type: String,
    files: Vec<ArquivoModrinth>,
    #[serde(default)]
    dependencies: Vec<DependenciaModrinth>,
}

#[derive(Deserialize)]
struct ArquivoModrinth {
    url: String,
    filename: String,
    primary: bool,
    size: u64,
    hashes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct DependenciaModrinth {
    project_id: Option<String>,
    dependency_type: String,
}

/// A versão mais nova compatível; prefere `release` a beta/alpha.
async fn melhor_versao(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo, projeto: &str) -> Resultado<Option<VersaoModrinth>> {
    let mut url = url::Url::parse(&format!("{API}/project/{projeto}/version")).map_err(|e| Erro::Validacao(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("loaders", &serde_json::to_string(&alvo.loaders(tipo)).expect("loaders"))
        .append_pair("game_versions", &serde_json::to_string(&[&alvo.versao]).expect("versões"));
    let versoes: Vec<VersaoModrinth> = crate::net::json(http, url.as_str()).await?;
    let i = versoes.iter().position(|v| v.version_type == "release").unwrap_or(0);
    Ok(versoes.into_iter().nth(i))
}

/// Instala o projeto e as dependências obrigatórias que faltam. Devolve os títulos instalados.
/// Se o projeto já estava instalado, troca pelo arquivo novo (atualização).
pub async fn instalar(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo, projeto: &str) -> Resultado<Vec<String>> {
    conferir_instalavel(alvo, tipo, projeto)?;
    let _t = TRAVA.lock().await;
    let mut indice = ler_indice(&alvo.pasta);
    let mut fila: VecDeque<(String, Tipo, bool)> = VecDeque::from([(projeto.to_string(), tipo, true)]);
    // Shaders rodam pelo Iris: entra junto se faltar.
    if tipo == Tipo::Shader {
        fila.push_back(("iris".into(), Tipo::Mod, false));
    }
    let mut vistos = HashSet::new();
    let mut instalados = Vec::new();
    while let Some((id, tipo_atual, principal)) = fila.pop_front() {
        if !vistos.insert(id.clone()) {
            continue;
        }
        let Some((titulo, dependencias)) = instalar_um(http, alvo, &mut indice, &id, tipo_atual, principal).await? else { continue };
        instalados.push(titulo);
        fila.extend(dependencias.into_iter().map(|p| (p, Tipo::Mod, false)));
    }
    Ok(instalados)
}

fn conferir_instalavel(alvo: &Alvo, tipo: Tipo, projeto: &str) -> Resultado<()> {
    nome_seguro(projeto)?;
    alvo.aceita(tipo)?;
    if tipo == Tipo::Shader && !alvo.aceita_shaders() {
        return Err(Erro::Validacao("Shaders no Forge precisam do OptiFine ou do Oculus, que o Ligeirinho não instala. Use uma instância Fabric, Quilt ou NeoForge (com o Iris).".into()));
    }
    Ok(())
}

/// Instala um item da fila. `None` quando ele fica de fora; senão o título e as dependências obrigatórias.
async fn instalar_um(http: &reqwest::Client, alvo: &Alvo, indice: &mut Indice, id: &str, tipo: Tipo, principal: bool) -> Resultado<Option<(String, Vec<String>)>> {
    let ja_tem = indice.arquivos.values().any(|o| o.projeto == id || o.slug == id);
    // Dependência que já está lá fica como está; o projeto pedido é atualizado.
    if ja_tem && !principal {
        return Ok(None);
    }
    let info: ProjetoModrinth = crate::net::json(http, &format!("{API}/project/{id}")).await?;
    if !principal && indice.arquivos.values().any(|o| o.projeto == info.id) {
        return Ok(None);
    }
    let Some(versao) = escolher_versao(http, alvo, tipo, &info, principal).await? else { return Ok(None) };
    if !gravar_versao(http, alvo, indice, tipo, &info, &versao).await? {
        return Ok(None);
    }
    let dependencias = versao.dependencies.iter().filter(|d| d.dependency_type == "required").filter_map(|d| d.project_id.clone()).collect();
    Ok(Some((info.title, dependencias)))
}

/// A versão a instalar. Sem versão compatível, o projeto pedido é um erro; a dependência só fica de fora.
async fn escolher_versao(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo, info: &ProjetoModrinth, principal: bool) -> Resultado<Option<VersaoModrinth>> {
    let versao = melhor_versao(http, alvo, tipo, &info.id).await?;
    if versao.is_none() && principal {
        return Err(Erro::Validacao(format!("{} não tem versão para {} {}.", info.title, alvo.versao, rotulo_loader(alvo.loader))));
    }
    Ok(versao)
}

/// Baixa o arquivo da versão, tira o antigo do mesmo projeto e anota no índice. `false` se a versão não tem arquivo.
async fn gravar_versao(http: &reqwest::Client, alvo: &Alvo, indice: &mut Indice, tipo: Tipo, info: &ProjetoModrinth, versao: &VersaoModrinth) -> Resultado<bool> {
    let Some(arquivo) = versao.files.iter().find(|f| f.primary).or(versao.files.first()) else { return Ok(false) };
    let nome = nome_seguro(&arquivo.filename)?.to_string();
    if !extensao_aceita(tipo, &nome) {
        return Err(Erro::Validacao(format!("{} veio num formato inesperado ({nome}).", info.title)));
    }
    let pasta = alvo.pasta_tipo(tipo);
    download::baixar_todos(
        http,
        vec![Tarefa { url: arquivo.url.clone(), caminho: pasta.join(&nome), sha1: arquivo.hashes.get("sha1").cloned(), tamanho: Some(arquivo.size) }],
        None,
    )
    .await?;
    tirar_antigos(indice, &pasta, &info.id, &nome);
    indice.arquivos.insert(
        nome,
        Origem {
            projeto: info.id.clone(),
            slug: info.slug.clone(),
            titulo: info.title.clone(),
            icone: info.icon_url.clone().filter(|u| !u.is_empty()),
            versao: versao.version_number.clone(),
            url: Some(arquivo.url.clone()),
        },
    );
    salvar_indice(&alvo.pasta, indice)?;
    Ok(true)
}

/// Atualização: some o arquivo antigo do mesmo projeto (ligado ou desligado) e a cópia desligada do novo.
fn tirar_antigos(indice: &mut Indice, pasta: &Path, projeto: &str, nome: &str) {
    let antigos: Vec<String> = indice.arquivos.iter().filter(|(n, o)| o.projeto == projeto && *n != nome).map(|(n, _)| n.clone()).collect();
    for antigo in antigos {
        let _ = std::fs::remove_file(pasta.join(&antigo));
        let _ = std::fs::remove_file(pasta.join(format!("{antigo}{DESATIVADO}")));
        indice.arquivos.remove(&antigo);
    }
    let _ = std::fs::remove_file(pasta.join(format!("{nome}{DESATIVADO}")));
}

/// Uma atualização disponível no Modrinth para algo instalado por ele.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Atualizacao {
    pub arquivo: String,
    pub projeto: String,
    pub titulo: String,
    pub atual: String,
    pub nova: String,
}

#[derive(Deserialize)]
struct VersaoAtualizada {
    project_id: String,
    version_number: String,
    files: Vec<ArquivoModrinth>,
}

/// O que tem versão nova para esta instância (uma chamada só ao Modrinth, pelos SHA-1 dos arquivos).
/// Só olha o que veio do Modrinth; o mod do Ligeirinho e arquivos soltos ficam de fora.
pub async fn atualizacoes(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo) -> Resultado<Vec<Atualizacao>> {
    let indice = ler_indice(&alvo.pasta);
    let pasta = alvo.pasta_tipo(tipo);
    let mut por_hash: BTreeMap<String, (String, Origem)> = BTreeMap::new();
    for (nome, origem) in &indice.arquivos {
        let caminho = [pasta.join(nome), pasta.join(format!("{nome}{DESATIVADO}"))].into_iter().find(|c| c.is_file());
        let Some(caminho) = caminho else { continue };
        if let Ok(h) = download::sha1_arquivo(&caminho) {
            por_hash.insert(h, (nome.clone(), origem.clone()));
        }
    }
    if por_hash.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!("{API}/version_files/update");
    let corpo = serde_json::json!({
        "hashes": por_hash.keys().collect::<Vec<_>>(),
        "algorithm": "sha1",
        "loaders": alvo.loaders(tipo),
        "game_versions": [&alvo.versao],
    });
    let r: BTreeMap<String, VersaoAtualizada> = crate::net::enviar_json(http.post(&url).json(&corpo), &url).await?;
    let mut lista: Vec<Atualizacao> = r
        .into_iter()
        .filter_map(|(hash, v)| {
            let (arquivo, origem) = por_hash.get(&hash.to_ascii_lowercase())?.clone();
            // A "atualização" que o Modrinth devolve pode ser o próprio arquivo: aí não há nada novo.
            let novo = v.files.iter().find(|f| f.primary).or(v.files.first())?;
            (novo.hashes.get("sha1").map(|h| h.to_ascii_lowercase()) != Some(hash.to_ascii_lowercase()))
                .then(|| Atualizacao { arquivo, projeto: v.project_id, titulo: origem.titulo, atual: origem.versao, nova: v.version_number })
        })
        .collect();
    lista.sort_by(|a, b| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()));
    Ok(lista)
}

/// Atualiza tudo de uma vez. Devolve os títulos atualizados e os que falharam (título, erro).
pub async fn atualizar_todos(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo) -> Resultado<(Vec<String>, Vec<(String, String)>)> {
    let mut feitos = Vec::new();
    let mut falhas = Vec::new();
    for a in atualizacoes(http, alvo, tipo).await? {
        match instalar(http, alvo, tipo, &a.projeto).await {
            Ok(_) => feitos.push(a.titulo),
            Err(e) => falhas.push((a.titulo, e.to_string())),
        }
    }
    Ok((feitos, falhas))
}

fn rotulo_loader(loader: &str) -> &'static str {
    match loader {
        "forge" => "Forge",
        "fabric" => "Fabric",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        _ => "este loader",
    }
}

/// Liga o Boost: instala o que falta, reativa o que estava desligado e aplica as configurações.
/// Desligar só desativa os mods (os arquivos ficam, para religar sem baixar de novo).
/// Devolve os mods que não existem para esta versão (o Boost liga sem eles).
pub async fn boost(http: &reqwest::Client, alvo: &Alvo, ligar: bool) -> Resultado<Vec<String>> {
    if !boost_disponivel(alvo) {
        return Err(Erro::Validacao(format!("Ainda não há Boost para {} {}.", alvo.versao, rotulo_loader(alvo.loader))));
    }
    let mods = mods_do_boost(alvo);
    let ligados = ids_ligados(alvo);
    if ligar {
        conferir_incompativeis(alvo, &ligados)?;
    }
    let (indice, do_boost) = alternar_do_boost(alvo, mods, &ligados, ligar).await?;
    let faltando = if ligar { completar_boost(http, alvo, mods, &ligados, &indice, &do_boost).await? } else { Vec::new() };
    let marca = alvo.pasta.join(MARCA_BOOST);
    std::fs::write(&marca, format!("{{ \"ligado\": {ligar} }}\n")).map_err(|e| Erro::io(&marca, e))?;
    Ok(faltando)
}

/// No Fabric o Boost não liga junto com mods que brigam com o Sodium.
fn conferir_incompativeis(alvo: &Alvo, ligados: &HashSet<String>) -> Resultado<()> {
    if alvo.loader != "fabric" {
        return Ok(());
    }
    let ruins: Vec<&str> = INCOMPATIVEIS_FABRIC.iter().filter(|(id, _)| ligados.contains(*id)).map(|(_, nome)| *nome).collect();
    if ruins.is_empty() {
        return Ok(());
    }
    Err(Erro::Validacao(format!(
        "O Boost não liga com {} instalado: não funciona junto com o Sodium. Desligue {} e tente de novo.",
        ruins.join(", "),
        if ruins.len() > 1 { "esses mods" } else { "esse mod" }
    )))
}

/// Liga ou desliga os mods do Boost já baixados. Devolve o índice e os arquivos do Boost nele.
async fn alternar_do_boost(alvo: &Alvo, mods: &[&str], ligados: &HashSet<String>, ligar: bool) -> Resultado<(Indice, Vec<String>)> {
    let _trava = TRAVA.lock().await;
    let indice = ler_indice(&alvo.pasta);
    let pasta = alvo.pasta_tipo(Tipo::Mod);
    let do_boost: Vec<String> = indice.arquivos.iter().filter(|(_, o)| mods.contains(&o.slug.as_str())).map(|(n, _)| n.clone()).collect();
    for nome in &do_boost {
        renomear_do_boost(&pasta, nome, ligados, ligar)?;
    }
    Ok((indice, do_boost))
}

fn renomear_do_boost(pasta: &Path, nome: &str, ligados: &HashSet<String>, ligar: bool) -> Resultado<()> {
    let desligado = format!("{nome}{DESATIVADO}");
    let (de, para) = if ligar { (desligado.as_str(), nome) } else { (nome, desligado.as_str()) };
    // Religar a cópia do Boost quando o modpack já tem o mesmo mod ligado daria dois iguais.
    if ligar && id_do_jar(&pasta.join(de)).is_some_and(|id| ligados.contains(&id)) {
        return Ok(());
    }
    if pasta.join(de).is_file() {
        std::fs::rename(pasta.join(de), pasta.join(para)).map_err(|e| erro_em_uso(&pasta.join(de), e))?;
    }
    Ok(())
}

/// Instala os mods do Boost que faltam e aplica as configurações. Devolve os que não existem para a versão.
async fn completar_boost(http: &reqwest::Client, alvo: &Alvo, mods: &[&str], ligados: &HashSet<String>, indice: &Indice, do_boost: &[String]) -> Resultado<Vec<String>> {
    let pasta = alvo.pasta_tipo(Tipo::Mod);
    let tem: HashSet<String> = indice.arquivos.values().map(|o| o.slug.clone()).collect();
    // Mod que o modpack já trouxe (arquivo fora do índice) não é instalado de novo: dois iguais fecham o jogo.
    let do_indice: HashSet<String> = do_boost.iter().filter_map(|n| id_do_jar(&pasta.join(n))).collect();
    let ja_no_modpack = |s: &str| ligados.contains(id_do_mod(s)) && !do_indice.contains(id_do_mod(s));
    let mut faltando = Vec::new();
    for slug in mods.iter().filter(|s| !tem.contains(**s) && !ja_no_modpack(s)) {
        match instalar(http, alvo, Tipo::Mod, slug).await {
            Ok(_) => {}
            Err(Erro::Validacao(_)) => faltando.push(slug.to_string()),
            Err(e) => return Err(e),
        }
    }
    ajustar_opcoes(&alvo.pasta, opcoes_do_boost(alvo))?;
    if mods.contains(&"dynamic-fps") {
        configurar_se_faltar(&alvo.pasta.join("config").join("dynamic_fps.json"), &dynamic_fps())?;
    }
    Ok(faltando)
}

/// Boost ligado = o mod principal dele (o primeiro da lista) está instalado e nenhum mod do Boost
/// está desligado. Mods que não existem para a versão não contam.
pub fn boost_ativo(alvo: &Alvo) -> bool {
    if let Some(ligado) = crate::arquivos::ler_json::<serde_json::Value>(&alvo.pasta.join(MARCA_BOOST))
        .and_then(|v| v.get("ligado").and_then(|x| x.as_bool()))
    {
        return ligado && boost_disponivel(alvo);
    }
    // Instâncias de antes da marca: ligado = o mod principal está lá e nenhum do Boost desligado.
    let mods = mods_do_boost(alvo);
    let Some(principal) = mods.first() else { return false };
    let indice = ler_indice(&alvo.pasta);
    let pasta = alvo.pasta_tipo(Tipo::Mod);
    let do_boost: Vec<(&String, &Origem)> = indice.arquivos.iter().filter(|(_, o)| mods.contains(&o.slug.as_str())).collect();
    do_boost.iter().any(|(_, o)| o.slug == *principal) && do_boost.iter().all(|(nome, _)| pasta.join(nome).is_file())
}

/// Grava as opções no `options.txt`, mantendo o resto. Sem o arquivo, cria só com elas (o jogo
/// completa o que faltar).
fn ajustar_opcoes(pasta: &Path, opcoes: &[(&str, &str)]) -> Resultado<()> {
    if opcoes.is_empty() {
        return Ok(());
    }
    let caminho = pasta.join("options.txt");
    let atual = std::fs::read_to_string(&caminho).unwrap_or_default();
    let mut linhas: Vec<String> = atual.lines().map(str::to_string).collect();
    for (chave, valor) in opcoes {
        let nova = format!("{chave}:{valor}");
        match linhas.iter_mut().find(|l| l.split_once(':').is_some_and(|(k, _)| k == *chave)) {
            Some(l) => *l = nova,
            None => linhas.push(nova),
        }
    }
    std::fs::create_dir_all(pasta).map_err(|e| Erro::io(pasta, e))?;
    std::fs::write(&caminho, linhas.join("\n") + "\n").map_err(|e| Erro::io(&caminho, e))
}

/// Config de mod: só cria se ainda não existir (nunca passa por cima do que o jogador mudou).
fn configurar_se_faltar(caminho: &Path, conteudo: &str) -> Resultado<()> {
    if caminho.exists() {
        return Ok(());
    }
    crate::arquivos::criar_pai(caminho)?;
    std::fs::write(caminho, conteudo).map_err(|e| Erro::io(caminho, e))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Instância numa pasta temporária (a pasta some quando o `TempDir` sai de escopo).
    fn instancia(loader: &'static str, versao: &str) -> (tempfile::TempDir, Alvo) {
        let dir = tempfile::tempdir().unwrap();
        let a = Alvo { pasta: dir.path().to_path_buf(), loader, versao: versao.into() };
        (dir, a)
    }

    /// Instância da 26.3 já com a pasta `mods/`.
    fn com_mods(loader: &'static str) -> (tempfile::TempDir, Alvo, PathBuf) {
        let (dir, a) = instancia(loader, "26.3");
        let mods = dir.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        (dir, a, mods)
    }

    /// Liga o Boost de uma 1.8.9 Forge: nada falta, fica ativo e o `useVbo` entra nas opções.
    async fn liga_boost_forge(http: &reqwest::Client, a: &Alvo) {
        assert!(boost(http, a, true).await.unwrap().is_empty());
        assert!(boost_ativo(a));
        assert!(std::fs::read_to_string(a.pasta.join("options.txt")).unwrap().contains("useVbo:true"));
    }

    #[test]
    fn recusa_caminhos_no_nome() {
        for ruim in ["../x.jar", "a/b.jar", "a\\b.jar", "", "..", ".escondido.jar"] {
            assert!(nome_seguro(ruim).is_err(), "{ruim}");
        }
        assert!(nome_seguro("sodium-0.6.jar").is_ok());
    }

    #[tokio::test]
    async fn lista_alterna_e_remove() {
        let (_dir, a, mods) = com_mods("fabric");
        crate::arquivos::escrever(&mods, &[("ligeirinho.jar", b"x"), ("outro-1.0.jar", b"x"), ("leia-me.txt", b"x")]);

        let l = listar(&a, Tipo::Mod).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].protegido && l[0].nome == "Ligeirinho");
        assert_eq!(l[1].nome, "outro-1.0");

        let novo = alternar(&a, Tipo::Mod, "outro-1.0.jar", false).await.unwrap();
        assert_eq!(novo, "outro-1.0.jar.disabled");
        assert!(!listar(&a, Tipo::Mod).unwrap()[1].ativo);
        alternar(&a, Tipo::Mod, &novo, true).await.unwrap();
        assert!(mods.join("outro-1.0.jar").is_file());

        assert!(alternar(&a, Tipo::Mod, "ligeirinho.jar", false).await.is_err());
        assert!(remover(&a, Tipo::Mod, "ligeirinho.jar").await.is_err());
        remover(&a, Tipo::Mod, "outro-1.0.jar").await.unwrap();
        assert_eq!(listar(&a, Tipo::Mod).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn adiciona_so_a_extensao_certa() {
        let (dir, a) = instancia("forge", "26.3");
        let fora = tempfile::tempdir().unwrap();
        let jar = fora.path().join("meu-mod.jar");
        let zip = fora.path().join("pack.zip");
        crate::arquivos::escrever(fora.path(), &[("meu-mod.jar", b"x"), ("pack.zip", b"x")]);
        let ok = adicionar(&a, Tipo::Mod, &[jar.clone(), zip.clone()]).await.unwrap();
        assert_eq!(ok, vec!["meu-mod.jar"]);
        assert!(adicionar(&a, Tipo::Mod, &[zip.clone()]).await.is_err());
        assert_eq!(adicionar(&a, Tipo::Resourcepack, &[zip]).await.unwrap(), vec!["pack.zip"]);
        assert!(dir.path().join("resourcepacks/pack.zip").is_file());
    }

    /// Rede de verdade: `cargo test -p ligeirinho-core conteudo -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn instala_do_modrinth_com_dependencias() {
        let (dir, a) = instancia("fabric", "26.3");
        let http = crate::net::cliente();
        let p = buscar(&http, &a, Tipo::Mod, "mod menu", "relevance", 0, 25).await.unwrap();
        assert!(p.total > 0);
        let feitos = instalar(&http, &a, Tipo::Mod, "modmenu").await.unwrap();
        assert!(feitos.len() >= 2, "{feitos:?}"); // Mod Menu + Fabric API
        let l = listar(&a, Tipo::Mod).unwrap();
        assert!(l.iter().all(|i| i.origem.is_some() && i.ativo));
        // Shader puxa o Iris (e o Sodium, dependência dele).
        instalar(&http, &a, Tipo::Shader, "complementary-reimagined").await.unwrap();
        let slugs: Vec<String> = listar(&a, Tipo::Mod).unwrap().into_iter().filter_map(|i| i.origem.map(|o| o.slug)).collect();
        assert!(slugs.contains(&"iris".to_string()) && slugs.contains(&"sodium".to_string()), "{slugs:?}");
        boost(&http, &a, true).await.unwrap();
        assert!(boost_ativo(&a));
        assert!(std::fs::read_to_string(dir.path().join("options.txt")).unwrap().contains("simulationDistance:8"));
        boost(&http, &a, false).await.unwrap();
        assert!(!boost_ativo(&a));
        assert!(std::fs::read_to_string(dir.path().join("config/dynamic_fps.json")).unwrap().contains("\"download_natives\": false"));

        // 1.8.9 Forge: EntityCulling + useVbo.
        let (_pvp, f) = instancia("forge", "1.8.9");
        liga_boost_forge(&http, &f).await;
        assert!(listar(&a, Tipo::Mod).unwrap().iter().any(|i| !i.ativo));
    }

    #[test]
    fn boost_ajusta_so_as_opcoes_dele() {
        let (dir, a) = instancia("fabric", "26.3");
        std::fs::write(dir.path().join("options.txt"), "renderDistance:12\nsimulationDistance:12\ngraphicsMode:1\n").unwrap();
        ajustar_opcoes(dir.path(), opcoes_do_boost(&a)).unwrap();
        let t = std::fs::read_to_string(dir.path().join("options.txt")).unwrap();
        assert_eq!(t, "renderDistance:12\nsimulationDistance:8\ngraphicsMode:1\nbiomeBlendRadius:1\n");
    }

    #[test]
    fn dynamic_fps_do_boost_e_json_valido_e_nao_sobrescreve() {
        let config = dynamic_fps();
        let v: serde_json::Value = serde_json::from_str(&config).unwrap();
        assert_eq!(v["states"]["unfocused"]["frame_rate_target"], 30);
        assert_eq!(v["download_natives"], false);
        let dir = tempfile::tempdir().unwrap();
        let c = dir.path().join("config/dynamic_fps.json");
        configurar_se_faltar(&c, &config).unwrap();
        std::fs::write(&c, "meu").unwrap();
        configurar_se_faltar(&c, &config).unwrap();
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "meu");
    }

    /// Jar de mentira com o `fabric.mod.json` (ou `mcmod.info`) de um mod.
    fn jar_falso(caminho: &Path, arquivo: &str, json: &str) {
        let f = std::fs::File::create(caminho).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file(arquivo, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, json.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn acha_os_ids_dos_mods_ligados() {
        let (_dir, a, mods) = com_mods("fabric");
        jar_falso(&mods.join("sodium-do-modpack.jar"), "fabric.mod.json", r#"{"id":"sodium","name":"Sodium"}"#);
        jar_falso(&mods.join("lithium.jar.disabled"), "fabric.mod.json", r#"{"id":"lithium"}"#);
        jar_falso(&mods.join("velho.jar"), "mcmod.info", r#"[{"modid":"entityculling","name":"EntityCulling"}]"#);
        let ids = ids_ligados(&a);
        assert!(ids.contains("sodium") && ids.contains("entityculling"));
        assert!(!ids.contains("lithium"), "desligado não conta");
        assert_eq!(id_do_mod("ferrite-core"), "ferritecore");
        assert_eq!(id_do_mod("dynamic-fps"), "dynamic_fps");
    }

    #[tokio::test]
    async fn boost_recusa_mod_incompativel() {
        let (_dir, a, mods) = com_mods("fabric");
        jar_falso(&mods.join("optifabric.jar"), "fabric.mod.json", r#"{"id":"optifabric"}"#);
        let e = boost(&reqwest::Client::new(), &a, true).await.unwrap_err();
        assert!(e.to_string().contains("OptiFabric"), "{e}");
        assert!(!boost_ativo(&a));
    }

    #[tokio::test]
    async fn boost_na_1_8_9_com_ligeirinho_nao_instala_entityculling() {
        let (dir, a) = instancia("forge", "1.8.9");
        assert_eq!(mods_do_boost(&a), &["entityculling"]);
        crate::arquivos::escrever(dir.path(), &[("mods/ligeirinho.jar", b"x")]);
        assert!(mods_do_boost(&a).is_empty());
        assert!(boost_disponivel(&a));
        // Sem mod para baixar: liga sem rede.
        liga_boost_forge(&reqwest::Client::new(), &a).await;
        boost(&reqwest::Client::new(), &a, false).await.unwrap();
        assert!(!boost_ativo(&a));
    }

    #[test]
    fn boost_por_versao() {
        let a = |l: &'static str, v: &str| Alvo { pasta: PathBuf::new(), loader: l, versao: v.into() };
        assert_eq!(mods_do_boost(&a("fabric", "1.21.1")).len(), 7);
        assert_eq!(mods_do_boost(&a("forge", "1.8.9")), &["entityculling"]);
        assert!(mods_do_boost(&a("forge", "1.12.2")).is_empty());
        assert!(mods_do_boost(&a("vanilla", "1.21.1")).is_empty());
    }

    #[test]
    fn loaders_de_mod_por_instancia() {
        assert_eq!(loaders_de_mod("quilt", "1.21.1"), ["quilt", "fabric"]);
        assert_eq!(loaders_de_mod("neoforge", "1.20.1"), ["neoforge", "forge"]);
        assert_eq!(loaders_de_mod("neoforge", "1.21.1"), ["neoforge"]);
        assert_eq!(loaders_de_mod("forge", "1.20.1"), ["forge"]);
        let a = Alvo { pasta: PathBuf::new(), loader: "quilt", versao: "1.21.1".into() };
        assert!(a.aceita_shaders() && a.loaders(Tipo::Mod).contains(&"fabric"));
        assert!(!Alvo { loader: "forge", ..a }.aceita_shaders());
    }

    #[tokio::test]
    async fn vanilla_so_aceita_resource_packs() {
        let (_dir, a) = instancia("vanilla", "1.21.1");
        assert!(instalar(&reqwest::Client::new(), &a, Tipo::Mod, "sodium").await.is_err());
        assert!(a.aceita(Tipo::Resourcepack).is_ok());
    }

    #[tokio::test]
    async fn shaders_na_1_8_9_explicam_o_optifine() {
        let (_dir, a) = instancia("forge", "26.3");
        let e = instalar(&reqwest::Client::new(), &a, Tipo::Shader, "complementary").await.unwrap_err();
        assert!(e.to_string().contains("OptiFine"));
    }
}

#[cfg(test)]
mod testes_quantidade {
    use super::*;

    #[test]
    fn so_aceita_25_50_100_200() {
        assert_eq!(quantidade_valida(50), 50);
        assert_eq!(quantidade_valida(200), 200);
        assert_eq!(quantidade_valida(20), 25);
        assert_eq!(quantidade_valida(1000), 25);
    }
}
