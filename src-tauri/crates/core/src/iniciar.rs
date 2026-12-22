//! Preparar (baixar tudo) e iniciar uma versão do Minecraft.
//!
//! A ordem e as variáveis da linha de comando seguem o launcher oficial e o `launch.rs`/`prepare.rs`
//! do Cubiq Launcher (GPL-3.0-only, © PwiePixel e colaboradores).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::download::{self, AoProgredir, ProgressoLote, Tarefa};
use crate::meta::versao::{Argument, Features, ResolvedLibrary, VersionInfo, rules_allow};
use crate::paths::Pastas;
use crate::platform::SEPARADOR_CLASSPATH;
use crate::sessao::Sessao;
use crate::{Erro, Resultado, assets, java, meta};

/// Etapas mostradas ao jogador.
#[derive(Debug, Clone)]
pub enum Etapa {
    Versao,
    Bibliotecas(ProgressoLote),
    Assets(ProgressoLote),
    Java(ProgressoLote),
    Iniciando,
}

pub type AoAvancar = Arc<dyn Fn(Etapa) + Send + Sync>;

/// Tudo o que é preciso para montar a linha de comando, depois de baixado.
#[derive(Debug, Clone)]
pub struct Preparada {
    pub versao: VersionInfo,
    pub java: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub natives: PathBuf,
    pub assets_virtuais: Option<PathBuf>,
    pub log_config: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Opcoes {
    pub memoria_mb: u32,
    /// Memória inicial (`-Xms`), já limitada à máxima.
    pub memoria_min_mb: u32,
    pub pasta_jogo: PathBuf,
    pub largura: Option<u32>,
    pub altura: Option<u32>,
    /// Argumentos extras da JVM (ex.: `-Dligeirinho.api=...` em desenvolvimento).
    pub jvm_extra: Vec<String>,
    pub tela_cheia: bool,
    /// Variáveis de ambiente do processo do jogo (GPU dedicada no Linux).
    pub ambiente: Vec<(String, String)>,
    /// Entrar direto neste servidor ("host" ou "host:porta") quando o jogo abrir.
    pub servidor: Option<String>,
}

fn lote(f: &AoAvancar, etapa: fn(ProgressoLote) -> Etapa) -> AoProgredir {
    let f = f.clone();
    Arc::new(move |p| f(etapa(p)))
}

/// Lê o JSON da versão, juntando com a versão base quando há `inheritsFrom` (loaders, M3).
pub async fn carregar_versao(http: &reqwest::Client, pastas: &Pastas, id: &str) -> Resultado<VersionInfo> {
    let local = pastas.versao_json(id);
    let filho: Option<VersionInfo> = crate::arquivos::ler_json(&local);
    let versao = match filho {
        Some(v) if v.inherits_from.is_none() => v,
        Some(v) => {
            let pai_id = v.inherits_from.clone().unwrap_or_default();
            let pai = Box::pin(carregar_versao(http, pastas, &pai_id)).await?;
            v.merge_onto(pai)
        }
        None => {
            let manifest = meta::manifest::buscar(http).await?;
            let entrada = manifest.achar(id).ok_or_else(|| Erro::Validacao(format!("a versão {id} não existe")))?;
            meta::manifest::json_da_versao(http, pastas, entrada).await?
        }
    };
    Ok(versao)
}

/// Avisa a etapa "versão" e carrega o JSON dela (início do preparo e do reparo).
async fn abrir_versao(http: &reqwest::Client, pastas: &Pastas, id: &str, ao_avancar: &AoAvancar) -> Resultado<VersionInfo> {
    ao_avancar(Etapa::Versao);
    carregar_versao(http, pastas, id).await
}

/// Componente do Java da Mojang que a versão usa (`jre-legacy` é o Java 8).
fn componente_de(versao: &VersionInfo) -> &str {
    versao.java_version.as_ref().map(|j| j.component.as_str()).unwrap_or(java::COMPONENTE_LEGADO)
}

/// Versão do Java que a versão do jogo pede (8 nas antigas, que não dizem).
pub fn java_pedido(versao: &VersionInfo) -> u32 {
    versao.java_version.as_ref().map(|j| j.major_version).filter(|&m| m > 0).or_else(|| java::maior_do_componente(componente_de(versao))).unwrap_or(8)
}

/// Java pedido pela versão `id` já baixada (sem rede). `None` antes do primeiro JOGAR.
pub fn java_pedido_instalado(pastas: &Pastas, id: &str) -> Option<u32> {
    let v: VersionInfo = crate::arquivos::ler_json(&pastas.versao_json(id))?;
    v.java_version.as_ref().map(|j| j.major_version).filter(|&m| m > 0)
}

/// Baixa jar, bibliotecas, natives, assets, configuração de log e Java. Com `java_proprio`
/// (já conferido pela escolha em `javas.rs`), o Java automático não é baixado.
pub async fn preparar(http: &reqwest::Client, pastas: &Pastas, id: &str, java_proprio: Option<PathBuf>, ao_avancar: AoAvancar) -> Resultado<Preparada> {
    let versao = abrir_versao(http, pastas, id, &ao_avancar).await?;
    let recursos = Features { custom_resolution: true, ..Features::default() };

    // Bibliotecas e o jar do jogo
    let libs: Vec<ResolvedLibrary> =
        versao.libraries.iter().map(|l| l.resolve(&recursos)).collect::<Resultado<Vec<_>>>()?.into_iter().flatten().collect();
    let pasta_libs = pastas.libraries();
    let mut tarefas: Vec<Tarefa> = libs
        .iter()
        .filter(|l| !l.is_local())
        .map(|l| Tarefa { url: l.url.clone(), caminho: pasta_libs.join(&l.path), sha1: l.sha1.clone(), tamanho: l.size })
        .collect();
    // O jar fica na pasta da versão base (o perfil de loader não tem jar próprio).
    let id_jar = jar_base(pastas, id);
    let jar = pastas.versao_jar(&id_jar);
    if let Some(cliente) = versao.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        tarefas.push(Tarefa { url: cliente.url.clone(), caminho: jar.clone(), sha1: cliente.sha1.clone(), tamanho: cliente.size });
    }
    let log_config = versao.logging.as_ref().and_then(|l| l.client.as_ref()).map(|c| {
        let caminho = pastas.assets().join("log_configs").join(&c.file.id);
        tarefas.push(Tarefa { url: c.file.url.clone(), caminho: caminho.clone(), sha1: Some(c.file.sha1.clone()), tamanho: Some(c.file.size) });
        caminho
    });
    download::baixar_todos(http, tarefas, Some(lote(&ao_avancar, Etapa::Bibliotecas))).await?;

    // Natives no formato antigo (até 1.18): extraídos numa pasta só desta versão.
    let natives = pastas.natives(id);
    std::fs::create_dir_all(&natives).map_err(|e| Erro::io(&natives, e))?;
    for l in libs.iter().filter(|l| l.extract.is_some()) {
        extrair_natives(&pasta_libs.join(&l.path), &natives, &l.extract.as_ref().unwrap().exclude)?;
    }

    // Assets
    let assets_virtuais = match &versao.asset_index {
        Some(idx) => assets::instalar(http, pastas, idx, Some(lote(&ao_avancar, Etapa::Assets))).await?,
        None => None,
    };

    // Java
    let java = match java_proprio {
        Some(j) => j,
        None => java::garantir_maior(http, pastas, componente_de(&versao), java_pedido(&versao), Some(lote(&ao_avancar, Etapa::Java))).await?,
    };

    let mut classpath: Vec<PathBuf> = libs.iter().filter(|l| l.on_classpath).map(|l| pasta_libs.join(&l.path)).collect();
    classpath.push(jar);
    Ok(Preparada { versao, java, classpath, natives, assets_virtuais, log_config })
}

/// O que o "verificar e reparar" encontrou.
#[derive(Debug, Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reparo {
    /// Assets com conteúdo errado, apagados e baixados de novo.
    pub assets_ruins: usize,
    /// Arquivos baixados de novo no preparo (bibliotecas, jar, assets e Java).
    pub baixados: usize,
}

/// Confere tudo de uma versão já instalada e baixa de novo o que estiver estragado:
/// natives refeitos, assets e Java conferidos por SHA-1 (o preparo normal só olha o tamanho),
/// bibliotecas e jar já são conferidos a cada início.
pub async fn reparar(http: &reqwest::Client, pastas: &Pastas, id: &str, ao_avancar: AoAvancar) -> Resultado<Reparo> {
    let versao = abrir_versao(http, pastas, id, &ao_avancar).await?;
    let mut r = Reparo::default();
    let natives = pastas.natives(id);
    if natives.exists() {
        std::fs::remove_dir_all(&natives).map_err(|e| Erro::io(&natives, e))?;
    }
    if let Some(idx) = &versao.asset_index {
        let (p, i) = (pastas.clone(), idx.id.clone());
        r.assets_ruins = tokio::task::spawn_blocking(move || crate::assets::conferir(&p, &i)).await.map_err(|e| Erro::Validacao(e.to_string()))??;
    }
    java::forcar_conferencia(pastas, componente_de(&versao));
    // Conta o que o preparo baixou de verdade (o total de cada lote é só o que faltava).
    let baixados = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let conta = baixados.clone();
    let repassar = ao_avancar.clone();
    preparar(
        http,
        pastas,
        id,
        None,
        Arc::new(move |e| {
            if let Etapa::Bibliotecas(p) | Etapa::Assets(p) | Etapa::Java(p) = &e
                && p.feitos == 0
            {
                conta.fetch_add(p.total, std::sync::atomic::Ordering::Relaxed);
            }
            repassar(e)
        }),
    )
    .await?;
    r.baixados = baixados.load(std::sync::atomic::Ordering::Relaxed);
    Ok(r)
}

impl Preparada {
    /// Versão do Java que esta versão do jogo usa (8 nas antigas, que não dizem).
    pub fn versao_java(&self) -> u32 {
        java_pedido(&self.versao)
    }
}

/// Para perfis de loader, o jar é o da versão vanilla de origem. O Forge e o NeoForge novos têm
/// o próprio `<id>.jar` (uma cópia da vanilla): o `-DignoreList` deles procura `${version_name}.jar`.
fn jar_base(pastas: &Pastas, id: &str) -> String {
    if pastas.versao_jar(id).is_file() {
        return id.to_string();
    }
    crate::arquivos::ler_json::<VersionInfo>(&pastas.versao_json(id))
        .and_then(|v| v.inherits_from)
        .unwrap_or_else(|| id.to_string())
}

/// Entrada do jar de natives que não vai para a pasta (pasta, `META-INF/` ou excluída pela versão).
fn native_ignorado(nome: &Path, eh_pasta: bool, excluir: &[String]) -> bool {
    let nome = nome.to_string_lossy().replace('\\', "/");
    eh_pasta || excluir.iter().any(|x| nome.starts_with(x.as_str())) || nome.starts_with("META-INF/")
}

fn extrair_natives(jar: &Path, destino: &Path, excluir: &[String]) -> Resultado<()> {
    let mut zip = crate::arquivos::abrir_zip(jar, |e| format!("{}: {e}", jar.display()))?;
    for i in 0..zip.len() {
        let mut entrada = zip.by_index(i).map_err(|e| Erro::Validacao(e.to_string()))?;
        let Some(nome) = entrada.enclosed_name() else { continue };
        if native_ignorado(&nome, entrada.is_dir(), excluir) {
            continue;
        }
        let Some(alvo) = crate::arquivos::novo_destino(destino, &nome)? else { continue };
        crate::arquivos::copiar_para_arquivo(&mut entrada, &alvo)?;
    }
    Ok(())
}

/// Troca `${nome}` pelos valores; variáveis desconhecidas ficam como estão.
fn substituir(texto: &str, vars: &HashMap<&str, String>) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find("${") {
        saida.push_str(&resto[..i]);
        match resto[i..].find('}') {
            Some(f) => {
                let nome = &resto[i + 2..i + f];
                match vars.get(nome) {
                    Some(v) => saida.push_str(v),
                    None => saida.push_str(&resto[i..=i + f]),
                }
                resto = &resto[i + f + 1..];
            }
            None => {
                saida.push_str(&resto[i..]);
                resto = "";
            }
        }
    }
    saida.push_str(resto);
    saida
}

fn expandir(args: &[Argument], recursos: &Features, vars: &HashMap<&str, String>, saida: &mut Vec<String>) {
    for a in args {
        match a {
            Argument::Plain(s) => saida.push(substituir(s, vars)),
            Argument::Conditional { rules, value } if rules_allow(rules, recursos) => saida.extend(value.iter().map(|s| substituir(s, vars))),
            Argument::Conditional { .. } => {}
        }
    }
}

/// Monta os argumentos do Java (sem o executável).
pub fn argumentos(p: &Preparada, pastas: &Pastas, sessao: &Sessao, op: &Opcoes) -> Vec<String> {
    let v = &p.versao;
    let vars = variaveis(p, pastas, sessao, op);
    // 1.20+: Quick Play (o próprio JSON da versão traz o argumento). Antes disso, --server/--port.
    let quick_play = tem_quick_play(v);
    let recursos = Features { custom_resolution: op.largura.is_some(), quick_play_multiplayer: op.servidor.is_some() && quick_play, ..Features::default() };
    let mut args = argumentos_jvm(p, op, &recursos, &vars);
    args.push(v.main_class.clone().unwrap_or_else(|| "net.minecraft.client.main.Main".into()));
    argumentos_jogo(v, op, &recursos, &vars, &mut args);
    if op.tela_cheia {
        args.push("--fullscreen".into());
    }
    if let Some(s) = op.servidor.as_deref().filter(|_| !quick_play)
        && let Ok((host, porta)) = crate::servidores::validar_endereco(s)
    {
        args.extend(["--server".into(), host, "--port".into(), porta.unwrap_or(25565).to_string()]);
    }
    args
}

/// O JSON da versão traz o argumento `--quickPlayMultiplayer` (1.20+).
fn tem_quick_play(v: &VersionInfo) -> bool {
    v.arguments.as_ref().is_some_and(|a| a.game.iter().any(|x| matches!(x, Argument::Conditional { value, .. } if value.iter().any(|s| s == "--quickPlayMultiplayer"))))
}

/// Memória, extras do jogador, argumentos da JVM da versão (ou os de sempre, nas antigas) e log.
fn argumentos_jvm(p: &Preparada, op: &Opcoes, recursos: &Features, vars: &HashMap<&str, String>) -> Vec<String> {
    let v = &p.versao;
    let mut args = vec![format!("-Xmx{}M", op.memoria_mb), format!("-Xms{}M", op.memoria_min_mb.clamp(1, op.memoria_mb.max(1)))];
    args.extend(op.jvm_extra.iter().cloned());
    match v.arguments.as_ref().filter(|a| !a.jvm.is_empty()) {
        Some(a) => expandir(&a.jvm, recursos, vars, &mut args),
        None => {
            // Versões antigas (como a 1.8.9) não trazem argumentos de JVM.
            if cfg!(target_os = "macos") {
                args.push("-XstartOnFirstThread".into());
            }
            for s in ["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}", "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"] {
                args.push(substituir(s, vars));
            }
        }
    }
    if let (Some(cfg), Some(caminho)) = (v.logging.as_ref().and_then(|l| l.client.as_ref()), &p.log_config) {
        args.push(cfg.argument.replace("${path}", &caminho.display().to_string()));
    }
    args
}

/// Argumentos do jogo: os novos (`arguments.game`) ou os antigos (`minecraftArguments`) com o tamanho da janela.
fn argumentos_jogo(v: &VersionInfo, op: &Opcoes, recursos: &Features, vars: &HashMap<&str, String>, args: &mut Vec<String>) {
    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => expandir(&a.game, recursos, vars, args),
        (_, Some(antigos)) => {
            args.extend(antigos.split_whitespace().map(|s| substituir(s, vars)));
            if let (Some(l), Some(a)) = (op.largura, op.altura) {
                args.extend(["--width".into(), l.to_string(), "--height".into(), a.to_string()]);
            }
        }
        _ => {}
    }
}

/// Valores das `${variáveis}` dos argumentos da versão.
fn variaveis(p: &Preparada, pastas: &Pastas, sessao: &Sessao, op: &Opcoes) -> HashMap<&'static str, String> {
    let v = &p.versao;
    let classpath = p.classpath.iter().map(|c| c.display().to_string()).collect::<Vec<_>>().join(SEPARADOR_CLASSPATH);
    let indice = v.asset_index.as_ref().map(|a| a.id.clone()).or_else(|| v.assets.clone()).unwrap_or_else(|| "legacy".into());
    let assets_raiz = pastas.assets().display().to_string();
    let mut vars: HashMap<&'static str, String> = HashMap::new();
    vars.insert("auth_player_name", sessao.nome.clone());
    vars.insert("version_name", v.id.clone());
    vars.insert("game_directory", op.pasta_jogo.display().to_string());
    vars.insert("assets_root", assets_raiz.clone());
    vars.insert("game_assets", p.assets_virtuais.as_ref().map(|a| a.display().to_string()).unwrap_or(assets_raiz));
    vars.insert("assets_index_name", indice);
    vars.insert("auth_uuid", sessao.uuid.clone());
    vars.insert("auth_access_token", sessao.token.clone());
    vars.insert("auth_session", format!("token:{}:{}", sessao.token, sessao.uuid));
    vars.insert("auth_xuid", sessao.xuid.clone().unwrap_or_default());
    vars.insert("clientid", String::new());
    vars.insert("user_type", sessao.tipo.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_type", "Ligeirinho".into());
    vars.insert("natives_directory", p.natives.display().to_string());
    vars.insert("launcher_name", "ligeirinho".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());
    vars.insert("classpath", classpath);
    vars.insert("classpath_separator", SEPARADOR_CLASSPATH.into());
    vars.insert("library_directory", pastas.libraries().display().to_string());
    vars.insert("resolution_width", op.largura.unwrap_or(1280).to_string());
    vars.insert("resolution_height", op.altura.unwrap_or(720).to_string());
    if let Some(s) = &op.servidor {
        vars.insert("quickPlayMultiplayer", s.clone());
    }
    vars
}

/// Quem lê a saída do jogo: termina quando ele fecha e a última linha já passou por `ao_logar`.
pub type Leitores = Vec<tokio::task::JoinHandle<()>>;

/// Inicia o jogo. Cada linha do log chega em `ao_logar`; o processo segue independente do launcher.
pub fn iniciar(p: &Preparada, pastas: &Pastas, sessao: &Sessao, op: &Opcoes, ao_logar: Arc<dyn Fn(String) + Send + Sync>) -> Resultado<(Child, Leitores)> {
    std::fs::create_dir_all(&op.pasta_jogo).map_err(|e| Erro::io(&op.pasta_jogo, e))?;
    let mut cmd = Command::new(&p.java);
    cmd.args(argumentos(p, pastas, sessao, op)).current_dir(&op.pasta_jogo).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    cmd.envs(op.ambiente.iter().map(|(k, v)| (k, v)));
    let mut filho = cmd.spawn().map_err(|e| Erro::Inicio(format!("{}: {e}", p.java.display())))?;
    let mut leitores = Leitores::new();
    for leitor in [filho.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), filho.stderr.take().map(|s| Box::new(s) as _)]
        .into_iter()
        .flatten()
    {
        let f = ao_logar.clone();
        leitores.push(tokio::spawn(async move {
            let mut linhas = BufReader::new(leitor).lines();
            while let Ok(Some(l)) = linhas.next_line().await {
                f(l);
            }
        }));
    }
    Ok((filho, leitores))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn args_com_servidor(json: serde_json::Value, servidor: &str) -> Vec<String> {
        let p = Preparada {
            versao: serde_json::from_value(json).unwrap(),
            java: PathBuf::from("java"),
            classpath: Vec::new(),
            natives: PathBuf::from("n"),
            assets_virtuais: None,
            log_config: None,
        };
        let sessao = Sessao { nome: "Teste".into(), uuid: "0".into(), token: "0".into(), tipo: "msa".into(), xuid: None, offline: false };
        let op = Opcoes { memoria_mb: 1024, memoria_min_mb: 512, pasta_jogo: PathBuf::from("j"), largura: None, altura: None, jvm_extra: Vec::new(), tela_cheia: false, ambiente: Vec::new(), servidor: Some(servidor.into()) };
        argumentos(&p, &Pastas::em("/tmp/x"), &sessao, &op)
    }

    #[test]
    fn entra_no_servidor_com_quick_play_ou_server_port() {
        // 1.8.9: argumentos antigos, entra por --server/--port.
        let a = args_com_servidor(serde_json::json!({ "id": "1.8.9", "minecraftArguments": "--username ${auth_player_name}" }), "mush.com.br");
        assert!(a.ends_with(&["--server".into(), "mush.com.br".into(), "--port".into(), "25565".into()]));
        // 1.20+: o JSON da versão traz o Quick Play.
        let novo = serde_json::json!({ "id": "26.3", "arguments": { "jvm": [], "game": ["--username", "${auth_player_name}",
            { "rules": [{ "action": "allow", "features": { "is_quick_play_multiplayer": true } }], "value": ["--quickPlayMultiplayer", "${quickPlayMultiplayer}"] }] } });
        let a = args_com_servidor(novo, "meu.servidor.com:25570");
        let i = a.iter().position(|x| x == "--quickPlayMultiplayer").expect("quick play");
        assert_eq!(a[i + 1], "meu.servidor.com:25570");
        assert!(!a.contains(&"--server".to_string()));
    }

    #[test]
    fn substitui_variaveis() {
        let vars = HashMap::from([("a", "1".to_string())]);
        assert_eq!(substituir("x${a}y${b}z${a", &vars), "x1y${b}z${a");
    }
}
