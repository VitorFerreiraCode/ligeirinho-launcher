//! Instâncias: as duas prontas (PvP clássico e Mais recente) e as criadas pelo jogador.
//!
//! Cada instância criada tem a pasta `instancias/<id>/` com `instancia-ligeirinho.json`
//! (nome, versão, loader). As prontas vivem no código e não podem ser apagadas.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::desempenho::Perfil;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

const ARQUIVO: &str = "instancia-ligeirinho.json";
/// Ícone escolhido (`bloco:<nome>` ou `imagem`), igual para prontas e criadas.
const ARQUIVO_ICONE: &str = "icone-ligeirinho.txt";
const IMAGEM_ICONE: &str = "icone.png";
/// Perfil de desempenho escolhido só para a instância (sem o arquivo, vale o das Configurações).
const ARQUIVO_PERFIL: &str = "perfil-ligeirinho.txt";
/// Memória, Java e argumentos só desta instância (sem o arquivo, valem as Configurações).
const ARQUIVO_JVM: &str = "jvm-ligeirinho.json";
/// Última vez e tempo total jogado. Fica fora do `instancia-ligeirinho.json`, como o ícone.
const ARQUIVO_JOGADO: &str = "jogado-ligeirinho.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Jogado {
    ultimo: Option<String>,
    #[serde(default)]
    total_s: u64,
}

fn ler_jogado(pasta: &Path) -> Jogado {
    crate::arquivos::ler_json_ou_padrao(&pasta.join(ARQUIVO_JOGADO))
}

fn gravar_jogado(pasta: &Path, j: &Jogado) -> Resultado<()> {
    crate::arquivos::gravar_na_pasta(pasta, ARQUIVO_JOGADO, serde_json::to_vec(j).expect("serializa"))
}

/// Lê o `jogado` da instância, aplica `mudar` e grava.
fn atualizar_jogado(p: &Pastas, id: &str, mudar: impl FnOnce(&mut Jogado)) -> Resultado<()> {
    if !id_seguro(id) {
        return Err(Erro::Validacao("instância inválida".into()));
    }
    let pasta = p.instancia(id);
    let mut j = ler_jogado(&pasta);
    mudar(&mut j);
    gravar_jogado(&pasta, &j)
}

/// O jogo abriu agora: vira a primeira do "continuar jogando".
pub fn registrar_inicio(p: &Pastas, id: &str) -> Resultado<()> {
    atualizar_jogado(p, id, |j| j.ultimo = Some(chrono::Utc::now().to_rfc3339()))
}

/// O jogo fechou depois de `segundos` aberto.
pub fn registrar_tempo(p: &Pastas, id: &str, segundos: u64) -> Resultado<()> {
    atualizar_jogado(p, id, |j| j.total_s = j.total_s.saturating_add(segundos))
}
/// Imagem enviada pelo jogador: PNG pequeno (a tela já reduz para 128×128).
const MAX_IMAGEM: usize = 512 * 1024;

/// Loaders que o núcleo sabe instalar (os nomes de [`crate::loaders::Loader::nome`]).
pub const LOADERS: [&str; 5] = ["vanilla", "fabric", "forge", "neoforge", "quilt"];

fn loader_valido(loader: &str) -> Resultado<()> {
    if LOADERS.contains(&loader) { Ok(()) } else { Err(Erro::Validacao("Loader desconhecido.".into())) }
}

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
    /// `vanilla`, `fabric`, `forge`, `neoforge` ou `quilt`.
    pub loader: String,
    /// Versão do loader fixada (a que o modpack pede). Sem ela, vale a recomendada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versao_loader: Option<String>,
    #[serde(default)]
    pub descricao: String,
    /// Uma das duas prontas: não dá para renomear nem apagar.
    #[serde(default)]
    pub fixa: bool,
    #[serde(default)]
    pub criada_em: Option<String>,
    #[serde(default)]
    pub modpack: Option<Modpack>,
    /// `bloco:<nome>` (desenhado pela tela) ou `imagem` (ver `icone_dados`).
    #[serde(default, skip_deserializing)]
    pub icone: String,
    /// A imagem enviada, como data URL, quando `icone == "imagem"`.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub icone_dados: Option<String>,
    /// Quando foi aberta pela última vez (RFC 3339), de `jogado.json`. Ordena o "continuar jogando".
    #[serde(default, skip_deserializing)]
    pub ultimo_jogo: Option<String>,
    /// Tempo total com o jogo aberto, em segundos.
    #[serde(default, skip_deserializing)]
    pub tempo_jogado_s: u64,
    /// Perfil de desempenho só desta instância; `None` segue as Configurações.
    #[serde(default, skip_deserializing)]
    pub perfil: Option<String>,
}

fn fixas() -> [Instancia; 2] {
    let f = |id: &str, nome: &str, versao: &str, loader: &str, descricao: &str, icone: &str| Instancia {
        id: id.into(),
        nome: nome.into(),
        versao: versao.into(),
        loader: loader.into(),
        versao_loader: None,
        descricao: descricao.into(),
        fixa: true,
        criada_em: None,
        modpack: None,
        icone: icone.into(),
        icone_dados: None,
        ultimo_jogo: None,
        tempo_jogado_s: 0,
        perfil: None,
    };
    [
        f("pvp-classico", "PvP clássico", "1.8.9", "forge", "Ligeirinho Client com seus mods Forge de PvP.", "bloco:obsidiana"),
        f("mais-recente", "Mais recente", "26.3", "fabric", "A versão nova do jogo, com o Boost de desempenho.", "bloco:ametista"),
    ]
}

fn pasta_raiz(p: &Pastas) -> PathBuf {
    p.raiz.join("instancias")
}

fn ler(pasta: &Path) -> Option<Instancia> {
    crate::arquivos::ler_json::<Instancia>(&pasta.join(ARQUIVO))
}

/// Ícone padrão de quem nunca escolheu: um bloco que depende do id (sempre o mesmo).
const BLOCOS_PADRAO: [&str; 8] = ["grama", "pedra", "madeira", "areia", "diamante", "esmeralda", "neve", "abobora"];

fn com_icone(p: &Pastas, mut i: Instancia) -> Instancia {
    let pasta = p.instancia(&i.id);
    let jogado = ler_jogado(&pasta);
    i.ultimo_jogo = jogado.ultimo;
    i.tempo_jogado_s = jogado.total_s;
    i.perfil = std::fs::read_to_string(pasta.join(ARQUIVO_PERFIL)).ok().map(|t| t.trim().to_string()).filter(|t| Perfil::de_texto(t).is_some());
    match std::fs::read_to_string(pasta.join(ARQUIVO_ICONE)).map(|t| t.trim().to_string()) {
        Ok(t) if t == "imagem" => match std::fs::read(pasta.join(IMAGEM_ICONE)) {
            Ok(png) => {
                use base64::Engine;
                i.icone = "imagem".into();
                i.icone_dados = Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)));
            }
            Err(_) => {}
        },
        Ok(t) if bloco_valido(&t) => i.icone = t,
        _ => {}
    }
    if i.icone.is_empty() {
        let n = i.id.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
        i.icone = format!("bloco:{}", BLOCOS_PADRAO[n % BLOCOS_PADRAO.len()]);
    }
    i
}

fn bloco_valido(t: &str) -> bool {
    t.strip_prefix("bloco:").is_some_and(|b| !b.is_empty() && b.len() <= 32 && b.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
}

/// Troca o ícone: `bloco:<nome>`, ou `imagem` com um PNG em data URL (`data:image/png;base64,...`).
pub fn definir_icone(p: &Pastas, id: &str, icone: &str, imagem: Option<&str>) -> Resultado<Instancia> {
    let i = achar(p, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))?;
    let pasta = p.instancia(&i.id);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    if icone == "imagem" {
        use base64::Engine;
        let dados = imagem.and_then(|d| d.strip_prefix("data:image/png;base64,")).ok_or_else(|| Erro::Validacao("Envie a imagem como PNG.".into()))?;
        let png = base64::engine::general_purpose::STANDARD.decode(dados).map_err(|_| Erro::Validacao("Imagem inválida.".into()))?;
        if png.len() > MAX_IMAGEM || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(Erro::Validacao("Use uma imagem PNG de até 512 KB.".into()));
        }
        let destino = pasta.join(IMAGEM_ICONE);
        std::fs::write(&destino, png).map_err(|e| Erro::io(&destino, e))?;
    } else if !bloco_valido(icone) {
        return Err(Erro::Validacao("Ícone inválido.".into()));
    } else {
        let _ = std::fs::remove_file(pasta.join(IMAGEM_ICONE));
    }
    let destino = pasta.join(ARQUIVO_ICONE);
    std::fs::write(&destino, icone).map_err(|e| Erro::io(&destino, e))?;
    achar(p, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))
}

/// Memória, Java e argumentos do Java só desta instância. Tudo vazio = segue as Configurações.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AjustesJvm {
    /// Memória máxima (`-Xmx`). None = a das Configurações ou a automática.
    pub memoria_mb: Option<u32>,
    /// Memória inicial (`-Xms`). None = a das Configurações ou a automática.
    pub memoria_min_mb: Option<u32>,
    /// Executável do Java. None = o das Configurações ou o automático.
    pub java: Option<String>,
    /// Argumentos extras, depois dos das Configurações.
    pub jvm_extra: String,
}

impl AjustesJvm {
    /// Corrige valores fora do lugar (arquivo editado à mão): memória dentro da RAM, mínima até a
    /// máxima, caminho do Java aparado e argumentos com tamanho limitado.
    pub fn normalizar(mut self, memoria_total_mb: u64) -> Self {
        use crate::desempenho::{limitar_maxima, limitar_minima};
        self.memoria_mb = self.memoria_mb.map(|m| limitar_maxima(m, memoria_total_mb));
        self.memoria_min_mb = self.memoria_min_mb.map(|m| limitar_minima(m, memoria_total_mb));
        if let (Some(max), Some(min)) = (self.memoria_mb, self.memoria_min_mb) {
            self.memoria_min_mb = Some(min.min(max));
        }
        self.java = self.java.as_deref().and_then(crate::config::caminho_java_valido);
        self.jvm_extra = self.jvm_extra.trim().chars().take(crate::config::MAX_JVM_EXTRA).collect();
        self
    }

    /// Argumentos extras válidos (os proibidos das Configurações também ficam de fora).
    pub fn argumentos_jvm(&self) -> Vec<String> {
        crate::config::filtrar_jvm(&self.jvm_extra)
    }
}

/// Os ajustes de Java da instância, já corrigidos.
pub fn ler_jvm(p: &Pastas, id: &str, memoria_total_mb: u64) -> AjustesJvm {
    if !id_seguro(id) {
        return AjustesJvm::default();
    }
    crate::arquivos::ler_json_ou_padrao::<AjustesJvm>(&p.instancia(id).join(ARQUIVO_JVM)).normalizar(memoria_total_mb)
}

/// Grava os ajustes de Java da instância (corrigidos); tudo vazio apaga o arquivo.
pub fn definir_jvm(p: &Pastas, id: &str, ajustes: AjustesJvm, memoria_total_mb: u64) -> Resultado<AjustesJvm> {
    let i = achar(p, id).ok_or_else(|| Erro::Validacao("Instância não encontrada.".into()))?;
    let pasta = p.instancia(&i.id);
    let ajustes = ajustes.normalizar(memoria_total_mb);
    let destino = pasta.join(ARQUIVO_JVM);
    if ajustes == AjustesJvm::default() {
        if destino.exists() {
            std::fs::remove_file(&destino).map_err(|e| Erro::io(&destino, e))?;
        }
    } else {
        crate::arquivos::gravar_na_pasta(&pasta, ARQUIVO_JVM, serde_json::to_vec_pretty(&ajustes).expect("serializa"))?;
    }
    Ok(ajustes)
}

/// Perfil de desempenho só desta instância; `None` volta a seguir as Configurações.
pub fn definir_perfil(p: &Pastas, id: &str, perfil: Option<&str>) -> Resultado<Instancia> {
    let nao_achou = || Erro::Validacao("Instância não encontrada.".into());
    let pasta = p.instancia(&achar(p, id).ok_or_else(nao_achou)?.id);
    match perfil {
        None => {
            let destino = pasta.join(ARQUIVO_PERFIL);
            if destino.exists() {
                std::fs::remove_file(&destino).map_err(|e| Erro::io(&destino, e))?;
            }
        }
        Some(t) if Perfil::de_texto(t).is_some() => crate::arquivos::gravar_na_pasta(&pasta, ARQUIVO_PERFIL, t.as_bytes().to_vec())?,
        Some(_) => return Err(Erro::Validacao("Perfil de desempenho desconhecido.".into())),
    }
    achar(p, id).ok_or_else(nao_achou)
}

fn gravar(p: &Pastas, i: &Instancia) -> Resultado<()> {
    let pasta = p.instancia(&i.id);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    // O ícone mora em arquivo próprio; não vai para o JSON.
    let limpa = Instancia { icone: String::new(), icone_dados: None, ..i.clone() };
    let json = serde_json::to_vec_pretty(&limpa).map_err(|e| Erro::Validacao(e.to_string()))?;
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
    lista.into_iter().map(|i| com_icone(p, i)).collect()
}

pub fn achar(p: &Pastas, id: &str) -> Option<Instancia> {
    if !id_seguro(id) {
        return None;
    }
    fixas().into_iter().find(|i| i.id == id).or_else(|| ler(&p.instancia(id))).map(|i| com_icone(p, i))
}

fn id_seguro(id: &str) -> bool {
    crate::texto::texto_restrito(id, 64, &['-']) && !id.chars().any(|c| c.is_ascii_uppercase())
}

/// "Survival da Galera!" → "survival-da-galera" (sem acento), único na pasta.
fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }
}

/// "Survival da Galera!" → "survival-da-galera" (até 40 caracteres; "instancia" se não sobrar nada).
fn slug(nome: &str) -> String {
    let mut base = String::new();
    for c in nome.to_lowercase().chars().map(sem_acento) {
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if !base.ends_with('-') && !base.is_empty() {
            base.push('-');
        }
    }
    let base: String = base.trim_end_matches('-').chars().take(40).collect();
    if base.is_empty() { "instancia".to_string() } else { base }
}

fn gerar_id(p: &Pastas, nome: &str) -> String {
    let base = slug(nome);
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
    loader_valido(loader)?;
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
        versao_loader: None,
        descricao: String::new(),
        fixa: false,
        criada_em: Some(chrono::Utc::now().to_rfc3339()),
        modpack,
        icone: String::new(),
        icone_dados: None,
        ultimo_jogo: None,
        tempo_jogado_s: 0,
        perfil: None,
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

/// Troca o loader (a vanilla vira fabric ao ganhar o Ligeirinho). O loader é instalado ao jogar.
pub fn trocar_loader(p: &Pastas, id: &str, loader: &str) -> Resultado<Instancia> {
    let mut i = editavel(p, id)?;
    loader_valido(loader)?;
    // Outro loader: a versão fixada era do antigo.
    if i.loader != loader {
        i.versao_loader = None;
    }
    i.loader = loader.into();
    gravar(p, &i)?;
    Ok(achar(p, id).unwrap_or(i))
}

/// Fixa a versão do loader (a que o modpack pede). `None` volta para a recomendada.
pub fn fixar_versao_loader(p: &Pastas, id: &str, versao: Option<&str>) -> Resultado<Instancia> {
    let mut i = editavel(p, id)?;
    if versao.is_some_and(|v| !crate::texto::texto_seguro(v)) {
        return Err(Erro::Validacao("Versão do loader inválida.".into()));
    }
    i.versao_loader = versao.map(str::to_string);
    gravar(p, &i)?;
    Ok(achar(p, id).unwrap_or(i))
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
    let mut nova = criar(p, &nome, &orig.versao, &orig.loader, orig.modpack.clone())?;
    if orig.versao_loader.is_some() {
        nova.versao_loader = orig.versao_loader.clone();
        gravar(p, &nova)?;
    }
    let de = p.instancia(&orig.id);
    if de.is_dir() {
        let para = p.instancia(&nova.id);
        copiar_pasta(&de, &para).map_err(|e| Erro::io(&para, e))?;
        // A cópia levou o arquivo da original; grava o da nova por cima.
        gravar(p, &nova)?;
        // O mod do Ligeirinho é instalado pelo launcher só na instância pronta.
        let _ = std::fs::remove_file(para.join("mods").join("ligeirinho.jar"));
        // A cópia começa sem histórico de jogo.
        let _ = std::fs::remove_file(para.join(ARQUIVO_JOGADO));
    }
    Ok(achar(p, &nova.id).unwrap_or(nova))
}

// --- Versões disponíveis ------------------------------------------------------

/// Versões que dá para criar com cada loader (só lançamentos, mais novas primeiro).
pub async fn versoes(http: &reqwest::Client, loader: &str) -> Resultado<Vec<String>> {
    match loader {
        "forge" => crate::loaders::jogos_forge(http).await,
        "neoforge" => crate::loaders::jogos_neoforge(http).await,
        "fabric" => crate::loaders::jogos_meta(http, crate::loaders::Loader::Fabric).await,
        "quilt" => crate::loaders::jogos_meta(http, crate::loaders::Loader::Quilt).await,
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

    /// Como [`Pastas::temporarias`], com uma instância Fabric 26.3 criada com `nome`.
    fn com_instancia(nome: &str) -> (tempfile::TempDir, Pastas, Instancia) {
        let (dir, p) = Pastas::temporarias();
        let i = criar(&p, nome, "26.3", "fabric", None).unwrap();
        (dir, p, i)
    }

    #[test]
    fn guarda_ultimo_jogo_e_tempo() {
        let (_dir, p) = Pastas::temporarias();
        assert!(achar(&p, "pvp-classico").unwrap().ultimo_jogo.is_none());
        registrar_inicio(&p, "pvp-classico").unwrap();
        registrar_tempo(&p, "pvp-classico", 90).unwrap();
        registrar_tempo(&p, "pvp-classico", 30).unwrap();
        let i = achar(&p, "pvp-classico").unwrap();
        assert!(i.ultimo_jogo.is_some());
        assert_eq!(i.tempo_jogado_s, 120);
        assert!(registrar_inicio(&p, "../fora").is_err());

        let minha = criar(&p, "Minha", "26.3", "fabric", None).unwrap();
        registrar_inicio(&p, &minha.id).unwrap();
        let copia = duplicar(&p, &minha.id).unwrap();
        assert!(copia.ultimo_jogo.is_none());
    }

    #[test]
    fn cria_renomeia_duplica_e_remove() {
        let (_dir, p, i) = com_instancia("Survival da Galera!");
        assert_eq!(i.id, "survival-da-galera");
        let i2 = criar(&p, "Survival da Galera", "26.3", "fabric", None).unwrap();
        assert_eq!(i2.id, "survival-da-galera-2");

        // Um mod (vai na cópia) e a pasta de logs (fica para trás).
        let pasta = p.instancia(&i.id);
        crate::arquivos::escrever(&pasta, &[("mods/a.jar", b"x"), ("logs/latest.log", b"x")]);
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
        let (_dir, p) = Pastas::temporarias();
        crate::arquivos::escrever(&p.instancia("pvp-classico"), &[("mods/ligeirinho.jar", b"x"), ("mods/outro.jar", b"x")]);
        let c = duplicar(&p, "pvp-classico").unwrap();
        assert!(!c.fixa && c.loader == "forge" && c.versao == "1.8.9");
        assert!(!p.instancia(&c.id).join("mods/ligeirinho.jar").exists());
        assert!(p.instancia(&c.id).join("mods/outro.jar").exists());
    }

    #[test]
    fn icones() {
        let (_dir, p, i) = com_instancia("Teste");
        assert!(achar(&p, &i.id).unwrap().icone.starts_with("bloco:"));
        assert_eq!(achar(&p, "pvp-classico").unwrap().icone, "bloco:obsidiana");
        assert_eq!(definir_icone(&p, &i.id, "bloco:diamante", None).unwrap().icone, "bloco:diamante");
        assert!(definir_icone(&p, &i.id, "bloco:../x", None).is_err());
        assert!(definir_icone(&p, &i.id, "imagem", Some("data:image/png;base64,AAAA")).is_err());
        use base64::Engine;
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0u8; 16]].concat();
        let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
        let com = definir_icone(&p, "pvp-classico", "imagem", Some(&url)).unwrap();
        assert_eq!(com.icone, "imagem");
        assert_eq!(com.icone_dados.as_deref(), Some(url.as_str()));
        // Duplicar leva o ícone junto.
        let c = duplicar(&p, &i.id).unwrap();
        assert_eq!(achar(&p, &c.id).unwrap().icone, "bloco:diamante");
    }

    #[test]
    fn perfil_por_instancia() {
        let (_dir, p, i) = com_instancia("Teste");
        assert_eq!(i.perfil, None);
        assert_eq!(definir_perfil(&p, &i.id, Some("leve")).unwrap().perfil.as_deref(), Some("leve"));
        // As prontas também aceitam, mesmo sem a pasta criada.
        assert_eq!(definir_perfil(&p, "pvp-classico", Some("maximo")).unwrap().perfil.as_deref(), Some("maximo"));
        assert!(definir_perfil(&p, &i.id, Some("turbo")).is_err());
        assert_eq!(definir_perfil(&p, &i.id, None).unwrap().perfil, None);
        assert!(definir_perfil(&p, "../fora", Some("leve")).is_err());
    }

    #[test]
    fn ajustes_de_java_por_instancia() {
        let (_dir, p, i) = com_instancia("Teste");
        assert_eq!(ler_jvm(&p, &i.id, 16_384), AjustesJvm::default());
        let a = AjustesJvm { memoria_mb: Some(4096), memoria_min_mb: Some(6144), java: Some(" /jdk17/bin/java ".into()), jvm_extra: " -Dx=1 -Xmx9G ".into() };
        let gravado = definir_jvm(&p, &i.id, a, 16_384).unwrap();
        // Mínima limitada à máxima; caminho aparado; os proibidos ficam no texto, mas não valem.
        assert_eq!(gravado.memoria_min_mb, Some(4096));
        assert_eq!(gravado.java.as_deref(), Some("/jdk17/bin/java"));
        assert_eq!(gravado.argumentos_jvm(), vec!["-Dx=1"]);
        assert_eq!(ler_jvm(&p, &i.id, 16_384), gravado);
        // Lido num PC com menos RAM: a máxima cai para caber.
        assert_eq!(ler_jvm(&p, &i.id, 4096).memoria_mb, Some(2048));
        // A cópia leva os ajustes; tudo vazio apaga o arquivo.
        let c = duplicar(&p, &i.id).unwrap();
        assert_eq!(ler_jvm(&p, &c.id, 16_384), gravado);
        definir_jvm(&p, &i.id, AjustesJvm { java: Some("  ".into()), ..Default::default() }, 16_384).unwrap();
        assert!(!p.instancia(&i.id).join(ARQUIVO_JVM).exists());
        // As prontas também aceitam; caminho estranho não.
        assert!(definir_jvm(&p, "pvp-classico", AjustesJvm { memoria_mb: Some(3072), ..Default::default() }, 16_384).is_ok());
        assert!(definir_jvm(&p, "../fora", AjustesJvm::default(), 16_384).is_err());
        assert_eq!(ler_jvm(&p, "../fora", 16_384), AjustesJvm::default());
    }

    #[test]
    fn valida_loader_e_versao() {
        let v = vec!["1.21.1".to_string()];
        assert!(validar("fabric", "1.21.1", &v).is_ok());
        assert!(validar("fabric", "1.2", &v).is_err());
        assert!(validar("quilt", "1.21.1", &v).is_ok());
        assert!(validar("neoforge", "1.21.1", &v).is_ok());
        assert!(validar("rift", "1.21.1", &v).is_err());
        assert!(nome_valido("   ").is_err());
    }
}
