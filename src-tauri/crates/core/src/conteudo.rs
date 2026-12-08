//! Mods, resource packs e shaders de cada instância (Fase 5, tela "Mods e conteúdo").
//!
//! Os arquivos ficam nas pastas de sempre da instância (`mods/`, `resourcepacks/`, `shaderpacks/`).
//! Desativar = renomear para `<arquivo>.disabled`, como no Prism e no Modrinth App.
//! O que veio do Modrinth fica anotado em `<instância>/conteudo-ligeirinho.json`, para mostrar
//! nome e ícone, saber o que já está instalado e atualizar trocando o arquivo antigo.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::download::{self, Tarefa};
use crate::{Erro, Resultado};

const API: &str = "https://api.modrinth.com/v2";
const INDICE: &str = "conteudo-ligeirinho.json";
const DESATIVADO: &str = ".disabled";
/// O mod do Ligeirinho é instalado pelo launcher e não pode ser mexido pela tela.
const MOD_LIGEIRINHO: &str = "ligeirinho.jar";
/// Boost de desempenho (Fabric): só mods que deixam o jogo mais leve sem mudar o visual.
/// Sodium no padrão desenha igual ao vanilla; os outros otimizam lógica, memória, entidades
/// escondidas e o FPS com a janela fora de foco. MoreCulling, C2ME e Krypton ficaram de fora
/// (mudam o visual ou são instáveis).
pub const BOOST: [&str; 7] = ["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "dynamic-fps", "badoptimizations"];

/// Opções do jogo que o Boost ajusta: pouco visível, ganho grande.
/// - simulationDistance 8: entidades e plantações longe param de ser simuladas (não muda o que se vê);
/// - biomeBlendRadius 1: transição de cor entre biomas um pouco mais curta, chunks carregam bem mais rápido.
const OPCOES_BOOST: [(&str, &str); 2] = [("simulationDistance", "8"), ("biomeBlendRadius", "1")];

/// G1 ajustado para cliente: pausas menores de coleta de lixo (menos travadinhas).
pub const JVM_BOOST: [&str; 6] = [
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=50",
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:G1NewSizePercent=20",
    "-XX:G1ReservePercent=20",
];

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
        match s {
            "mod" => Some(Self::Mod),
            "resourcepack" => Some(Self::Resourcepack),
            "shader" => Some(Self::Shader),
            _ => None,
        }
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
    /// Shaders precisam de Iris (Fabric). Na 1.8.9 só com OptiFine, que o Ligeirinho não redistribui.
    pub fn aceita_shaders(&self) -> bool {
        self.loader == "fabric"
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
            Tipo::Mod => vec![self.loader],
            Tipo::Resourcepack => vec!["minecraft"],
            Tipo::Shader => vec!["iris"],
        }
    }
}

/// De onde veio um arquivo instalado pelo Modrinth.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
    std::fs::read(pasta.join(INDICE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// O que veio do Modrinth nesta instância (arquivo → origem), para exportar .mrpack.
pub fn origens(pasta_instancia: &Path) -> BTreeMap<String, Origem> {
    ler_indice(pasta_instancia).arquivos
}

fn salvar_indice(pasta: &Path, indice: &Indice) -> Resultado<()> {
    std::fs::create_dir_all(pasta).map_err(|e| Erro::io(pasta, e))?;
    let destino = pasta.join(INDICE);
    let tmp = pasta.join(format!("{INDICE}.tmp"));
    let json = serde_json::to_vec_pretty(indice).map_err(|e| Erro::Validacao(e.to_string()))?;
    std::fs::write(&tmp, json).map_err(|e| Erro::io(&tmp, e))?;
    std::fs::rename(&tmp, &destino).map_err(|e| Erro::io(&destino, e))
}

/// O nome vem do webview: só um nome de arquivo, nunca um caminho.
fn nome_seguro(nome: &str) -> Resultado<&str> {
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
    let arquivo = std::fs::File::open(caminho).ok()?;
    let mut zip = zip::ZipArchive::new(arquivo).ok()?;
    let mut ler = |nome: &str| -> Option<serde_json::Value> {
        let mut entrada = zip.by_name(nome).ok()?;
        let mut texto = String::new();
        entrada.read_to_string(&mut texto).ok()?;
        serde_json::from_str(&texto).ok()
    };
    let texto = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    if let Some(v) = ler("fabric.mod.json") {
        return Some((texto(&v, "name").or_else(|| texto(&v, "id"))?, texto(&v, "version")));
    }
    // mcmod.info: uma lista de mods, ou { "modList": [...] } no formato 2.
    let v = ler("mcmod.info")?;
    let primeiro = v.as_array().and_then(|l| l.first().cloned()).or_else(|| v.get("modList").and_then(|l| l.as_array()).and_then(|l| l.first().cloned()))?;
    let versao = texto(&primeiro, "version").filter(|s| !s.contains("${"));
    Some((texto(&primeiro, "name")?, versao))
}

/// "sodium-fabric-0.6.0.jar" → "sodium-fabric-0.6.0".
fn nome_do_arquivo(nome: &str) -> String {
    let base = sem_desativado(nome);
    base.rsplit_once('.').map_or(base, |(n, _)| n).to_string()
}

pub fn listar(alvo: &Alvo, tipo: Tipo) -> Resultado<Vec<Instalado>> {
    let pasta = alvo.pasta_tipo(tipo);
    let indice = ler_indice(&alvo.pasta);
    let Ok(entradas) = std::fs::read_dir(&pasta) else { return Ok(Vec::new()) };
    let mut lista = Vec::new();
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        let Some(arquivo) = caminho.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        let meta = match entrada.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        // Resource packs e shaders também podem ser pastas.
        let pasta_de_pacote = meta.is_dir() && tipo != Tipo::Mod;
        if arquivo.starts_with('.') || !(pasta_de_pacote || (meta.is_file() && extensao_aceita(tipo, &arquivo))) {
            continue;
        }
        let ativo = !arquivo.ends_with(DESATIVADO);
        let protegido = tipo == Tipo::Mod && arquivo == MOD_LIGEIRINHO;
        let origem = indice.arquivos.get(sem_desativado(&arquivo)).cloned();
        let (nome, versao) = if protegido {
            ("Ligeirinho".to_string(), None)
        } else if let Some(o) = &origem {
            (o.titulo.clone(), Some(o.versao.clone()))
        } else if tipo == Tipo::Mod {
            metadados_jar(&caminho).unwrap_or_else(|| (nome_do_arquivo(&arquivo), None))
        } else {
            (nome_do_arquivo(&arquivo), None)
        };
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
pub async fn buscar(http: &reqwest::Client, alvo: &Alvo, tipo: Tipo, termo: &str, ordem: &str, offset: u32) -> Resultado<Pagina> {
    alvo.aceita(tipo)?;
    let mut facetas = vec![vec![format!("project_type:{}", tipo.modrinth())], vec![format!("versions:{}", alvo.versao)]];
    match tipo {
        Tipo::Mod => facetas.push(vec![format!("categories:{}", alvo.loader)]),
        Tipo::Shader => facetas.push(vec!["categories:iris".into()]),
        Tipo::Resourcepack => {}
    }
    pesquisar(http, &facetas, termo, ordem, offset).await
}

/// Busca no Modrinth com as facetas prontas (também usada pelos modpacks).
pub(crate) async fn pesquisar(http: &reqwest::Client, facetas: &[Vec<String>], termo: &str, ordem: &str, offset: u32) -> Resultado<Pagina> {
    let ordem = match ordem {
        "downloads" | "updated" => ordem,
        _ => "relevance",
    };
    let mut url = url::Url::parse(&format!("{API}/search")).expect("url fixa");
    url.query_pairs_mut()
        .append_pair("query", termo.trim())
        .append_pair("facets", &serde_json::to_string(facetas).expect("facetas"))
        .append_pair("index", ordem)
        .append_pair("limit", "20")
        .append_pair("offset", &offset.to_string());
    let r: BuscaModrinth = crate::net::json(http, url.as_str()).await?;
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
    Ok(Pagina { itens, total: r.total_hits })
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
    nome_seguro(projeto)?;
    alvo.aceita(tipo)?;
    if tipo == Tipo::Shader && !alvo.aceita_shaders() {
        return Err(Erro::Validacao("Shaders precisam do OptiFine na 1.8.9, e o Ligeirinho não pode distribuí-lo. Use a versão mais recente (com Iris).".into()));
    }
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
        let ja_tem = indice.arquivos.values().any(|o| o.projeto == id || o.slug == id);
        // Dependência que já está lá fica como está; o projeto pedido é atualizado.
        if ja_tem && !principal {
            continue;
        }
        let info: ProjetoModrinth = crate::net::json(http, &format!("{API}/project/{id}")).await?;
        if !principal && indice.arquivos.values().any(|o| o.projeto == info.id) {
            continue;
        }
        let Some(versao) = melhor_versao(http, alvo, tipo_atual, &info.id).await? else {
            if principal {
                return Err(Erro::Validacao(format!("{} não tem versão para {} {}.", info.title, alvo.versao, rotulo_loader(alvo.loader))));
            }
            continue;
        };
        let Some(arquivo) = versao.files.iter().find(|f| f.primary).or(versao.files.first()) else { continue };
        let nome = nome_seguro(&arquivo.filename)?.to_string();
        if !extensao_aceita(tipo_atual, &nome) {
            return Err(Erro::Validacao(format!("{} veio num formato inesperado ({nome}).", info.title)));
        }
        let pasta = alvo.pasta_tipo(tipo_atual);
        download::baixar_todos(
            http,
            vec![Tarefa { url: arquivo.url.clone(), caminho: pasta.join(&nome), sha1: arquivo.hashes.get("sha1").cloned(), tamanho: Some(arquivo.size) }],
            None,
        )
        .await?;
        // Atualização: some o arquivo antigo do mesmo projeto (ligado ou desligado).
        let antigos: Vec<String> = indice.arquivos.iter().filter(|(n, o)| o.projeto == info.id && **n != nome).map(|(n, _)| n.clone()).collect();
        for antigo in antigos {
            let _ = std::fs::remove_file(pasta.join(&antigo));
            let _ = std::fs::remove_file(pasta.join(format!("{antigo}{DESATIVADO}")));
            indice.arquivos.remove(&antigo);
        }
        let _ = std::fs::remove_file(pasta.join(format!("{nome}{DESATIVADO}")));
        indice.arquivos.insert(
            nome,
            Origem { projeto: info.id.clone(), slug: info.slug, titulo: info.title.clone(), icone: info.icon_url.filter(|u| !u.is_empty()), versao: versao.version_number, url: Some(arquivo.url.clone()) },
        );
        salvar_indice(&alvo.pasta, &indice)?;
        instalados.push(info.title);
        for dep in versao.dependencies.iter().filter(|d| d.dependency_type == "required") {
            if let Some(p) = &dep.project_id {
                fila.push_back((p.clone(), Tipo::Mod, false));
            }
        }
    }
    Ok(instalados)
}

fn rotulo_loader(loader: &str) -> &'static str {
    match loader {
        "forge" => "Forge",
        "fabric" => "Fabric",
        _ => "este loader",
    }
}

/// Liga o Boost: instala o que falta e reativa o que estava desligado. Desligar só desativa
/// (os arquivos ficam, para religar sem baixar de novo).
pub async fn boost(http: &reqwest::Client, alvo: &Alvo, ligar: bool) -> Resultado<()> {
    if alvo.loader != "fabric" {
        return Err(Erro::Validacao("O Boost é para a versão mais recente (Fabric). Na 1.8.9, o desempenho vem do Patcher no modpack.".into()));
    }
    let trava = TRAVA.lock().await;
    let indice = ler_indice(&alvo.pasta);
    let pasta = alvo.pasta_tipo(Tipo::Mod);
    let do_boost: Vec<String> = indice.arquivos.iter().filter(|(_, o)| BOOST.contains(&o.slug.as_str())).map(|(n, _)| n.clone()).collect();
    for nome in &do_boost {
        let (de, para) = if ligar { (format!("{nome}{DESATIVADO}"), nome.clone()) } else { (nome.clone(), format!("{nome}{DESATIVADO}")) };
        if pasta.join(&de).is_file() {
            std::fs::rename(pasta.join(&de), pasta.join(&para)).map_err(|e| erro_em_uso(&pasta.join(&de), e))?;
        }
    }
    drop(trava);
    if ligar {
        let tem: HashSet<String> = indice.arquivos.values().map(|o| o.slug.clone()).collect();
        for slug in BOOST.iter().filter(|s| !tem.contains(**s)) {
            instalar(http, alvo, Tipo::Mod, slug).await?;
        }
        ajustar_opcoes(&alvo.pasta)?;
    }
    Ok(())
}

/// Boost ligado = todos os mods dele instalados e ativos.
pub fn boost_ativo(alvo: &Alvo) -> bool {
    if alvo.loader != "fabric" {
        return false;
    }
    let indice = ler_indice(&alvo.pasta);
    let pasta = alvo.pasta_tipo(Tipo::Mod);
    BOOST.iter().all(|slug| indice.arquivos.iter().any(|(nome, o)| o.slug == *slug && pasta.join(nome).is_file()))
}

/// Grava as opções do Boost no `options.txt`, mantendo o resto. Sem o arquivo, cria só com elas
/// (o jogo completa o que faltar).
fn ajustar_opcoes(pasta: &Path) -> Resultado<()> {
    let caminho = pasta.join("options.txt");
    let atual = std::fs::read_to_string(&caminho).unwrap_or_default();
    let mut linhas: Vec<String> = atual.lines().map(str::to_string).collect();
    for (chave, valor) in OPCOES_BOOST {
        let nova = format!("{chave}:{valor}");
        match linhas.iter_mut().find(|l| l.split_once(':').is_some_and(|(k, _)| k == chave)) {
            Some(l) => *l = nova,
            None => linhas.push(nova),
        }
    }
    std::fs::create_dir_all(pasta).map_err(|e| Erro::io(pasta, e))?;
    std::fs::write(&caminho, linhas.join("\n") + "\n").map_err(|e| Erro::io(&caminho, e))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn alvo(dir: &Path, loader: &'static str) -> Alvo {
        Alvo { pasta: dir.to_path_buf(), loader, versao: "26.3".into() }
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
        let dir = tempfile::tempdir().unwrap();
        let a = alvo(dir.path(), "fabric");
        let mods = dir.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("ligeirinho.jar"), b"x").unwrap();
        std::fs::write(mods.join("outro-1.0.jar"), b"x").unwrap();
        std::fs::write(mods.join("leia-me.txt"), b"x").unwrap();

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
        let dir = tempfile::tempdir().unwrap();
        let fora = tempfile::tempdir().unwrap();
        let a = alvo(dir.path(), "forge");
        let jar = fora.path().join("meu-mod.jar");
        let zip = fora.path().join("pack.zip");
        std::fs::write(&jar, b"x").unwrap();
        std::fs::write(&zip, b"x").unwrap();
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
        let dir = tempfile::tempdir().unwrap();
        let a = alvo(dir.path(), "fabric");
        let http = crate::net::cliente();
        let p = buscar(&http, &a, Tipo::Mod, "mod menu", "relevance", 0).await.unwrap();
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
        assert!(listar(&a, Tipo::Mod).unwrap().iter().any(|i| !i.ativo));
    }

    #[test]
    fn boost_ajusta_so_as_opcoes_dele() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("options.txt"), "renderDistance:12\nsimulationDistance:12\ngraphicsMode:1\n").unwrap();
        ajustar_opcoes(dir.path()).unwrap();
        let t = std::fs::read_to_string(dir.path().join("options.txt")).unwrap();
        assert_eq!(t, "renderDistance:12\nsimulationDistance:8\ngraphicsMode:1\nbiomeBlendRadius:1\n");
    }

    #[tokio::test]
    async fn vanilla_so_aceita_resource_packs() {
        let dir = tempfile::tempdir().unwrap();
        let a = Alvo { pasta: dir.path().to_path_buf(), loader: "vanilla", versao: "1.21.1".into() };
        assert!(instalar(&reqwest::Client::new(), &a, Tipo::Mod, "sodium").await.is_err());
        assert!(a.aceita(Tipo::Resourcepack).is_ok());
    }

    #[tokio::test]
    async fn shaders_na_1_8_9_explicam_o_optifine() {
        let dir = tempfile::tempdir().unwrap();
        let a = alvo(dir.path(), "forge");
        let e = instalar(&reqwest::Client::new(), &a, Tipo::Shader, "complementary").await.unwrap_err();
        assert!(e.to_string().contains("OptiFine"));
    }
}
