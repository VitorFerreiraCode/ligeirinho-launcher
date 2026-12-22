// Ligeirinho Launcher — GPL-3.0-only
// Camada Tauri fina: a lógica fica em `ligeirinho-core`, e o webview só fala com ela por comandos e eventos.

mod bandeja;
#[cfg(all(test, target_os = "linux"))]
mod crash_testes;
mod navegador;
mod presenca;
mod salas;

use std::sync::{Arc, Mutex};

use ligeirinho_core::amigos::{self, ListaAmigos};
use ligeirinho_core::backup::{self, Backup, Mundo};
use ligeirinho_core::client_mod;
use ligeirinho_core::config::{self, Config};
use ligeirinho_core::contas::{CodigoDispositivo, Conta, Contas};
use ligeirinho_core::conteudo::{self, Alvo, Instalado, Pagina};
use ligeirinho_core::desempenho::{self, Computador, Perfil};
use ligeirinho_core::instancias::{self, Instancia};
use ligeirinho_core::javas;
use ligeirinho_core::modpack;
use ligeirinho_core::cache_cosmeticos;
use ligeirinho_core::cosmeticos::{self, Catalogo, Cosmeticos, Equipados, Eu, Tipo};
use ligeirinho_core::iniciar::{self, Etapa, Opcoes};
use ligeirinho_core::loaders::{self, Loader};
use ligeirinho_core::log4j::Conversor;
use ligeirinho_core::logs;
use ligeirinho_core::paths::{self, Pastas};
use ligeirinho_core::sessao::Sessao;
use ligeirinho_core::{net, system};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InfoApp {
    versao: String,
    pasta_dados: String,
    sistema: String,
    memoria_total_mb: u64,
}

#[tauri::command]
fn info_app() -> Result<InfoApp, String> {
    let pasta = paths::pasta_dados().texto()?;
    Ok(InfoApp {
        versao: env!("CARGO_PKG_VERSION").to_string(),
        pasta_dados: pasta.display().to_string(),
        sistema: system::descricao(),
        memoria_total_mb: system::memoria_total_mb(),
    })
}

/// Jogo em andamento: canal para pedir que ele feche.
#[derive(Default)]
struct Jogo {
    fechar: Mutex<Option<oneshot::Sender<()>>>,
    /// Jogo aberto agora: nome da instância, pasta e início (ms), para a presença.
    atual: Mutex<Option<(String, String, i64)>>,
    /// "Sair" com o jogo aberto: o launcher some e só encerra quando o jogo fechar
    /// (o jogo escreve o log no nosso pipe; sair antes derrubaria ele).
    sair_depois: std::sync::atomic::AtomicBool,
    /// Instância da partida (já na preparação) e as últimas linhas do log: a janela pode ter
    /// sido destruída na bandeja e, ao voltar, pega o estado daqui.
    instancia: Mutex<Option<String>>,
    log: Mutex<std::collections::VecDeque<String>>,
    /// Memória (MB) e versão do Java da última partida, para o relatório de crash.
    usado: Mutex<Option<(u32, u32)>>,
    /// Último fechamento com erro (instância e causa), até o jogador fechar o aviso ou jogar de novo.
    crash: Mutex<Option<(String, ligeirinho_core::crash::Crash)>>,
}

/// Mesmo limite do log na tela (LIMITE_LOG em useJogo.ts).
const LIMITE_LOG: usize = 1000;

/// Uma linha do log do jogo: guarda no núcleo e manda para a tela (se ela estiver aberta).
fn log_jogo<R: tauri::Runtime>(app: &AppHandle<R>, linha: impl Into<String>) -> tauri::Result<()> {
    let linha = linha.into();
    if let Some(j) = app.try_state::<Arc<Jogo>>() {
        let mut log = j.log.lock().unwrap();
        if log.len() >= LIMITE_LOG {
            log.pop_front();
        }
        log.push_back(linha.clone());
    }
    app.emit("jogo-log", linha)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JogoAgora {
    fase: &'static str,
    instancia: Option<String>,
    log: Vec<String>,
    crash: Option<(String, ligeirinho_core::crash::Crash)>,
}

/// Estado da partida para uma janela recém-criada (voltou da bandeja no meio do jogo).
#[tauri::command]
fn jogo_agora(jogo: State<'_, Arc<Jogo>>) -> JogoAgora {
    let fase = if jogo.atual.lock().unwrap().is_some() {
        "rodando"
    } else if jogo.fechar.lock().unwrap().is_some() {
        "preparando"
    } else {
        "parado"
    };
    JogoAgora {
        fase,
        instancia: (fase != "parado").then(|| jogo.instancia.lock().unwrap().clone()).flatten(),
        log: jogo.log.lock().unwrap().iter().cloned().collect(),
        crash: jogo.crash.lock().unwrap().clone(),
    }
}

/// O jogador fechou o aviso de crash: a janela recriada não o mostra de novo.
#[tauri::command]
fn crash_fechar(jogo: State<'_, Arc<Jogo>>) {
    jogo.crash.lock().unwrap().take();
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progresso {
    etapa: &'static str,
    feitos: usize,
    total: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "fase")]
enum EstadoJogo {
    Preparando,
    Rodando,
    Fechado { codigo: Option<i32> },
    Falhou { mensagem: String },
}

// --- Ligeirinho Client (mod fechado, obrigatório na instância PvP) -------

/// Instância que leva o Ligeirinho Client.
const INSTANCIA_PVP: &str = "pvp-classico";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "fase")]
enum EstadoClient {
    Verificando,
    Baixando { feitos: u64, total: Option<u64> },
    Pronto {
        versao: String,
        offline: bool,
        #[serde(rename = "servidorFora")]
        servidor_fora: bool,
        atualizou: bool,
    },
    Erro { mensagem: String },
}

/// Um download por vez; o último estado fica guardado para a tela que abrir depois.
#[derive(Default)]
struct ClientMod {
    trava: tokio::sync::Mutex<()>,
    estado: Mutex<Option<EstadoClient>>,
}

/// Em desenvolvimento, o PvP clássico usa o mod compilado em client/ (a menos que
/// LIGEIRINHO_MOD_REMOTO=1 peça o fluxo de verdade, pela API).
fn usa_mod_local() -> bool {
    cfg!(debug_assertions) && std::env::var("LIGEIRINHO_MOD_REMOTO").is_err()
}

/// Garante o jar do canal no cache (baixa em segundo plano se preciso) e avisa a tela.
async fn garantir_client(app: &AppHandle, client: &ClientMod) -> Result<client_mod::Pronto, String> {
    let _vez = client.trava.lock().await;
    let avisar = |e: EstadoClient| {
        *client.estado.lock().unwrap() = Some(e.clone());
        let _ = app.emit("client-estado", e);
    };
    avisar(EstadoClient::Verificando);
    let pastas = pastas()?;
    let emissor = app.clone();
    let ao_baixar: client_mod::AoBaixar = Arc::new(move |feitos, total| {
        let _ = emissor.emit("client-estado", EstadoClient::Baixando { feitos, total });
    });
    match client_mod::garantir(&net::cliente(), &pastas, &client_mod::url_manifesto(), client_mod::CANAL, Some(ao_baixar)).await {
        Ok(p) => {
            avisar(EstadoClient::Pronto { versao: p.versao.clone(), offline: p.offline, servidor_fora: p.servidor_fora, atualizou: p.atualizou });
            Ok(p)
        }
        Err(e) => {
            let mensagem = e.to_string();
            avisar(EstadoClient::Erro { mensagem: mensagem.clone() });
            Err(mensagem)
        }
    }
}

#[tauri::command]
fn client_estado(client: State<'_, Arc<ClientMod>>) -> Option<EstadoClient> {
    if usa_mod_local() {
        return Some(EstadoClient::Pronto { versao: "dev (local)".into(), offline: false, servidor_fora: false, atualizou: false });
    }
    client.estado.lock().unwrap().clone()
}

#[tauri::command]
async fn client_verificar(app: AppHandle, client: State<'_, Arc<ClientMod>>) -> Result<(), String> {
    if usa_mod_local() {
        return Ok(());
    }
    garantir_client(&app, &client).await.map(|_| ())
}

// --- Atualização do próprio launcher (GitHub Releases, assinada) --------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Atualizacao {
    versao: String,
    notas: Option<String>,
}

/// Updater no canal certo: com o modo tester ligado, o `latest.json` da release `canal-tester`
/// do mesmo repositório do endpoint estável (`tauri.conf.json`); senão, o estável.
fn atualizador(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    use tauri_plugin_updater::UpdaterExt;
    let pastas = Pastas::padrao().map_err(|e| e.to_string())?;
    if !ligeirinho_core::tester::ativo(&pastas) {
        return app.updater().texto();
    }
    let estavel = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.get(0))
        .and_then(|v| v.as_str())
        .unwrap_or(ligeirinho_core::tester::ENDPOINT_ESTAVEL)
        .to_string();
    let url = ligeirinho_core::tester::endpoint_atualizacao(&estavel, true);
    let url = tauri::Url::parse(&url).map_err(|e| e.to_string())?;
    app.updater_builder().endpoints(vec![url]).texto()?.build().texto()
}

#[tauri::command]
async fn atualizacao_verificar(app: AppHandle) -> Result<Option<Atualizacao>, String> {
    // Em desenvolvimento não há release para comparar.
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let achada = atualizador(&app)?.check().await.texto()?;
    Ok(achada.map(|u| Atualizacao { versao: u.version, notas: u.body }))
}

#[tauri::command]
async fn atualizacao_instalar(app: AppHandle, jogo: State<'_, Arc<Jogo>>) -> Result<(), String> {
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de atualizar o launcher.".into());
    }
    let Some(u) = atualizador(&app)?.check().await.texto()? else {
        return Ok(());
    };
    let emissor = app.clone();
    let mut feitos = 0u64;
    u.download_and_install(
        move |pedaco, total| {
            feitos += pedaco as u64;
            let _ = emissor.emit("atualizacao-progresso", (feitos, total));
        },
        || {},
    )
    .await
    .texto()?;
    app.restart();
}

// --- Versão mínima aceita pela API --------------------------------------

use ligeirinho_core::versao::{self, EnviarApi, Minima};

/// Preenchida quando este launcher está velho demais para a API (a janela recriada relê daqui).
static VERSAO_MINIMA: Mutex<Option<Minima>> = Mutex::new(None);
/// Uma conferência por vez: vários pedidos podem levar 426 juntos.
static CONFERINDO_MINIMA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
fn versao_minima() -> Option<Minima> {
    VERSAO_MINIMA.lock().unwrap().clone()
}

/// Confere a versão mínima em segundo plano e avisa a tela. `recusado`: a API já respondeu 426,
/// então avisa mesmo se a consulta falhar.
fn conferir_minima(app: &AppHandle, recusado: bool) {
    use std::sync::atomic::Ordering;
    if VERSAO_MINIMA.lock().unwrap().is_some() || CONFERINDO_MINIMA.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let achada = versao::minima(&net::cliente(), client_mod::api()).await.ok();
        let velho = recusado || achada.as_ref().is_some_and(|m| m.desatualizado(versao::ATUAL));
        if velho {
            let m = achada.unwrap_or_default();
            *VERSAO_MINIMA.lock().unwrap() = Some(m.clone());
            let _ = app.emit("versao-minima", m);
        }
        CONFERINDO_MINIMA.store(false, Ordering::Release);
    });
}

/// Loader, versão e id (= pasta) de uma instância, pronta ou criada pelo jogador.
fn instancia(id: &str) -> Option<(Loader, String, String)> {
    let pastas = Pastas::padrao().ok()?;
    let i = instancias::achar(&pastas, id)?;
    let loader = Loader::de_texto(&i.loader).unwrap_or(Loader::Vanilla);
    Some((loader, i.versao, i.id))
}

/// Versão do loader fixada na instância (a do modpack), se houver.
fn versao_loader(id: &str) -> Option<String> {
    instancias::achar(&Pastas::padrao().ok()?, id)?.versao_loader
}

/// Sessão da conta ativa, com o token renovado se preciso. Em debug, sem conta, cai na sessão
/// offline de desenvolvimento (enquanto a Mojang não libera o login).
async fn sessao_atual(contas: &Contas) -> Result<Sessao, String> {
    if let Some(s) = contas.sessao_para_jogar().await.texto()? {
        return Ok(s);
    }
    #[cfg(debug_assertions)]
    {
        Ok(Sessao::offline_dev("LigeirinhoDev"))
    }
    #[cfg(not(debug_assertions))]
    {
        Err("Entre com a sua conta Microsoft para jogar.".into())
    }
}

#[tauri::command]
fn jogar(app: AppHandle, jogo: State<'_, Arc<Jogo>>, contas: State<'_, Arc<Contas>>, client: State<'_, Arc<ClientMod>>, id: String, servidor: Option<String>) -> Result<(), String> {
    if let Some(s) = &servidor {
        ligeirinho_core::servidores::validar_endereco(s).texto()?;
        if let Ok(p) = Pastas::padrao() {
            let _ = ligeirinho_core::servidores::registrar_ultimo(&p.raiz, s, &id);
        }
    }
    comecar(app, jogo.inner().clone(), contas.inner().clone(), client.inner().clone(), &id, servidor)
}

fn comecar(app: AppHandle, jogo: Arc<Jogo>, contas: Arc<Contas>, client: Arc<ClientMod>, id: &str, servidor: Option<String>) -> Result<(), String> {
    let (loader, versao, pasta) = instancia(id).ok_or("instância desconhecida")?;
    let (tx, rx) = oneshot::channel();
    {
        let mut atual = jogo.fechar.lock().unwrap();
        if atual.is_some() {
            return Err("O jogo já está aberto.".into());
        }
        *atual = Some(tx);
    }
    *jogo.instancia.lock().unwrap() = Some(id.to_string());
    jogo.log.lock().unwrap().clear();
    jogo.usado.lock().unwrap().take();
    jogo.crash.lock().unwrap().take();
    let inicio = std::time::SystemTime::now();
    let (pasta_id, id_inst) = (pasta.clone(), id.to_string());
    tauri::async_runtime::spawn(async move {
        let estado = |e: EstadoJogo| {
            let _ = app.emit("jogo-estado", e);
        };
        estado(EstadoJogo::Preparando);
        let resultado = match sessao_atual(&contas).await {
            Ok(sessao) => {
                if sessao.offline {
                    let _ = log_jogo(
                        &app,
                        format!("[Ligeirinho] sem internet ou login fora do ar: jogando offline como {}. Mundos locais funcionam; servidores online recusam até a conexão voltar.", sessao.nome),
                    );
                }
                rodar(&app, &jogo, &client, Partida { loader, versao: &versao, pasta: &pasta, sessao: &sessao, servidor: servidor.as_deref() }, rx).await
            }
            Err(e) => Err(e),
        };
        jogo.fechar.lock().unwrap().take();
        jogo.atual.lock().unwrap().take();
        if jogo.sair_depois.load(std::sync::atomic::Ordering::Relaxed) {
            app.exit(0);
            return;
        }
        if let (Ok(codigo), Ok(p)) = (&resultado, Pastas::padrao()) {
            avisar_crash(&app, &jogo, &p, &pasta_id, id_inst, inicio, *codigo);
        }
        match resultado {
            Ok(codigo) => estado(EstadoJogo::Fechado { codigo }),
            Err(mensagem) => estado(EstadoJogo::Falhou { mensagem }),
        }
    });
    Ok(())
}

/// Fechou com erro: a tela mostra a causa. O relatório só vai se o jogador clicar em enviar.
fn avisar_crash<R: tauri::Runtime>(app: &AppHandle<R>, jogo: &Jogo, pastas: &Pastas, pasta: &str, id: String, inicio: std::time::SystemTime, codigo: Option<i32>) {
    let Some(mut c) = ligeirinho_core::crash::analisar(pastas, pasta, inicio, codigo) else { return };
    let saida: Vec<String> = jogo.log.lock().unwrap().iter().cloned().collect();
    ligeirinho_core::crash::causa_desta_partida(&mut c, pastas, pasta, inicio, saida.iter().map(String::as_str));
    // Crash Doctor: qual mod (ou o quê) derrubou o jogo.
    ligeirinho_core::crash::diagnosticar(&mut c, pastas, pasta, inicio, saida.iter().map(String::as_str));
    (c.memoria_mb, c.java) = jogo.usado.lock().unwrap().unzip();
    let aviso = (id, c);
    *jogo.crash.lock().unwrap() = Some(aviso.clone());
    let _ = app.emit("jogo-crash", aviso);
}

/// O que abrir: loader e versão do jogo, pasta da instância, sessão e servidor para entrar direto.
struct Partida<'a> {
    loader: Loader,
    versao: &'a str,
    pasta: &'a str,
    sessao: &'a Sessao,
    servidor: Option<&'a str>,
}

/// Manda cada etapa do download (versão, bibliotecas, assets, Java) para a tela no evento dado.
fn avisar_progresso(app: &AppHandle, evento: &'static str) -> iniciar::AoAvancar {
    let emissor = app.clone();
    Arc::new(move |e: Etapa| {
        let (etapa, feitos, total) = match e {
            Etapa::Versao => ("versao", 0, 0),
            Etapa::Bibliotecas(p) => ("bibliotecas", p.feitos, p.total),
            Etapa::Assets(p) => ("assets", p.feitos, p.total),
            Etapa::Java(p) => ("java", p.feitos, p.total),
            Etapa::Iniciando => ("iniciando", 0, 0),
        };
        let _ = emissor.emit(evento, Progresso { etapa, feitos, total });
    })
}

async fn rodar(app: &AppHandle, jogo: &Jogo, client: &ClientMod, partida: Partida<'_>, fechar: oneshot::Receiver<()>) -> Result<Option<i32>, String> {
    let Partida { loader, versao, pasta, sessao, servidor } = partida;
    let loader = &loader.fixado(versao_loader(pasta));
    let http = net::cliente();
    let pastas = pastas()?;
    let progresso = avisar_progresso(app, "jogo-progresso");
    progresso(Etapa::Versao);
    let id = loaders::garantir(&http, &pastas, loader, versao).await.texto()?;

    // Java: o da instância, o das Configurações ou o automático, sempre conferido contra o que a
    // versão do jogo e o loader aceitam. Java errado nunca abre o jogo sem aviso.
    let pc = Computador::este();
    let cfg = config::ler(&pastas, pc.memoria_mb);
    let ajustes = instancias::ler_jvm(&pastas, pasta, pc.memoria_mb);
    let pedido = iniciar::java_pedido(&iniciar::carregar_versao(&http, &pastas, &id).await.texto()?);
    let escolha = escolher_java(pedido, loader.nome(), versao, ajustes.java.clone(), cfg.javas.clone()).await;
    if let Some(aviso) = aviso_java(&escolha, pedido) {
        let _ = log_jogo(app, aviso);
    }
    let java_proprio = match &escolha {
        javas::Escolha::Proprio { caminho, maior, de, .. } => {
            let onde = if *de == "instancia" { "desta instância" } else { "das Configurações" };
            let _ = log_jogo(app, format!("[Ligeirinho] usando o Java {maior} {onde}: {caminho}"));
            Some(std::path::PathBuf::from(caminho))
        }
        javas::Escolha::Automatico { .. } => None,
    };
    let preparada = iniciar::preparar(&http, &pastas, &id, java_proprio, progresso.clone()).await.texto()?;
    progresso(Etapa::Iniciando);

    // Memória pelo computador, pela versão, pelos mods e pelo perfil. O perfil da própria
    // instância vale sobre as Configurações, inclusive sobre a memória escolhida lá; a memória
    // escolhida na instância vale sobre tudo.
    let instancia = alvo(pasta).ok();
    let so_dela = instancias::achar(&pastas, pasta).and_then(|i| i.perfil).and_then(|t| Perfil::de_texto(&t));
    let perfil = so_dela.or_else(|| Perfil::de_texto(&cfg.perfil)).unwrap_or_default();
    let java = escolha.maior();
    let mods = instancia.as_ref().map(conteudo::quantos_mods_ligados).unwrap_or(0);
    let boost = instancia.as_ref().is_some_and(conteudo::boost_ativo);
    let escolhas = desempenho::Escolhas {
        instancia_max: ajustes.memoria_mb,
        instancia_min: ajustes.memoria_min_mb,
        global_max: cfg.memoria_mb.filter(|_| so_dela.is_none()),
        global_min: cfg.memoria_min_mb,
    };
    let auto = desempenho::memoria_mb(perfil, pc.memoria_mb, preparada.versao_java(), mods);
    let (memoria, memoria_min) = desempenho::resolver_memoria(escolhas, auto, pc.memoria_mb, |m| desempenho::minima_automatica(perfil, pc, m, boost));
    *jogo.usado.lock().unwrap() = Some((memoria, java));
    let mut jvm_extra = config::juntar_jvm(cfg.argumentos_jvm(), ajustes.argumentos_jvm());
    let do_perfil = desempenho::argumentos(perfil, pc, java, memoria, boost, &jvm_extra);
    jvm_extra.extend(do_perfil);
    // Backup dos mundos antes de abrir (é no JOGAR que o client e os mods se atualizam).
    if cfg.backup_automatico {
        let (p, inst) = (pastas.clone(), pasta.to_string());
        match tauri::async_runtime::spawn_blocking(move || backup::automatico(&p, &inst)).await {
            Ok(Ok(n)) if n > 0 => drop(log_jogo(&app, format!("[Ligeirinho] backup automático de {n} mundo(s) feito"))),
            Ok(Err(e)) => drop(log_jogo(&app, format!("[Ligeirinho] não deu para fazer o backup dos mundos: {e}"))),
            _ => {}
        }
    }
    if pasta == INSTANCIA_PVP {
        // A skin vai pronta para o jogo. A busca pela nova tem 2 s: sem resposta, vale a guardada.
        let busca = skins_salvas::sincronizar(&http, &pastas.raiz, &sessao.uuid);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), busca).await;
        if let Err(e) = skins_salvas::para_o_jogo(&pastas.raiz, &sessao.uuid, &pastas.instancia(pasta)) {
            let _ = log_jogo(&app, format!("[Ligeirinho] não deu para deixar a skin no jogo: {e}"));
        }
        jvm_extra.push(format!("-Dligeirinho.canal={}", client_mod::CANAL));
        if let Some(id) = DISPOSITIVO.get() {
            jvm_extra.push(format!("-Dligeirinho.dispositivo={id}"));
        }
        if usa_mod_local() {
            #[cfg(debug_assertions)]
            {
                let _ = log_jogo(&app, dev_local::instalar_mod(&pastas.instancia(pasta)));
                jvm_extra.push(format!("-Dligeirinho.api={}", dev_local::API));
            }
        } else {
            // Cosméticos online (beta): o mod pega tudo da API e vê os de quem também usa o Ligeirinho.
            // Com "online" desligado (Privacidade), o mod não fala com a API e os cosméticos ficam desligados.
            if client_mod::api().starts_with("https://") {
                jvm_extra.push(format!("-Dligeirinho.api={}", client_mod::api().trim_end_matches('/')));
            }
            if !cfg.online {
                jvm_extra.push("-Dligeirinho.online=false".into());
            }
            let de_teste = if tester::ativo(&pastas) {
                client_mod::preparar_teste(&http, &pastas, client_mod::CANAL, &pastas.instancia(pasta)).await
            } else {
                None
            };
            if let Some(versao) = de_teste {
                let _ = log_jogo(&app, format!("[Ligeirinho] client {versao} (versão de teste)"));
            } else {
                // Obrigatório: sem o client conferido, a instância PvP não abre.
                let pronto = garantir_client(app, client).await?;
                client_mod::instalar(&pronto, &pastas.instancia(pasta)).texto()?;
                let origem = match (pronto.offline, pronto.servidor_fora) {
                    (true, true) => " (servidor de downloads fora do ar, última versão baixada)",
                    (true, false) => " (sem internet, última versão baixada)",
                    _ => "",
                };
                let _ = log_jogo(&app, format!("[Ligeirinho] client {}{origem}", pronto.versao));
            }
        }
        #[cfg(debug_assertions)]
        if sessao.tipo != "msa" {
            jvm_extra.push("-Dligeirinho.loginDev=true".into());
        }
    }
    // Notebook com duas placas: o jogo abre na dedicada, sempre e sem perguntar (sem efeito
    // com uma placa só).
    let gpus = ligeirinho_core::gpu::detectar();
    let ambiente = ligeirinho_core::gpu::variaveis(&gpus);
    ligeirinho_core::gpu::preferir_dedicada(&preparada.java);
    if !ambiente.is_empty() {
        let _ = log_jogo(&app, "[Ligeirinho] duas placas de vídeo: abrindo na dedicada".to_string());
    }
    let op = Opcoes {
        memoria_mb: memoria,
        memoria_min_mb: memoria_min,
        pasta_jogo: pastas.instancia(pasta),
        largura: Some(cfg.largura),
        altura: Some(cfg.altura),
        jvm_extra,
        tela_cheia: cfg.tela_cheia,
        ambiente,
        servidor: servidor.map(str::to_string),
    };
    let conversor = Arc::new(Mutex::new(Conversor::default()));
    let emissor = app.clone();
    let (mut filho, leitores) = iniciar::iniciar(
        &preparada,
        &pastas,
        sessao,
        &op,
        Arc::new(move |l| {
            for linha in conversor.lock().unwrap().linha(&l) {
                let _ = log_jogo(&emissor, linha);
            }
        }),
    )
    .texto()?;
    let _ = app.emit("jogo-estado", EstadoJogo::Rodando);
    // "Continuar jogando": a instância aberta por último vem primeiro no Início.
    let aberto_em = std::time::Instant::now();
    if let Err(e) = instancias::registrar_inicio(&pastas, pasta) {
        eprintln!("[instâncias] não gravou o último jogo: {e}");
    }
    let nome = instancias::achar(&pastas, pasta).map(|i| i.nome).unwrap_or_else(|| pasta.to_string());
    *jogo.atual.lock().unwrap() = Some((nome, pasta.to_string(), chrono_ms()));
    if let Some(j) = app.get_webview_window("main") {
        match cfg.ao_jogar.as_str() {
            "minimizar" => drop(j.minimize()),
            // Destrói a tela em vez de só esconder: o WebKit sai da memória enquanto se joga.
            "esconder" => bandeja::guardar(app),
            _ => {}
        }
    }
    let resultado = Ok(esperar_fechar(&mut filho, leitores, fechar).await?);
    if let Err(e) = instancias::registrar_tempo(&pastas, pasta, aberto_em.elapsed().as_secs()) {
        eprintln!("[instâncias] não gravou o tempo jogado: {e}");
    }
    // O jogo fechou: o launcher volta para a frente.
    if cfg.ao_jogar != "manter" {
        bandeja::mostrar(app);
    }
    resultado
}

/// Espera o jogo sair e devolve o código dele; `None` se foi o launcher que o fechou.
async fn esperar_fechar(filho: &mut tokio::process::Child, leitores: iniciar::Leitores, fechar: oneshot::Receiver<()>) -> Result<Option<i32>, String> {
    tokio::select! {
        status = filho.wait() => {
            let codigo = codigo_de_saida(status.texto()?);
            // As últimas linhas (a causa, se o Java nem abriu) ainda podem estar no pipe. Com limite:
            // um processo filho do jogo pode continuar com ele aberto.
            let ler_o_resto = async {
                for l in leitores {
                    let _ = l.await;
                }
            };
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), ler_o_resto).await;
            Ok(codigo)
        }
        _ = fechar => {
            let _ = filho.kill().await;
            Ok(None)
        }
    }
}

/// Código do processo. No Linux e no macOS, o Java derrubado por um sinal (travou no driver, faltou
/// memória) não tem código: vira 128 + sinal, como no terminal, para contar como erro.
fn codigo_de_saida(status: std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.code().or_else(|| status.signal().map(|s| 128 + s))
    }
    #[cfg(not(unix))]
    status.code()
}

// --- Java e memória -------------------------------------------------------------

/// Decide o Java (pode rodar `java -version`: fora da thread da tela).
async fn escolher_java(pedido: u32, loader: &'static str, versao: &str, da_instancia: Option<String>, globais: std::collections::BTreeMap<u32, String>) -> javas::Escolha {
    let faixa = javas::faixa(pedido, loader, versao);
    tauri::async_runtime::spawn_blocking(move || javas::escolher(pedido, faixa, da_instancia.as_deref(), &globais, javas::inspecionar))
        .await
        .unwrap_or(javas::Escolha::Automatico { maior: pedido, recusado: None })
}

/// Linha do log quando o Java escolhido pelo jogador não serve.
fn aviso_java(e: &javas::Escolha, pedido: u32) -> Option<String> {
    let javas::Escolha::Automatico { recusado: Some(r), .. } = e else { return None };
    Some(match r.maior {
        Some(m) => format!("[Ligeirinho] o Java escolhido ({}) é o Java {m}, que não abre esta versão: usando o Java {pedido} automático.", r.caminho),
        None => format!("[Ligeirinho] o Java escolhido ({}) não foi encontrado ou não é um Java: usando o Java {pedido} automático.", r.caminho),
    })
}

/// Javas do computador e os baixados pelo Ligeirinho (com cache; `forcar` procura de novo).
#[tauri::command]
async fn java_detectar(forcar: bool) -> Result<Vec<javas::JavaEncontrado>, String> {
    let pastas = pastas()?;
    tauri::async_runtime::spawn_blocking(move || javas::detectar(Some(&pastas), forcar)).await.map_err(|e| e.to_string())
}

/// Confere um Java digitado pelo jogador (executável ou pasta).
#[tauri::command]
async fn java_inspecionar(caminho: String) -> Result<javas::JavaEncontrado, String> {
    let c = config::caminho_java_valido(&caminho).ok_or("Informe o caminho do Java.")?;
    tauri::async_runtime::spawn_blocking(move || javas::inspecionar(std::path::Path::new(&c)))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Não achamos um Java nesse caminho. Aponte para o arquivo java (javaw.exe no Windows) ou para a pasta do Java.".into())
}

/// Tudo o que a tela da instância mostra sobre Java e memória.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InfoJvm {
    ajustes: instancias::AjustesJvm,
    memoria_total_mb: u64,
    /// Memória automática desta instância (perfil, versão e mods).
    recomendada_mb: u32,
    /// Memória das Configurações que vale aqui (None = automática ou perfil próprio).
    memoria_global_mb: Option<u32>,
    memoria_min_global_mb: Option<u32>,
    /// Java que a versão do jogo pede e os que a instância aceita.
    java_pedido: u32,
    faixa: javas::Faixa,
    /// O Java que vai abrir o jogo agora.
    escolha: javas::Escolha,
    /// De onde vem o automático: `mojang` ou `adoptium`.
    fonte_automatica: &'static str,
}

async fn info_jvm(id: &str) -> Result<InfoJvm, String> {
    let pastas = pastas()?;
    let i = instancias::achar(&pastas, id).ok_or("Instância não encontrada.")?;
    let pc = Computador::este();
    let cfg = config::ler(&pastas, pc.memoria_mb);
    let ajustes = instancias::ler_jvm(&pastas, &i.id, pc.memoria_mb);
    // O JSON da versão diz o Java certo; antes do primeiro JOGAR, vale a tabela por versão.
    let java_pedido = iniciar::java_pedido_instalado(&pastas, &i.versao).unwrap_or_else(|| javas::pedido_pela_versao(&i.versao));
    let (loader, _, _) = instancia(&i.id).ok_or("Instância não encontrada.")?;
    let faixa = javas::faixa(java_pedido, loader.nome(), &i.versao);
    let escolha = escolher_java(java_pedido, loader.nome(), &i.versao, ajustes.java.clone(), cfg.javas.clone()).await;
    let so_dela = i.perfil.as_deref().and_then(Perfil::de_texto);
    let perfil = so_dela.or_else(|| Perfil::de_texto(&cfg.perfil)).unwrap_or_default();
    let mods = alvo(&i.id).ok().as_ref().map(conteudo::quantos_mods_ligados).unwrap_or(0);
    Ok(InfoJvm {
        ajustes,
        memoria_total_mb: pc.memoria_mb,
        recomendada_mb: desempenho::memoria_mb(perfil, pc.memoria_mb, java_pedido, mods),
        memoria_global_mb: cfg.memoria_mb.filter(|_| so_dela.is_none()),
        memoria_min_global_mb: cfg.memoria_min_mb,
        java_pedido,
        faixa,
        escolha,
        fonte_automatica: javas::fonte_automatica(java_pedido),
    })
}

#[tauri::command]
async fn instancias_jvm(id: String) -> Result<InfoJvm, String> {
    info_jvm(&id).await
}

/// Grava memória, Java e argumentos só desta instância e devolve como ficou.
#[tauri::command]
async fn instancias_jvm_gravar(id: String, ajustes: instancias::AjustesJvm) -> Result<InfoJvm, String> {
    instancias::definir_jvm(&pastas()?, &id, ajustes, system::memoria_total_mb()).texto()?;
    info_jvm(&id).await
}

fn chrono_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// --- Presença (Discord e amigos) ----------------------------------------

/// API de amigos e presença (a mesma do manifesto do client), com o login da Mojang.
struct ApiAmigos(Cosmeticos);

/// A cada 5 s, vê o que o jogador está fazendo e avisa o Discord quando muda; a cada 30 s
/// (ou quando muda), avisa os amigos.
fn iniciar_presenca(jogo: Arc<Jogo>, contas: Arc<Contas>, api: Arc<ApiAmigos>) {
    let discord = presenca::Discord::iniciar();
    tauri::async_runtime::spawn(async move {
        let mut anterior: Option<(presenca::Estado, bool, bool)> = None;
        let mut ultimo_envio = std::time::Instant::now() - std::time::Duration::from_secs(3600);
        let mut ultimo_ping = std::time::Instant::now() - std::time::Duration::from_secs(3600);
        let http = net::cliente();
        loop {
            let pastas = Pastas::padrao().ok();
            let cfg = pastas.as_ref().map(|p| config::ler(p, system::memoria_total_mb())).unwrap_or_default();
            let atual = jogo.atual.lock().unwrap().clone();
            let estado = match (atual, &pastas) {
                (Some((nome, pasta, desde)), Some(p)) => {
                    presenca::Estado::Jogando { instancia: nome, desde_ms: desde, onde: presenca::ler_estado_mod(&p.instancia(&pasta)) }
                }
                _ => presenca::Estado::Launcher,
            };
            let agora = (estado.clone(), cfg.discord, cfg.mostrar_servidor);
            let mudou = anterior.as_ref() != Some(&agora);
            // Entrou num servidor pelo próprio jogo: vira o "último servidor" da tela Servidores.
            if mudou
                && let (presenca::Estado::Jogando { onde: Some(presenca::Onde::Servidor(s)), .. }, Some(p), Some((_, pasta, _))) = (&estado, &pastas, jogo.atual.lock().unwrap().clone())
            {
                let _ = ligeirinho_core::servidores::registrar_ultimo(&p.raiz, s, &pasta);
            }
            if mudou {
                if cfg.discord {
                    discord.mostrar(&estado, cfg.mostrar_servidor);
                } else {
                    discord.limpar();
                }
                anterior = Some(agora);
            }
            if cfg.online && (mudou || ultimo_envio.elapsed() >= std::time::Duration::from_secs(60)) {
                ultimo_envio = std::time::Instant::now();
                let (status, _, servidor) = estado.para_amigos(cfg.mostrar_servidor);
                // Instância para os amigos poderem entrar na sessão (nome, modpack, versão, loader).
                let reportada = match (&estado, &pastas) {
                    (presenca::Estado::Jogando { .. }, Some(p)) => jogo.atual.lock().unwrap().clone().and_then(|(_, pasta, _)| instancia_para_amigos(p, &pasta)),
                    _ => None,
                };
                // Sem conta ou sem internet: tenta de novo na próxima volta, sem avisar ninguém.
                let _ = amigos::presenca(&api.0, &contas, status, reportada.as_ref(), servidor.as_deref(), cfg.mostrar_servidor).await;
            }
            // Mantém a API acordada enquanto o launcher está aberto: no plano grátis do Render ela dorme
            // depois de 15 min sem pedidos e leva até 1 min para voltar. Um GET leve ao abrir (acorda antes
            // de o jogo precisar) e a cada 10 min; a presença acima já conta quando há conta logada.
            if cfg.online && client_mod::api().starts_with("https://") && ultimo_ping.elapsed() >= std::time::Duration::from_secs(600) {
                ultimo_ping = std::time::Instant::now();
                let url = format!("{}/saude", client_mod::api().trim_end_matches('/'));
                let http = http.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = http.get(url).timeout(std::time::Duration::from_secs(90)).enviar_api().await;
                });
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    });
}

/// A instância aberta no formato da presença (nome, ícone, modpack, Minecraft e loader).
fn instancia_para_amigos(p: &Pastas, id: &str) -> Option<amigos::PresencaInstancia> {
    let i = instancias::achar(p, id)?;
    Some(amigos::PresencaInstancia {
        nome: i.nome,
        icone: amigos::icone_valido(i.icone_dados),
        modpack: i.modpack.map(|m| match m.projeto {
            Some(projeto) => amigos::PresencaModpack { fonte: "modrinth".into(), id: projeto, versao: Some(m.versao), nome: m.nome },
            None => amigos::PresencaModpack { fonte: "local".into(), id: m.nome.clone(), versao: Some(m.versao), nome: m.nome },
        }),
        minecraft: i.versao,
        loader: Some(i.loader),
    })
}

/// Resultado de "Entrar na sessão": o que a tela faz em seguida.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EntrarSessao {
    /// Instâncias locais compatíveis (mesma versão primeiro). Vazia: instalar o modpack ou nada a fazer.
    instancias: Vec<amigos::Compativel>,
    /// Projeto do Modrinth para o "Instalar modpack" quando não há instância compatível.
    instalar: Option<String>,
}

/// Procura as instâncias locais que servem para entrar na sessão do amigo.
#[tauri::command]
fn sessao_amigo_procurar(alvo: amigos::PresencaInstancia) -> Result<EntrarSessao, String> {
    let locais = instancias::listar(&pastas()?);
    let instancias = amigos::compativeis(&locais, &alvo);
    let instalar = alvo.modpack.filter(|m| m.fonte == "modrinth").map(|m| m.id);
    Ok(EntrarSessao { instancias, instalar })
}

/// Com "online" desligado (Privacidade), nada vai para a nuvem do Ligeirinho.
fn online_ligado() -> Result<(), String> {
    let p = pastas()?;
    if config::ler(&p, system::memoria_total_mb()).online {
        Ok(())
    } else {
        Err("Amigos e presença estão desligados. Ligue em Configurações → Privacidade.".into())
    }
}

/// Pedido à API do Ligeirinho: só com o online ligado, e o erro vira texto para a tela.
async fn na_api<T, E: std::fmt::Display>(pedido: impl std::future::Future<Output = Result<T, E>>) -> Result<T, String> {
    online_ligado()?;
    pedido.await.texto()
}

use ligeirinho_core::salvos;

/// Pedido da conta ativa que guarda a resposta boa e, com a API fora do ar, devolve a guardada
/// (`true` = é a salva).
async fn com_salvo<T: Serialize + serde::de::DeserializeOwned>(contas: &Contas, nome: &str, pedido: impl std::future::Future<Output = ligeirinho_core::Resultado<T>>) -> Result<(T, bool), String> {
    let chave = chave_da_conta(contas, nome).await;
    salvos::com_salvo(&pastas()?.raiz, &chave, pedido).await.texto()
}

/// Cada conta tem os seus dados salvos: trocar de conta offline não mostra os da outra.
async fn chave_da_conta(contas: &Contas, nome: &str) -> String {
    let ativa = contas.listar().await.ok().and_then(|l| l.into_iter().find(|c| c.ativa));
    format!("{nome}-{}", ativa.map_or_else(|| "sem-conta".into(), |c| c.id))
}

/// O servidor do Ligeirinho não respondeu ao último pedido: a tela avisa que os dados são os salvos.
#[tauri::command]
fn sem_conexao_estado() -> bool {
    salvos::sem_conexao()
}

#[tauri::command]
async fn amigos_listar(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<ListaAmigos, String> {
    online_ligado()?;
    let (mut lista, salva) = com_salvo(&contas, "amigos", amigos::listar(&api.0, &contas)).await?;
    if salva {
        // Quem estava online quando a lista foi salva pode não estar mais.
        for a in &mut lista.amigos {
            a.online = false;
            (a.presenca, a.status, a.instancia, a.servidor, a.desde) = (None, None, None, None, None);
        }
    }
    Ok(lista)
}

use ligeirinho_core::skins_salvas;

const SEM_CONTA_SKIN: &str = "Entre com a sua conta Microsoft na tela Contas para trocar a skin.";

/// Sessão do Minecraft da conta em uso, para mexer na skin oficial. `uuid` é a conta que pediu: se
/// a pessoa trocou de conta no meio, a skin não vai para a outra.
async fn token_minecraft(contas: &Contas, uuid: &str) -> Result<String, String> {
    online_ligado()?;
    match contas.sessao_para_jogar().await.texto()? {
        Some(s) if s.uuid != uuid => Err("A conta em uso mudou. Tente de novo.".into()),
        Some(s) if !s.offline => Ok(s.token),
        Some(_) => Err("Sem conexão com a Microsoft agora. Tente de novo quando a internet voltar.".into()),
        None => Err(SEM_CONTA_SKIN.into()),
    }
}

/// Uma troca de skin por vez: a pendente não é mandada duas vezes.
static ENVIO_SKIN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn uuid_ativo(contas: &Contas) -> Result<Option<String>, String> {
    Ok(contas.listar().await.texto()?.into_iter().find(|c| c.ativa).map(|c| c.id))
}

/// Por que a skin não chegou à conta. `recusada`: a Mojang não aceita essa imagem.
struct FalhaSkin {
    recusada: bool,
    mensagem: String,
}

/// Manda a skin para a conta oficial e tira o "pendente".
async fn mandar_skin(contas: &Contas, raiz: &std::path::Path, uuid: &str, hash: &str, png: Vec<u8>, slim: bool) -> Result<(), FalhaSkin> {
    let passageira = |mensagem| FalhaSkin { recusada: false, mensagem };
    let token = token_minecraft(contas, uuid).await.map_err(passageira)?;
    let url = ligeirinho_core::skins::trocar(&net::cliente(), &token, png, slim)
        .await
        .map_err(|e| FalhaSkin { recusada: matches!(e, ligeirinho_core::Erro::Validacao(_)), mensagem: e.to_string() })?;
    skins_salvas::confirmar(raiz, uuid, hash, url, chrono_ms()).texto().map_err(passageira)
}

/// Resultado da troca: `aviso` diz por que ela ainda não chegou à conta (já vale neste computador).
#[derive(Serialize)]
struct SkinAplicada {
    aviso: Option<String>,
}

/// Skin escolhida na tela: um arquivo novo ou uma do histórico.
enum Escolha {
    Nova(Vec<u8>, bool),
    DoHistorico(String),
}

async fn aplicar_skin(contas: &Contas, escolha: Escolha) -> Result<SkinAplicada, String> {
    let raiz = pastas()?.raiz;
    let uuid = uuid_ativo(contas).await?.ok_or(SEM_CONTA_SKIN)?;
    let _envio = ENVIO_SKIN.lock().await;
    let antes = skins_salvas::ler(&raiz, &uuid).unwrap_or_default();
    let (hash, png, slim) = match escolha {
        Escolha::Nova(png, slim) => {
            ligeirinho_core::skins::validar_png(&png)?;
            (skins_salvas::usar_nova(&raiz, &uuid, &png, slim, chrono_ms()).texto()?, png, slim)
        }
        Escolha::DoHistorico(hash) => {
            let (png, slim) = skins_salvas::usar_do_historico(&raiz, &uuid, &hash, chrono_ms()).texto()?;
            (hash, png, slim)
        }
    };
    match mandar_skin(contas, &raiz, &uuid, &hash, png, slim).await {
        Ok(()) => Ok(SkinAplicada { aviso: None }),
        Err(f) if f.recusada => {
            skins_salvas::desfazer(&raiz, &uuid, &hash, &antes).texto()?;
            Err(f.mensagem)
        }
        Err(f) => Ok(SkinAplicada { aviso: Some(f.mensagem) }),
    }
}

#[tauri::command]
async fn skin_trocar(png: Vec<u8>, slim: bool, contas: State<'_, Arc<Contas>>) -> Result<SkinAplicada, String> {
    aplicar_skin(&contas, Escolha::Nova(png, slim)).await
}

#[tauri::command]
async fn skin_usar(hash: String, contas: State<'_, Arc<Contas>>) -> Result<SkinAplicada, String> {
    aplicar_skin(&contas, Escolha::DoHistorico(hash)).await
}

#[tauri::command]
async fn skin_resetar(contas: State<'_, Arc<Contas>>) -> Result<(), String> {
    let raiz = pastas()?.raiz;
    let uuid = uuid_ativo(&contas).await?.ok_or(SEM_CONTA_SKIN)?;
    let _envio = ENVIO_SKIN.lock().await;
    let token = token_minecraft(&contas, &uuid).await?;
    ligeirinho_core::skins::resetar(&net::cliente(), &token).await.texto()?;
    skins_salvas::usar_padrao(&raiz, &uuid, chrono_ms()).texto()
}

/// Skins guardadas da conta em uso, sem as imagens (a tela pede cada uma quando aparece).
#[tauri::command]
async fn skin_historico(contas: State<'_, Arc<Contas>>) -> Result<skins_salvas::DaConta, String> {
    let raiz = pastas()?.raiz;
    Ok(uuid_ativo(&contas).await?.and_then(|u| skins_salvas::ler(&raiz, &u)).unwrap_or_default())
}

/// Skin de outro jogador (nick, UUID ou link do NameMC/Mojang). Com conta, já entra no histórico
/// (sem virar a ativa): a pessoa confere na prévia e aplica.
#[tauri::command]
async fn skin_importar(entrada: String, contas: State<'_, Arc<Contas>>) -> Result<ligeirinho_core::skins_namemc::Importada, String> {
    let importada = ligeirinho_core::skins_namemc::importar(&ligeirinho_core::skins_namemc::cliente(), &entrada).await.texto()?;
    if let Some(uuid) = uuid_ativo(&contas).await? {
        skins_salvas::guardar(&pastas()?.raiz, &uuid, &importada.png, importada.slim, chrono_ms()).texto()?;
    }
    Ok(importada)
}

#[tauri::command]
async fn skin_guardada(hash: String) -> Result<Option<String>, String> {
    Ok(skins_salvas::imagem(&pastas()?.raiz, &hash))
}

/// Em segundo plano, depois de listar as contas: manda a troca feita sem internet ou guarda a skin
/// que mudou fora daqui. `true` quando a tela precisa reler.
#[tauri::command]
async fn skin_sincronizar(contas: State<'_, Arc<Contas>>) -> Result<bool, String> {
    let raiz = pastas()?.raiz;
    let Some(uuid) = uuid_ativo(&contas).await? else { return Ok(false) };
    if skins_salvas::ler(&raiz, &uuid).is_some_and(|d| d.pendente) {
        let _envio = ENVIO_SKIN.lock().await;
        // Outra troca pode ter resolvido enquanto esperava a vez.
        let Some(d) = skins_salvas::ler(&raiz, &uuid).filter(|d| d.pendente) else { return Ok(true) };
        let (Some(hash), Some((png, slim))) = (d.ativa, skins_salvas::ativa(&raiz, &uuid)) else { return Ok(false) };
        return match mandar_skin(&contas, &raiz, &uuid, &hash, png, slim).await {
            Ok(()) => Ok(true),
            // Recusada de vez: deixa de insistir; vale de novo a da conta na próxima busca.
            Err(f) if f.recusada => skins_salvas::desfazer(&raiz, &uuid, &hash, &Default::default()).map(|_| true).texto(),
            Err(f) => Err(f.mensagem),
        };
    }
    skins_salvas::sincronizar(&net::cliente(), &raiz, &uuid).await.texto()
}

/// O que o launcher sabe da placa de vídeo (só para mostrar; a escolha é automática).
#[tauri::command]
fn gpu_detectada() -> ligeirinho_core::gpu::Gpus {
    ligeirinho_core::gpu::detectar()
}

#[tauri::command]
fn sessao_api_estado(api: State<'_, Arc<ApiAmigos>>) -> Option<ligeirinho_core::dispositivo::Bloqueio> {
    api.0.sessao().bloqueio()
}

#[tauri::command]
async fn sessao_api_usar_aqui(substituir: Option<String>, contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<(), String> {
    na_api(api.0.usar_aqui(&contas, substituir)).await
}

#[tauri::command]
async fn dispositivos_listar(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<serde_json::Value, String> {
    online_ligado()?;
    com_salvo(&contas, "computadores", ligeirinho_core::dispositivo::listar(&api.0, &contas)).await.map(|(v, _)| v)
}

#[tauri::command]
async fn dispositivos_desconectar(id: String, contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<(), String> {
    na_api(ligeirinho_core::dispositivo::desconectar(&api.0, &contas, &id)).await
}

#[tauri::command]
async fn premium_meu(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<ligeirinho_core::premium::Premium, String> {
    online_ligado()?;
    com_salvo(&contas, "premium", ligeirinho_core::premium::meu(&api.0, &contas)).await.map(|(v, _)| v)
}

#[tauri::command]
async fn premium_ativar(key: String, email: String, contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<ligeirinho_core::premium::Premium, String> {
    na_api(ligeirinho_core::premium::ativar(&api.0, &contas, &key, &email)).await
}

#[tauri::command]
async fn privacidade_meus_dados(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<String, String> {
    let dados = amigos::meus_dados(&api.0, &contas).await.texto()?;
    Ok(serde_json::to_string_pretty(&dados).unwrap_or_default())
}

/// Apaga a conta na nuvem e desliga o online, para a presença não recriar a conta.
#[tauri::command]
async fn privacidade_apagar(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>) -> Result<(), String> {
    let p = pastas()?;
    let mut cfg = config::ler(&p, system::memoria_total_mb());
    cfg.online = false;
    config::gravar(&p, &cfg).texto()?;
    amigos::apagar_meus_dados(&api.0, &contas).await.texto()?;
    if let Some(ativa) = contas.listar().await.texto()?.into_iter().find(|c| c.ativa) {
        salvos::esquecer_conta(&p.raiz, &ativa.id);
    }
    Ok(())
}

/// Envia o relatório do crash: só pelo botão "Enviar ao suporte".
#[tauri::command]
async fn crash_enviar(client: State<'_, Arc<ClientMod>>, instancia: String, crash: ligeirinho_core::crash::Crash) -> Result<(), String> {
    let (loader, versao, pasta) = self::instancia(&instancia).ok_or("instância desconhecida")?;
    let client = match (pasta == INSTANCIA_PVP, client.estado.lock().unwrap().clone()) {
        (true, Some(EstadoClient::Pronto { versao, .. })) => Some(versao),
        _ => None,
    };
    let r = ligeirinho_core::crash::montar(&crash, env!("CARGO_PKG_VERSION"), &versao, loader.nome());
    ligeirinho_core::crash::enviar(&net::cliente(), client_mod::api(), &pastas()?, &pasta, &crash, &r, client).await.texto()
}

/// Link da página do mod culpado (Modrinth, ou a busca pelo nome). Quem abre é `conteudo_abrir_link`.
#[tauri::command]
async fn crash_pagina_mod(instancia: String, arquivo: String) -> Result<String, String> {
    let (_, _, pasta) = self::instancia(&instancia).ok_or("instância desconhecida")?;
    ligeirinho_core::crash::pagina_do_mod(&net::cliente(), &pastas()?, &pasta, &arquivo).await.texto()
}

#[tauri::command]
async fn amigos_pedir(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>, nome: String) -> Result<(), String> {
    na_api(amigos::pedir(&api.0, &contas, &nome)).await
}

#[tauri::command]
async fn amigos_responder(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>, uuid: String, aceitar: bool) -> Result<(), String> {
    if aceitar { na_api(amigos::aceitar(&api.0, &contas, &uuid)).await } else { na_api(amigos::recusar(&api.0, &contas, &uuid)).await }
}

#[tauri::command]
async fn amigos_remover(contas: State<'_, Arc<Contas>>, api: State<'_, Arc<ApiAmigos>>, uuid: String) -> Result<(), String> {
    na_api(amigos::remover(&api.0, &contas, &uuid)).await
}

// --- Convites e amigos no jogo (fase 6) ---------------------------------

use amigos::jogo::{self as ponte, Acao};
use amigos::{Convite, ListaConvites};

/// O que o launcher sabe dos convites e o que vai para o mod no próximo `amigos.json`.
#[derive(Default)]
struct Convites {
    lista: Mutex<ListaConvites>,
    aviso: Mutex<Option<ponte::Aviso>>,
    conectar: Mutex<Option<ponte::Conectar>>,
    /// Pede ao laço que releia tudo já (resposta pela tela, convite enviado).
    reler: std::sync::atomic::AtomicBool,
}

impl Convites {
    fn avisar(&self, texto: impl Into<String>) {
        *self.aviso.lock().unwrap() = Some(ponte::Aviso { texto: texto.into(), em: chrono_ms() });
    }
    /// Convite aceito com o jogo aberto: o mod troca de servidor sozinho e mostra o aviso.
    fn entrar_no_jogo(&self, c: &Convite) {
        *self.conectar.lock().unwrap() = Some(ponte::Conectar { servidor: c.servidor.clone(), em: chrono_ms() });
        self.avisar(format!("Entrando em {} com {}…", c.servidor, c.nome));
    }
}

/// Onde o jogador está agora: (pasta da instância, servidor), se o jogo está aberto num servidor.
fn servidor_atual(jogo: &Jogo) -> Option<(String, String)> {
    let (_, pasta, _) = jogo.atual.lock().unwrap().clone()?;
    match presenca::ler_estado_mod(&Pastas::padrao().ok()?.instancia(&pasta))? {
        presenca::Onde::Servidor(s) => Some((pasta, s)),
        _ => None,
    }
}

/// Instância para entrar no servidor do convite: a de quem convidou, se existir aqui; senão o PvP clássico.
fn instancia_do_convite(c: &Convite) -> String {
    c.instancia.as_deref().filter(|i| instancia(i).is_some()).unwrap_or(INSTANCIA_PVP).to_string()
}

async fn enviar_convite(api: &ApiAmigos, contas: &Contas, jogo: &Jogo, uuid: &str) -> Result<Convite, String> {
    online_ligado()?;
    let (pasta, servidor) = servidor_atual(jogo).ok_or("Entre em um servidor (com o Ligeirinho Client) para convidar seus amigos.")?;
    amigos::convidar(&api.0, contas, uuid, &servidor, Some(&pasta)).await.texto()
}

/// A cada segundo: lê as ações do mod; a cada 10 s, os convites (avisa a tela dos novos); com o jogo
/// aberto, a cada 15 s, os amigos, e grava tudo em `ligeirinho/amigos.json` para o mod.
fn iniciar_convites(app: AppHandle, jogo: Arc<Jogo>, contas: Arc<Contas>, api: Arc<ApiAmigos>, convites: Arc<Convites>) {
    use std::time::{Duration, Instant};
    tauri::async_runtime::spawn(async move {
        let longe = Instant::now() - Duration::from_secs(3600);
        let (mut ultimo_convites, mut ultimo_amigos) = (longe, longe);
        let mut vistos: std::collections::HashSet<String> = Default::default();
        let mut primeira = true;
        let mut amigos_jogo: Vec<amigos::Amigo> = Vec::new();
        let mut erro: Option<String> = None;
        let mut gravado: Option<ponte::ParaMod> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let pastas = Pastas::padrao().ok();
            let online = pastas.as_ref().is_some_and(|p| config::ler(p, system::memoria_total_mb()).online);
            let aberto = jogo.atual.lock().unwrap().clone().map(|(_, pasta, _)| pasta);
            let pasta_jogo = aberto.as_ref().zip(pastas.as_ref()).map(|(i, p)| p.instancia(i));
            let mut mudou = convites.reler.swap(false, std::sync::atomic::Ordering::Relaxed);

            // Ações do mod (só existem com o jogo aberto).
            if let Some(pasta) = &pasta_jogo {
                for acao in ponte::tirar_acoes(pasta) {
                    mudou = true;
                    if !online {
                        convites.avisar("Amigos estão desligados nas Configurações do launcher (Privacidade).");
                        continue;
                    }
                    match acao {
                        Acao::Convidar { uuid } => match enviar_convite(&api, &contas, &jogo, &uuid).await {
                            Ok(c) => convites.avisar(format!("Convite enviado para {}.", c.nome)),
                            Err(e) => convites.avisar(e),
                        },
                        Acao::Aceitar { id } => match amigos::responder_convite(&api.0, &contas, &id, true).await {
                            // Convite para uma sala do Jogar junto: entra pelo launcher, não pelo jogo.
                            Ok(Some(c)) if ligeirinho_core::salas::codigo_do_convite(&c.servidor).is_some() => {
                                let codigo = ligeirinho_core::salas::codigo_do_convite(&c.servidor).unwrap_or_default();
                                convites.avisar(format!("Para jogar com {}, abra Amigos no launcher e entre na sala {codigo}.", c.nome));
                            }
                            Ok(Some(c)) => convites.entrar_no_jogo(&c),
                            Ok(None) => {}
                            Err(e) => convites.avisar(e.to_string()),
                        },
                        Acao::Recusar { id } => {
                            if let Err(e) = amigos::responder_convite(&api.0, &contas, &id, false).await {
                                convites.avisar(e.to_string());
                            }
                        }
                    }
                }
            }
            if !online {
                if let Some(pasta) = &pasta_jogo {
                    let dados = ponte::ParaMod {
                        formato: 1,
                        erro: Some("Amigos estão desligados nas Configurações do launcher (Privacidade).".into()),
                        aviso: convites.aviso.lock().unwrap().clone(),
                        ..Default::default()
                    };
                    if gravado.as_ref().map(|g| (&g.erro, &g.aviso)) != Some((&dados.erro, &dados.aviso)) {
                        let _ = ponte::gravar(pasta, &ponte::ParaMod { atualizado_em: chrono_ms(), ..dados.clone() });
                        gravado = Some(dados);
                    }
                }
                continue;
            }

            if mudou || ultimo_convites.elapsed() >= Duration::from_secs(10) {
                ultimo_convites = Instant::now();
                match amigos::convites(&api.0, &contas).await {
                    Ok(l) => {
                        for c in &l.recebidos {
                            // Na primeira leitura, os que já estavam lá não viram notificação de novo.
                            if vistos.insert(c.id.clone()) && !primeira {
                                let _ = app.emit("convite-novo", c);
                                mudou = true;
                            }
                        }
                        primeira = false;
                        let _ = app.emit("convites", &l);
                        *convites.lista.lock().unwrap() = l;
                        erro = None;
                    }
                    Err(e) => erro = Some(e.to_string()),
                }
            }

            let Some(pasta) = &pasta_jogo else {
                // Jogo fechado: o próximo começa sem aviso nem pedido de conexão velhos.
                gravado = None;
                convites.conectar.lock().unwrap().take();
                convites.aviso.lock().unwrap().take();
                continue;
            };
            if mudou || ultimo_amigos.elapsed() >= Duration::from_secs(15) {
                ultimo_amigos = Instant::now();
                match amigos::listar(&api.0, &contas).await {
                    Ok(mut l) => {
                        l.amigos.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
                        amigos_jogo = l.amigos;
                        erro = None;
                    }
                    Err(e) => erro = Some(e.to_string()),
                }
            }
            let dados = ponte::ParaMod {
                formato: 1,
                atualizado_em: 0,
                erro: erro.clone().map(|e| format!("Não deu para falar com o Ligeirinho: {e}")),
                amigos: amigos_jogo.clone(),
                convites: convites.lista.lock().unwrap().recebidos.clone(),
                aviso: convites.aviso.lock().unwrap().clone(),
                conectar: convites.conectar.lock().unwrap().clone(),
            };
            // Só grava quando muda (o mod relê pela data do arquivo).
            if gravado.as_ref() != Some(&dados) {
                if let Err(e) = ponte::gravar(pasta, &ponte::ParaMod { atualizado_em: chrono_ms(), ..dados.clone() }) {
                    eprintln!("[convites] não gravou amigos.json: {e}");
                }
                gravado = Some(dados);
            }
        }
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvitesTela {
    #[serde(flatten)]
    lista: ListaConvites,
    /// Servidor onde o jogador está agora (o botão Convidar só aparece com ele).
    servidor_atual: Option<String>,
}

#[tauri::command]
async fn convites_listar(
    contas: State<'_, Arc<Contas>>,
    api: State<'_, Arc<ApiAmigos>>,
    jogo: State<'_, Arc<Jogo>>,
    convites: State<'_, Arc<Convites>>,
) -> Result<ConvitesTela, String> {
    online_ligado()?;
    let lista = amigos::convites(&api.0, &contas).await.texto()?;
    *convites.lista.lock().unwrap() = lista.clone();
    Ok(ConvitesTela { lista, servidor_atual: servidor_atual(&jogo).map(|(_, s)| s) })
}

#[tauri::command]
async fn convites_enviar(
    contas: State<'_, Arc<Contas>>,
    api: State<'_, Arc<ApiAmigos>>,
    jogo: State<'_, Arc<Jogo>>,
    convites: State<'_, Arc<Convites>>,
    uuid: String,
) -> Result<Convite, String> {
    let c = enviar_convite(&api, &contas, &jogo, &uuid).await?;
    convites.avisar(format!("Convite enviado para {}.", c.nome));
    convites.reler.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(c)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConviteAceito {
    servidor: String,
    /// Instância para abrir (a tela chama `servidores_entrar` com ela quando `no_jogo` é falso).
    instancia: String,
    /// O jogo já está aberto com o Ligeirinho Client: ele mesmo troca de servidor.
    no_jogo: bool,
    /// Convite para uma sala do Jogar junto: a tela entra na sala com este código.
    sala: Option<String>,
}

#[tauri::command]
async fn convites_responder(
    contas: State<'_, Arc<Contas>>,
    api: State<'_, Arc<ApiAmigos>>,
    jogo: State<'_, Arc<Jogo>>,
    convites: State<'_, Arc<Convites>>,
    id: String,
    aceitar: bool,
) -> Result<Option<ConviteAceito>, String> {
    online_ligado()?;
    // Convite para uma sala: só responde; a tela entra na sala (com o jogo aberto ou não).
    let servidor = convites.lista.lock().unwrap().recebidos.iter().find(|c| c.id == id).map(|c| c.servidor.clone());
    if let Some(codigo) = servidor.as_deref().and_then(ligeirinho_core::salas::codigo_do_convite) {
        let r = amigos::responder_convite(&api.0, &contas, &id, aceitar).await.texto()?;
        convites.reler.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(r.map(|c| ConviteAceito { instancia: instancia_do_convite(&c), servidor: c.servidor, no_jogo: false, sala: Some(codigo) }));
    }
    // Jogo aberto: só dá para trocar de servidor por dentro se for uma instância com o Ligeirinho Client.
    let aberto = jogo.atual.lock().unwrap().clone().map(|(_, pasta, _)| pasta);
    let no_jogo = match (&aberto, aceitar) {
        (Some(pasta), true) => {
            let com_mod = Pastas::padrao().is_ok_and(|p| p.instancia(pasta).join("ligeirinho").join("estado.json").is_file());
            if !com_mod {
                return Err("Feche o jogo aberto para entrar no servidor do convite.".into());
            }
            true
        }
        _ => jogo.fechar.lock().unwrap().is_some() && aceitar,
    };
    if no_jogo && aberto.is_none() {
        return Err("O jogo está abrindo. Espere ele terminar para aceitar o convite.".into());
    }
    let r = amigos::responder_convite(&api.0, &contas, &id, aceitar).await.texto()?;
    convites.reler.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(r.map(|c| {
        if no_jogo {
            convites.entrar_no_jogo(&c);
        }
        let sala = ligeirinho_core::salas::codigo_do_convite(&c.servidor);
        ConviteAceito { instancia: instancia_do_convite(&c), servidor: c.servidor, no_jogo: no_jogo && sala.is_none(), sala }
    }))
}

// --- Backup de mundos ---------------------------------------------------

/// Roda `f` depois de `ms` milissegundos, sem travar a abertura (dá tempo da tela montar).
fn depois(app: &AppHandle, ms: u64, f: impl FnOnce(AppHandle) + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        f(app);
    });
}

/// Cria a pasta (se faltar) e abre no gerenciador de arquivos.
fn abrir_pasta(pasta: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(pasta).texto()?;
    open::that_detached(pasta).texto()
}

async fn bloqueante<T: Send + 'static>(f: impl FnOnce(Pastas) -> ligeirinho_core::Resultado<T> + Send + 'static) -> Result<T, String> {
    let p = pastas()?;
    tauri::async_runtime::spawn_blocking(move || f(p)).await.texto()?.texto()
}

/// Mundos de todas as instâncias (a tela Mundos filtra por instância no navegador).
#[tauri::command]
async fn backup_mundos_todos() -> Result<Vec<Mundo>, String> {
    bloqueante(move |p| {
        let ids: Vec<String> = instancias::listar(&p).into_iter().map(|i| i.id).collect();
        Ok(backup::listar_mundos_de(&p, &ids))
    })
    .await
}

#[tauri::command]
async fn backup_mundos(instancia: String) -> Result<Vec<Mundo>, String> {
    bloqueante(move |p| backup::listar_mundos(&p, &instancia)).await
}

#[tauri::command]
async fn backup_listar(instancia: String, mundo: String) -> Result<Vec<Backup>, String> {
    bloqueante(move |p| backup::listar_backups(&p, &instancia, &mundo)).await
}

#[tauri::command]
async fn backup_criar(instancia: String, mundo: String) -> Result<Backup, String> {
    bloqueante(move |p| backup::criar(&p, &instancia, &mundo, backup::Motivo::Manual)).await
}

#[tauri::command]
async fn backup_restaurar(jogo: State<'_, Arc<Jogo>>, instancia: String, mundo: String, arquivo: String) -> Result<(), String> {
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de restaurar um mundo.".into());
    }
    bloqueante(move |p| backup::restaurar(&p, &instancia, &mundo, &arquivo)).await
}

#[tauri::command]
async fn backup_apagar(instancia: String, mundo: String, arquivo: String) -> Result<(), String> {
    bloqueante(move |p| backup::apagar(&p, &instancia, &mundo, &arquivo)).await
}

#[tauri::command]
fn backup_abrir_pasta(instancia: String) -> Result<(), String> {
    let pasta = backup::pasta(&pastas()?, &instancia);
    abrir_pasta(&pasta)
}

// --- Configurações ------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfigTela {
    config: Config,
    memoria_total_mb: u64,
    /// Memória automática de cada perfil numa versão nova sem mods, para a tela mostrar.
    memoria_por_perfil: std::collections::BTreeMap<&'static str, u32>,
}

#[tauri::command]
fn config_ler() -> Result<ConfigTela, String> {
    let pastas = pastas()?;
    let total = system::memoria_total_mb();
    let memoria_por_perfil = [("leve", Perfil::Leve), ("equilibrado", Perfil::Equilibrado), ("maximo", Perfil::Maximo)]
        .map(|(id, p)| (id, desempenho::memoria_mb(p, total, 21, 0)))
        .into();
    Ok(ConfigTela { config: config::ler(&pastas, total), memoria_total_mb: total, memoria_por_perfil })
}

#[tauri::command]
fn config_gravar(config: Config) -> Result<Config, String> {
    let pastas = pastas()?;
    let anterior = config::ler(&pastas, system::memoria_total_mb());
    let mut c = config.normalizar(system::memoria_total_mb());
    // O vínculo só muda por discord_vincular/discord_desvincular. A cópia da tela vem sem o token
    // (ou velha): gravá-la apagaria o token logo depois de vincular.
    c.discord_vinculo = anterior.discord_vinculo.clone();
    // Só muda por servidor_teste_gravar, que confere o endereço e o acesso.
    c.servidor_teste = anterior.servidor_teste.clone();
    if c.online != anterior.online || c.mostrar_servidor != anterior.mostrar_servidor || c.relatorio_crash != anterior.relatorio_crash {
        c.escolha_privacidade = Some(ligeirinho_core::config::RegistroEscolhaPrivacidade::agora(
            c.online, c.mostrar_servidor, c.relatorio_crash,
        ));
    }
    config::gravar(&pastas, &c).texto()?;
    Ok(c)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServidorTeste {
    /// Admin ou owner: só então a opção aparece.
    permitido: bool,
    /// Endereço em uso agora. `None` = servidor normal.
    em_uso: Option<&'static str>,
}

#[tauri::command]
fn servidor_teste_ler() -> Result<ServidorTeste, String> {
    Ok(ServidorTeste {
        permitido: ligeirinho_core::tester::pode_usar_servidor_teste(&pastas()?),
        em_uso: client_mod::em_teste().then(client_mod::api),
    })
}

/// Troca a API (vazio = a normal) e reabre o launcher.
#[tauri::command]
fn servidor_teste_gravar(app: AppHandle, jogo: State<'_, Arc<Jogo>>, url: String) -> Result<(), String> {
    let pastas = pastas()?;
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de trocar de servidor.".into());
    }
    let novo = if url.trim().is_empty() { None } else { Some(client_mod::validar_servidor_teste(&url).texto()?) };
    if novo.is_some() && !ligeirinho_core::tester::pode_usar_servidor_teste(&pastas) {
        return Err("Só admins podem usar o servidor de teste.".into());
    }
    let mut c = config::ler(&pastas, system::memoria_total_mb());
    c.servidor_teste = novo;
    config::gravar(&pastas, &c).texto()?;
    app.restart();
}

/// O vínculo do Discord é da API de produção: no servidor de teste ele não muda.
fn vinculo_liberado() -> Result<(), String> {
    if client_mod::em_teste() {
        return Err("O Discord fica desligado no servidor de teste. Volte ao servidor normal em Configurações, Avançado.".into());
    }
    Ok(())
}

#[tauri::command]
fn fechar_jogo(jogo: State<'_, Arc<Jogo>>) {
    if let Some(tx) = jogo.fechar.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

/// Só em desenvolvimento: o PvP clássico abre com o mod Ligeirinho compilado no repositório
/// privado (`client/`, ao lado deste) e fala com o backend local.
#[cfg(debug_assertions)]
mod dev_local {
    use std::path::{Path, PathBuf};

    pub const API: &str = "http://127.0.0.1:8787";

    fn jar_mais_novo() -> Option<PathBuf> {
        let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../client/mod/forge-1.8.9/build/libs");
        std::fs::read_dir(libs)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let nome = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                nome.starts_with("ligeirinho-forge-1.8.9-") && nome.ends_with(".jar") && !nome.contains("-sources")
            })
            .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
    }

    /// Copia o jar para `mods/ligeirinho.jar` da instância e devolve uma linha para o log do jogo.
    pub fn instalar_mod(instancia: &Path) -> String {
        let mods = instancia.join("mods");
        let destino = mods.join("ligeirinho.jar");
        let Some(jar) = jar_mais_novo() else {
            let _ = std::fs::remove_file(&destino);
            return "[Ligeirinho] mod local não encontrado: rode `pnpm dev:tudo` ou compile client/mod (gradlew :forge-1.8.9:build).".into();
        };
        let copiar = std::fs::create_dir_all(&mods).and_then(|_| std::fs::copy(&jar, &destino));
        match copiar {
            Ok(_) => format!("[Ligeirinho] mod local instalado: {}", jar.file_name().unwrap_or_default().to_string_lossy()),
            Err(e) => format!("[Ligeirinho] não deu para copiar o mod local: {e}"),
        }
    }
}

// --- Contas (M4) --------------------------------------------------------

#[tauri::command]
async fn listar_contas(contas: State<'_, Arc<Contas>>) -> Result<Vec<Conta>, String> {
    let mut lista = contas.listar().await.texto()?;
    // A skin guardada no computador vale sobre o endereço do login: aparece sem internet e já trocada.
    let raiz = pastas()?.raiz;
    for c in &mut lista {
        c.skin = skins_salvas::para_a_tela(&raiz, &c.id, c.skin.take());
    }
    Ok(lista)
}

#[tauri::command]
async fn protecao_contas(contas: State<'_, Arc<Contas>>) -> Result<&'static str, String> {
    Ok(contas.protecao().await)
}

/// Abre o navegador do sistema. Só pelo núcleo: o webview não ganha um "abrir qualquer link".
async fn abrir_no_navegador(url: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || navegador::abrir(&url))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Não consegui abrir o navegador ({e})."))
}

/// Links de login esperando a pessoa autorizar, por origem ("discord" ou "microsoft").
static LINKS_LOGIN: Mutex<std::collections::BTreeMap<&'static str, String>> = Mutex::new(std::collections::BTreeMap::new());

#[derive(Clone, Serialize)]
struct LinkLogin {
    origem: &'static str,
    url: String,
    /// Por que o navegador não abriu, se não abriu.
    falha: Option<String>,
}

/// Mostra o link de login na tela (evento `login-link`) e tenta abrir o navegador. Se não abrir,
/// repete o evento com a falha; a espera continua, porque o link ainda vale.
fn abrir_login(app: &AppHandle, origem: &'static str, url: &str) {
    LINKS_LOGIN.lock().unwrap().insert(origem, url.to_string());
    let mut link = LinkLogin { origem, url: url.to_string(), falha: None };
    let _ = app.emit("login-link", link.clone());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = abrir_no_navegador(link.url.clone()).await {
            eprintln!("[login] {e}");
            link.falha = Some(e);
            let _ = app.emit("login-link", link);
        }
    });
}

fn esquecer_link(origem: &str) {
    LINKS_LOGIN.lock().unwrap().remove(origem);
}

/// Abre de novo o link do login em andamento. A tela diz só a origem, nunca a URL.
#[tauri::command]
async fn login_link_abrir(origem: String) -> Result<(), String> {
    let url = LINKS_LOGIN.lock().unwrap().get(origem.as_str()).cloned();
    abrir_no_navegador(url.ok_or("Esse login já terminou. Comece de novo.")?).await
}

/// Convite permanente do servidor do Ligeirinho no Discord.
const DISCORD_CONVITE: &str = "https://discord.gg/S6rpXw4njK";

/// Abre o convite do Discord no navegador (ou no app do Discord, se ele cuidar desses links).
#[tauri::command]
async fn abrir_discord() -> Result<(), String> {
    abrir_no_navegador(DISCORD_CONVITE.into()).await
}

/// Cancelamento do vínculo em andamento (só um por vez).
static VINCULO_EM_CURSO: Mutex<Option<oneshot::Sender<()>>> = Mutex::new(None);

/// Vincula o Discord: abre o navegador, espera a autorização e salva o vínculo na config.
#[tauri::command]
async fn discord_vincular(app: AppHandle) -> Result<ligeirinho_core::discord::ResultadoVinculo, String> {
    vinculo_liberado()?;
    let id = presenca::DISCORD_ID.unwrap_or_default();
    let pastas = Pastas::padrao().map_err(|e| e.to_string())?;
    let (tx, rx) = oneshot::channel();
    {
        let mut em_curso = VINCULO_EM_CURSO.lock().unwrap();
        if em_curso.is_some() {
            return Err("Já existe um vínculo esperando a autorização no navegador.".into());
        }
        *em_curso = Some(tx);
    }
    let abrir = move |url: &str| abrir_login(&app, "discord", url);
    let r = ligeirinho_core::discord::vincular(&net::cliente(), client_mod::api(), id, &abrir, rx).await;
    VINCULO_EM_CURSO.lock().unwrap().take();
    esquecer_link("discord");
    let mut r = r.map_err(|e| e.to_string())?;
    // O token do vínculo vai para o disco cifrado pelo cofre das contas (nunca em texto puro).
    if let Some(token) = r.token_vinculo.take() {
        if ligeirinho_core::contas::cofre::protecao().is_none() {
            let raiz = pastas.raiz.clone();
            let _ = tokio::task::spawn_blocking(move || ligeirinho_core::contas::cofre::iniciar(&raiz)).await;
        }
        match ligeirinho_core::contas::cofre::proteger(&token) {
            Ok(cifrado) => r.vinculo.token_vinculo = Some(cifrado),
            Err(e) => {
                eprintln!("[discord] não deu para guardar o token do vínculo: {e}");
                return Err("Não consegui guardar o vínculo do Discord com segurança neste computador. Tente vincular de novo.".into());
            }
        }
    }
    let total = system::memoria_total_mb();
    let mut c = config::ler(&pastas, total);
    c.discord_vinculo = Some(r.vinculo.clone());
    c.discord_perguntado = true;
    config::gravar(&pastas, &c).map_err(|e| e.to_string())?;
    r.vinculo.token_vinculo = None; // a tela não precisa do segredo, nem cifrado
    Ok(r)
}

/// Cancela o vínculo que espera o navegador (sem efeito se não houver).
#[tauri::command]
fn discord_cancelar() {
    if let Some(tx) = VINCULO_EM_CURSO.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

/// Apaga o vínculo daqui e avisa a API (se ela não responder, tudo bem).
#[tauri::command]
async fn discord_desvincular() -> Result<(), String> {
    vinculo_liberado()?;
    let pastas = Pastas::padrao().map_err(|e| e.to_string())?;
    let mut c = config::ler(&pastas, system::memoria_total_mb());
    let Some(v) = c.discord_vinculo.take() else { return Ok(()) };
    config::gravar(&pastas, &c).map_err(|e| e.to_string())?;
    // Sem vínculo, sem painel de admin.
    ligeirinho_core::admin::sair(&net::cliente(), client_mod::api(), &pastas).await;
    // Sem o cofre ou com o token ilegível, não há o que mandar: a API recusa e o vínculo some só daqui.
    let token = match v.token_vinculo.as_deref() {
        Some(cifrado) => {
            if ligeirinho_core::contas::cofre::protecao().is_none() {
                let raiz = pastas.raiz.clone();
                let _ = tokio::task::spawn_blocking(move || ligeirinho_core::contas::cofre::iniciar(&raiz)).await;
            }
            ligeirinho_core::contas::cofre::abrir(cifrado).ok()
        }
        None => None,
    };
    ligeirinho_core::discord::desvincular(&net::cliente(), client_mod::api(), &v.id, token.as_deref()).await;
    Ok(())
}

#[tauri::command]
async fn entrar_navegador(app: AppHandle, contas: State<'_, Arc<Contas>>) -> Result<Conta, String> {
    let abrir = move |url: &str| abrir_login(&app, "microsoft", url);
    let r = contas.entrar_navegador(&abrir).await.texto();
    esquecer_link("microsoft");
    r
}

/// Login por código: o código vai para a tela pelo evento `login-codigo` e a página da
/// Microsoft abre sozinha no navegador.
#[tauri::command]
async fn entrar_codigo(app: AppHandle, contas: State<'_, Arc<Contas>>) -> Result<Conta, String> {
    let ao_receber = move |c: &CodigoDispositivo| {
        let _ = app.emit("login-codigo", c.clone());
        abrir_login(&app, "microsoft", &c.verification_uri);
    };
    let r = contas.entrar_codigo(&ao_receber).await.texto();
    esquecer_link("microsoft");
    r
}

#[tauri::command]
async fn cancelar_login(contas: State<'_, Arc<Contas>>) -> Result<(), String> {
    contas.cancelar_login().await;
    Ok(())
}

#[tauri::command]
async fn ativar_conta(contas: State<'_, Arc<Contas>>, id: String) -> Result<(), String> {
    contas.ativar(&id).await.texto()
}

#[tauri::command]
async fn remover_conta(contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<Cosmeticos>>, id: String) -> Result<(), String> {
    contas.remover(&id).await.texto()?;
    cosmeticos.sair().await;
    salvos::esquecer_conta(&pastas()?.raiz, &id);
    Ok(())
}

// --- Cosméticos (Fase 5) ------------------------------------------------

/// Catálogo público, com `modelo` e `textura` como URLs da API (o webview busca direto).
#[tauri::command]
async fn cosmeticos_catalogo(cosmeticos: State<'_, Arc<Cosmeticos>>) -> Result<Catalogo, String> {
    salvos::com_salvo(&pastas()?.raiz, "catalogo", cosmeticos.catalogo()).await.map(|(c, _)| c).texto()
}

/// O que a tela de Cosméticos mostra na hora, sem rede: o catálogo, os itens da conta ativa e as
/// miniaturas da última vez.
#[derive(Serialize)]
struct CosmeticosSalvos {
    catalogo: Option<Catalogo>,
    eu: Option<Eu>,
    miniaturas: std::collections::HashMap<String, String>,
}

#[tauri::command]
async fn cosmeticos_salvos(contas: State<'_, Arc<Contas>>) -> Result<CosmeticosSalvos, String> {
    let raiz = pastas()?.raiz;
    let catalogo: Option<Catalogo> = salvos::ler(&raiz, "catalogo");
    let eu = salvos::ler(&raiz, &chave_da_conta(&contas, "cosmeticos").await);
    let miniaturas = catalogo.as_ref().map(|c| cache_cosmeticos::miniaturas(&raiz, c)).unwrap_or_default();
    Ok(CosmeticosSalvos { catalogo, eu, miniaturas })
}

/// Confere os modelos e texturas guardados com o servidor e devolve as URLs que mudaram.
#[tauri::command]
async fn cosmeticos_conferir(cosmeticos: State<'_, Arc<Cosmeticos>>) -> Result<Vec<String>, String> {
    let raiz = pastas()?.raiz;
    match salvos::ler::<Catalogo>(&raiz, "catalogo") {
        Some(c) => Ok(cache_cosmeticos::conferir(&raiz, &cosmeticos, &c).await),
        None => Ok(Vec::new()),
    }
}

/// Guarda a miniatura que a tela desenhou, para a próxima abertura.
#[tauri::command]
async fn cosmeticos_guardar_miniatura(id: String, imagem: String) -> Result<(), String> {
    let raiz = pastas()?.raiz;
    match salvos::ler::<Catalogo>(&raiz, "catalogo") {
        Some(c) => cache_cosmeticos::guardar_miniatura(&raiz, &c, &id, imagem).texto(),
        None => Ok(()),
    }
}

/// Itens e equipados da conta ativa (em debug, sem conta, da conta de desenvolvimento).
#[tauri::command]
async fn cosmeticos_eu(contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<Cosmeticos>>) -> Result<Eu, String> {
    let (eu, salvo) = com_salvo(&contas, "cosmeticos", cosmeticos.eu(&contas)).await?;
    if !salvo {
        // Prontos para o jogo abrir com eles sem a API.
        if let Err(e) = cosmeticos::guardar_para_o_jogo(&pastas()?, INSTANCIA_PVP, &eu.uuid, &eu.equipados) {
            eprintln!("[cosméticos] não deixou os equipados para o jogo: {e}");
        }
    }
    Ok(eu)
}

/// Equipa `id` no slot `tipo`, ou esvazia o slot com `id = null`.
#[tauri::command]
async fn cosmeticos_equipar(
    contas: State<'_, Arc<Contas>>,
    cosmeticos: State<'_, Arc<Cosmeticos>>,
    tipo: String,
    id: Option<String>,
) -> Result<Equipados, String> {
    let tipo = Tipo::de_texto(&tipo).ok_or("Tipo de cosmético desconhecido.")?;
    let r = cosmeticos.equipar(&contas, tipo, id.as_deref()).await.texto()?;
    let p = pastas()?;
    let chave = chave_da_conta(&contas, "cosmeticos").await;
    let mut uuid = contas.sessao_para_jogar().await.ok().flatten().map(|s| s.uuid);
    if let Some(mut eu) = salvos::ler::<Eu>(&p.raiz, &chave) {
        eu.equipados = r.clone();
        let _ = salvos::gravar(&p.raiz, &chave, &eu);
        uuid = uuid.or(Some(eu.uuid));
    }
    cosmeticos::avisar_jogo(&p, INSTANCIA_PVP, uuid.as_deref(), &r);
    Ok(r)
}

// --- Mods e conteúdo (Fase 5) -------------------------------------------

fn alvo(id: &str) -> Result<Alvo, String> {
    let (loader, versao, pasta) = instancia(id).ok_or("Instância não encontrada.")?;
    let pastas = pastas()?;
    Ok(Alvo { pasta: pastas.instancia(&pasta), loader: loader.nome(), versao })
}

fn ler_tipo(t: &str) -> Result<conteudo::Tipo, String> {
    conteudo::Tipo::de_texto(t).ok_or_else(|| "Tipo de conteúdo desconhecido.".into())
}

#[tauri::command]
fn conteudo_listar(instancia: String, tipo: String) -> Result<Vec<Instalado>, String> {
    conteudo::listar(&alvo(&instancia)?, ler_tipo(&tipo)?).texto()
}

#[tauri::command]
async fn conteudo_buscar(instancia: String, tipo: String, termo: String, ordem: String, offset: u32, quantidade: Option<u32>) -> Result<Pagina, String> {
    conteudo::buscar(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?, &termo, &ordem, offset, quantidade.unwrap_or(25))
        .await
        .texto()
}

/// Detalhes completos de um projeto do Modrinth (id ou slug) para a tela de detalhes.
#[tauri::command]
async fn conteudo_projeto(id_ou_slug: String) -> Result<conteudo::ProjetoCompleto, String> {
    conteudo::projeto_completo(&net::cliente(), &id_ou_slug).await.map_err(|e| e.to_string())
}

/// Abre no navegador do sistema um link da página do projeto. Só https, e só de quem o Modrinth
/// listou: o webview não ganha um "abrir qualquer link".
#[tauri::command]
async fn conteudo_abrir_link(url: String) -> Result<(), String> {
    let url = url.trim();
    if !url.starts_with("https://") || url.len() < 12 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Só links https abrem no navegador.".into());
    }
    abrir_no_navegador(url.to_string()).await
}

#[tauri::command]
async fn conteudo_instalar(instancia: String, tipo: String, projeto: String) -> Result<Vec<String>, String> {
    conteudo::instalar(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?, &projeto).await.texto()
}

#[tauri::command]
async fn conteudo_alternar(instancia: String, tipo: String, arquivo: String, ativo: bool) -> Result<String, String> {
    conteudo::alternar(&alvo(&instancia)?, ler_tipo(&tipo)?, &arquivo, ativo).await.texto()
}

#[tauri::command]
async fn conteudo_remover(instancia: String, tipo: String, arquivo: String) -> Result<(), String> {
    conteudo::remover(&alvo(&instancia)?, ler_tipo(&tipo)?, &arquivo).await.texto()
}

#[tauri::command]
async fn conteudo_atualizacoes(instancia: String, tipo: String) -> Result<Vec<conteudo::Atualizacao>, String> {
    conteudo::atualizacoes(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?).await.texto()
}

#[tauri::command]
async fn conteudo_atualizar_todos(instancia: String, tipo: String) -> Result<serde_json::Value, String> {
    let (feitos, falhas) = conteudo::atualizar_todos(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?).await.texto()?;
    let falhas: Vec<_> = falhas.into_iter().map(|(titulo, erro)| serde_json::json!({ "titulo": titulo, "erro": erro })).collect();
    Ok(serde_json::json!({ "feitos": feitos, "falhas": falhas }))
}

/// Checagem de malware nos mods da instância (assinatura do fractureiser + hash conhecido no Modrinth)
/// e dos rastros que ele deixa no sistema.
#[tauri::command]
async fn conteudo_verificar(instancia: String) -> Result<serde_json::Value, String> {
    let pasta = alvo(&instancia)?.pasta.join("mods");
    let mods = ligeirinho_core::verificacao::verificar_pasta(&net::cliente(), &pasta, "ligeirinho.jar").await.texto()?;
    let rastros: Vec<String> = ligeirinho_core::verificacao::rastros_no_sistema().iter().map(|p| p.display().to_string()).collect();
    Ok(serde_json::json!({ "mods": mods, "rastros": rastros }))
}

/// Arquivos arrastados para a janela (caminhos vindos do evento de drag-and-drop do Tauri).
#[tauri::command]
async fn conteudo_adicionar(instancia: String, tipo: String, caminhos: Vec<String>) -> Result<Vec<String>, String> {
    let caminhos: Vec<std::path::PathBuf> = caminhos.into_iter().map(Into::into).collect();
    conteudo::adicionar(&alvo(&instancia)?, ler_tipo(&tipo)?, &caminhos).await.texto()
}

#[tauri::command]
async fn conteudo_boost(instancia: String, ligar: bool) -> Result<Vec<String>, String> {
    conteudo::boost(&net::cliente(), &alvo(&instancia)?, ligar).await.texto()
}

/// O que a tela precisa saber do Boost desta instância: se existe, se está ligado e com quais mods.
#[tauri::command]
fn conteudo_boost_estado(instancia: String) -> Result<serde_json::Value, String> {
    let a = alvo(&instancia)?;
    let mods = conteudo::mods_do_boost(&a);
    // 1.8.9 com o Ligeirinho: o Boost não instala mods (o culling já vem no Ligeirinho), só ajusta o jogo e o Java.
    let aviso = (a.loader == "forge" && mods.is_empty()).then_some("O Ligeirinho já faz o culling de entidades e de baús; o Boost só ajusta o jogo e o Java.");
    Ok(serde_json::json!({ "disponivel": conteudo::boost_disponivel(&a), "ativo": conteudo::boost_ativo(&a), "mods": mods, "aviso": aviso }))
}

/// Abre a pasta do tipo no gerenciador de arquivos (cria se não existir).
#[tauri::command]
fn conteudo_abrir_pasta(instancia: String, tipo: String) -> Result<(), String> {
    let pasta = alvo(&instancia)?.pasta.join(ler_tipo(&tipo)?.pasta());
    abrir_pasta(&pasta)
}

// --- Instâncias e modpacks (Fase 5) -----------------------------------------

fn pastas() -> Result<Pastas, String> {
    Pastas::padrao().texto()
}

/// Erro de qualquer tipo vira texto para a tela.
trait Texto<T> {
    fn texto(self) -> Result<T, String>;
}

impl<T, E: std::fmt::Display> Texto<T> for Result<T, E> {
    fn texto(self) -> Result<T, String> {
        self.map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn instancias_listar() -> Result<Vec<Instancia>, String> {
    Ok(instancias::listar(&pastas()?))
}

#[tauri::command]
async fn instancias_versoes(loader: String) -> Result<Vec<String>, String> {
    instancias::versoes(&net::cliente(), &loader).await.texto()
}

#[tauri::command]
async fn instancias_criar(nome: String, versao: String, loader: String) -> Result<Instancia, String> {
    let disponiveis = instancias::versoes(&net::cliente(), &loader).await.texto()?;
    instancias::validar(&loader, &versao, &disponiveis).texto()?;
    instancias::criar(&pastas()?, &nome, &versao, &loader, None).texto()
}

/// Loader que a instância terá com o Ligeirinho (vanilla → fabric); `None` = sem versão do mod para ela.
#[tauri::command]
async fn ligeirinho_variante(versao: String, loader: String) -> Result<Option<String>, String> {
    client_mod::variante_para(&net::cliente(), &client_mod::url_manifesto(), client_mod::CANAL, &versao, &loader).await.texto()
}

/// Instala o Ligeirinho certo na instância: jar conferido, dependências do Modrinth e, se a
/// instância era vanilla e a variante é fabric, troca o loader (o Fabric Loader entra ao jogar).
#[tauri::command]
async fn instancias_instalar_ligeirinho(id: String) -> Result<Instancia, String> {
    instalar_ligeirinho_de(&id, &client_mod::url_manifesto()).await
}

/// Instala a variante do Ligeirinho do manifesto `url_manifesto` na instância `id`.
async fn instalar_ligeirinho_de(id: &str, url_manifesto: &str) -> Result<Instancia, String> {
    let p = pastas()?;
    let i = instancias::achar(&p, id).ok_or("Instância não encontrada.")?;
    let http = net::cliente();
    let pasta = p.instancia(&i.id);
    let v = client_mod::instalar_variante(&http, &p, url_manifesto, client_mod::CANAL, &i.versao, &i.loader, &pasta).await.texto()?;
    let mut i = i;
    if v.loader != i.loader {
        let fabric = instancias::versoes(&http, &v.loader).await.texto()?;
        if let Err(e) = instancias::validar(&v.loader, &i.versao, &fabric) {
            let _ = std::fs::remove_file(pasta.join("mods").join(client_mod::NOME_NA_INSTANCIA));
            return Err(e.to_string());
        }
        i = instancias::trocar_loader(&p, &i.id, &v.loader).texto()?;
    }
    let alvo = Alvo { pasta, loader: if v.loader == "fabric" { "fabric" } else { "forge" }, versao: i.versao.clone() };
    for d in &v.dependencias {
        conteudo::instalar(&http, &alvo, conteudo::Tipo::Mod, &d.modrinth)
            .await
            .map_err(|e| format!("O Ligeirinho foi instalado, mas faltou a dependência {}: {e}", d.id))?;
    }
    Ok(i)
}

// --- Modo tester ------------------------------------------------------------

use ligeirinho_core::tester;

/// Acesso guardado (sem rede). `None` = modo tester desligado.
#[tauri::command]
fn tester_estado() -> Result<Option<tester::Acesso>, String> {
    Ok(tester::acesso(&pastas()?))
}

/// Confere o acesso na API; se foi removido, desliga o modo tester e devolve `None`.
#[tauri::command]
async fn tester_eu() -> Result<Option<tester::Acesso>, String> {
    let p = pastas()?;
    match tester::eu(&net::cliente(), client_mod::api(), &p).await {
        Ok(a) => Ok(a),
        // Sem internet: segue com o que está guardado.
        Err(_) if tester::ativo(&p) => Ok(tester::acesso(&p)),
        Err(e) => Err(e.to_string()),
    }
}

use ligeirinho_core::conta;

/// Uma entrada na API por vez: trocar de conta no meio não deixa o token da anterior por último.
static ENTRANDO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn entrar_na_api(contas: &Contas) -> Result<Option<conta::Conta>, String> {
    let _vez = ENTRANDO.lock().await;
    let p = pastas()?;
    let Some(ativa) = contas.listar().await.texto()?.into_iter().find(|c| c.ativa) else {
        conta::sair(&p.raiz);
        return Ok(None);
    };
    conta::manter_so(&p.raiz, &ativa.id);
    let Some(sessao) = contas.sessao_para_jogar().await.texto()? else { return Ok(None) };
    conta::entrar(&net::cliente(), client_mod::api(), &p.raiz, &sessao).await.map(Some).texto()
}

/// Última conta da API conhecida (sem rede). `None` = ninguém entrou.
#[tauri::command]
fn conta_estado() -> Result<Option<conta::Conta>, String> {
    Ok(conta::atual(&pastas()?.raiz))
}

/// Confere a conta do Minecraft ativa na API e entra se ainda não entrou. Sem `forcar`, um
/// computador que saiu da lista continua fora: entrar de novo é escolha do jogador.
#[tauri::command]
async fn conta_entrar(forcar: bool, contas: State<'_, Arc<Contas>>) -> Result<Option<conta::Conta>, String> {
    if !forcar && let Some(ativa) = contas.listar().await.texto()?.into_iter().find(|c| c.ativa) {
        let _vez = ENTRANDO.lock().await;
        let p = pastas()?;
        conta::manter_so(&p.raiz, &ativa.id);
        if let Some(c) = conta::eu(&net::cliente(), client_mod::api(), &p.raiz).await.texto()? {
            return Ok(Some(c));
        }
    }
    entrar_na_api(&contas).await
}

/// Ativa uma key na conta ativa (com o Discord vinculado, se houver).
#[tauri::command]
async fn conta_ativar_key(key: String, contas: State<'_, Arc<Contas>>) -> Result<conta::Ativacao, String> {
    let p = pastas()?;
    let http = net::cliente();
    let discord = config::ler(&p, system::memoria_total_mb()).discord_vinculo.map(|v| v.id);
    if let Some(a) = conta::ativar(&http, client_mod::api(), &p.raiz, &key, discord.as_deref()).await.texto()? {
        return Ok(a);
    }
    // Sem token ou com ele vencido: entra de novo e repete uma vez.
    entrar_na_api(&contas).await?.ok_or("Entre com uma conta do Minecraft antes de ativar a key.")?;
    conta::ativar(&http, client_mod::api(), &p.raiz, &key, discord.as_deref())
        .await
        .texto()?
        .ok_or_else(|| "O servidor não confirmou a sua conta. Tente de novo daqui a pouco.".into())
}

#[tauri::command]
fn tester_sair() -> Result<(), String> {
    tester::sair(&pastas()?);
    Ok(())
}

#[tauri::command]
async fn tester_testes(contas: State<'_, Arc<Contas>>) -> Result<Vec<tester::Teste>, String> {
    let (http, p) = (net::cliente(), pastas()?);
    com_salvo(&contas, "testes", tester::testes(&http, client_mod::api(), &p)).await.map(|(l, _)| l)
}

fn ultima_jogada(p: &Pastas) -> Option<Instancia> {
    instancias::listar(p).into_iter().filter(|i| i.ultimo_jogo.is_some()).max_by(|a, b| a.ultimo_jogo.cmp(&b.ultimo_jogo))
}

fn log_do_launcher(jogo: &Jogo) -> String {
    jogo.log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n")
}

/// "Relatar um bug": no jogo, a versão e o log saem da última instância jogada; no launcher, do
/// log dele.
#[tauri::command]
async fn bug_relatar(jogo: State<'_, Arc<Jogo>>, bug: ligeirinho_core::suporte::Bug) -> Result<(), String> {
    let p = pastas()?;
    let usada = (bug.onde == "jogo").then(|| ultima_jogada(&p)).flatten();
    let ambiente = ligeirinho_core::suporte::Ambiente {
        versao_launcher: env!("CARGO_PKG_VERSION").into(),
        versao_minecraft: usada.as_ref().map(|i| i.versao.clone()),
        loader: usada.as_ref().map(|i| i.loader.clone()),
        so: system::descricao(),
    };
    let log = log_do_launcher(&jogo);
    ligeirinho_core::suporte::relatar_bug(&net::cliente(), client_mod::api(),&p, bug, ambiente, usada.map(|i| i.id), log).await.texto()
}

/// Manda as respostas do checklist. O log e a versão do jogo saem da instância escolhida ou, sem
/// uma, da última jogada.
#[tauri::command]
async fn tester_relatar(jogo: State<'_, Arc<Jogo>>, id: String, itens: Vec<tester::Resposta>, instancia: Option<String>, anexar_log: bool) -> Result<(), String> {
    let p = pastas()?;
    let usada = match instancia {
        Some(i) => instancias::achar(&p, &i),
        None => ultima_jogada(&p),
    };
    let envio = tester::Envio {
        teste: &id,
        anexar_log,
        log_launcher: log_do_launcher(&jogo),
        sistema: tester::Sistema {
            so: system::descricao(),
            versao_launcher: env!("CARGO_PKG_VERSION").into(),
            versao_minecraft: usada.as_ref().map(|i| i.versao.clone()),
            loader: usada.as_ref().map(|i| i.loader.clone()),
        },
        instancia: usada.map(|i| i.id),
    };
    tester::relatar(&net::cliente(), client_mod::api(), &p, envio, itens).await.texto()
}

#[tauri::command]
async fn tester_duvida(id: String, item: String, mensagem: String) -> Result<(), String> {
    tester::duvida(&net::cliente(), client_mod::api(), &pastas()?, &id, &item, &mensagem).await.texto()
}

/// Instala a versão de teste do mod (manifesto do teste, mesmo formato com `variantes`).
#[tauri::command]
async fn tester_instalar_mod(instancia: String, manifesto: String) -> Result<Instancia, String> {
    if !tester::ativo(&pastas()?) {
        return Err("O modo tester não está ativo.".into());
    }
    if !tester::manifesto_permitido(&manifesto, client_mod::api()) {
        return Err("O endereço da versão de teste não é seguro.".into());
    }
    let i = instalar_ligeirinho_de(&instancia, &manifesto).await?;
    if instancia == INSTANCIA_PVP {
        // O JOGAR do PvP Clássico confere o mod toda vez: precisa saber que este é o de teste.
        let (http, p) = (net::cliente(), pastas()?);
        let v = client_mod::instalar_variante(&http, &p, &manifesto, client_mod::CANAL, &i.versao, &i.loader, &p.instancia(&i.id)).await.texto()?;
        client_mod::fixar_teste(&p, &manifesto, &v).texto()?;
    }
    Ok(i)
}

/// Instâncias que estão com a versão de teste do manifesto.
#[tauri::command]
async fn tester_mod_instalado(manifesto: String) -> Result<Vec<String>, String> {
    if !tester::manifesto_permitido(&manifesto, client_mod::api()) {
        return Err("O endereço da versão de teste não é seguro.".into());
    }
    let p = pastas()?;
    let ids: Vec<String> = instancias::listar(&p).into_iter().map(|i| i.id).collect();
    client_mod::instancias_com(&net::cliente(), &p, &manifesto, client_mod::CANAL, &ids).await.texto()
}

/// Tira a versão de teste da instância e põe a oficial de volta.
#[tauri::command]
async fn tester_voltar_mod(instancia: String) -> Result<(), String> {
    if instancia == INSTANCIA_PVP {
        client_mod::soltar_teste(&pastas()?);
    }
    instalar_ligeirinho_de(&instancia, &client_mod::url_manifesto()).await.map(|_| ())
}

// --- Painel de admin --------------------------------------------------------

use ligeirinho_core::admin;

/// Roda um pedido do painel com a conexão e as pastas do launcher.
macro_rules! no_painel {
    ($metodo:ident($($arg:expr),*)) => {
        admin::Painel { http: &net::cliente(), api: client_mod::api(), pastas: &pastas()? }.$metodo($($arg),*).await.texto()
    };
}

/// Sessão guardada (sem rede). `None` = fora do painel.
#[tauri::command]
fn admin_estado() -> Result<Option<admin::Acesso>, String> {
    Ok(admin::acesso(&pastas()?))
}

/// Entra com a conta Minecraft logada ou, se ela não tiver acesso, com o vínculo do Discord.
#[tauri::command]
async fn admin_entrar() -> Result<admin::Acesso, String> {
    let p = pastas()?;
    // O token do vínculo é de produção: não vai para o servidor de teste.
    let vinculo = config::ler(&p, system::memoria_total_mb()).discord_vinculo.filter(|_| !client_mod::em_teste());
    let conta = ligeirinho_core::conta::token(&p.raiz);
    admin::entrar(&net::cliente(), client_mod::api(), &p, conta.as_deref(), vinculo.as_ref()).await.texto()
}

#[tauri::command]
async fn admin_sair() -> Result<(), String> {
    admin::sair(&net::cliente(), client_mod::api(), &pastas()?).await;
    Ok(())
}

#[tauri::command]
async fn admin_eu() -> Result<admin::Acesso, String> {
    no_painel!(eu())
}

#[tauri::command]
async fn admin_metricas(dias: u32) -> Result<admin::Metricas, String> {
    no_painel!(metricas(dias))
}

#[tauri::command]
async fn admin_membros(busca: String, so_testers: bool) -> Result<Vec<admin::Membro>, String> {
    no_painel!(membros(&busca, so_testers))
}

#[tauri::command]
async fn admin_convidar(discord_id: String, nota: String) -> Result<(), String> {
    no_painel!(convidar(&discord_id, &nota))
}

#[tauri::command]
async fn admin_keys(tipo: String) -> Result<Vec<admin::Key>, String> {
    no_painel!(keys(&tipo))
}

#[tauri::command]
async fn admin_criar_keys(pedido: admin::PedidoKeys) -> Result<Vec<admin::KeyNova>, String> {
    no_painel!(criar_keys(&pedido))
}

#[tauri::command]
async fn admin_contas(busca: String) -> Result<Vec<admin::ContaAdmin>, String> {
    no_painel!(contas(&busca))
}

#[tauri::command]
async fn admin_conta(uuid: String) -> Result<admin::FichaConta, String> {
    no_painel!(conta(&uuid))
}

#[tauri::command]
async fn admin_suspender_conta(uuid: String, motivo: String, ate: Option<String>) -> Result<(), String> {
    no_painel!(suspender_conta(&uuid, &motivo, ate.as_deref()))
}

#[tauri::command]
async fn admin_reativar_conta(uuid: String) -> Result<(), String> {
    no_painel!(reativar_conta(&uuid))
}

#[tauri::command]
async fn admin_remover_dispositivo(uuid: String, id: String) -> Result<(), String> {
    no_painel!(remover_dispositivo(&uuid, &id))
}

#[tauri::command]
async fn admin_cargos() -> Result<Vec<admin::CargoDiscord>, String> {
    no_painel!(cargos())
}

#[tauri::command]
async fn admin_cargos_discord() -> Result<admin::CargosDiscord, String> {
    no_painel!(cargos_discord())
}

#[tauri::command]
async fn admin_salvar_cargos_discord(cargos: admin::CargosDiscord) -> Result<(), String> {
    no_painel!(salvar_cargos_discord(&cargos))
}

#[tauri::command]
async fn admin_versao_minima() -> Result<admin::VersaoMinima, String> {
    no_painel!(versao_minima())
}

#[tauri::command]
async fn admin_salvar_versao_minima(minima: String, mensagem: String) -> Result<(), String> {
    no_painel!(salvar_versao_minima(&minima, &mensagem))
}

#[tauri::command]
async fn admin_revogar_key(id: String) -> Result<(), String> {
    no_painel!(revogar_key(&id))
}

#[tauri::command]
async fn admin_online() -> Result<admin::Online, String> {
    no_painel!(online())
}

#[tauri::command]
async fn admin_bugs(status: String) -> Result<Vec<admin::Bug>, String> {
    no_painel!(bugs(&status))
}

#[tauri::command]
async fn admin_mudar_bug(id: String, status: String) -> Result<(), String> {
    no_painel!(mudar_bug(&id, &status))
}

#[tauri::command]
async fn admin_bug_util(id: String) -> Result<(), String> {
    no_painel!(bug_util(&id))
}

#[tauri::command]
async fn admin_relato_util(teste: String, item: String, relato: String) -> Result<(), String> {
    no_painel!(relato_util(&teste, &item, &relato))
}

#[tauri::command]
async fn admin_testes() -> Result<Vec<admin::Teste>, String> {
    no_painel!(testes())
}

#[tauri::command]
async fn admin_teste(id: String) -> Result<admin::Teste, String> {
    no_painel!(teste(&id))
}

#[tauri::command]
async fn admin_aprovar_item(teste: String, item: String) -> Result<(), String> {
    no_painel!(aprovar_item(&teste, &item))
}

#[tauri::command]
async fn admin_reprovar_item(teste: String, item: String, motivo: String) -> Result<(), String> {
    no_painel!(reprovar_item(&teste, &item, &motivo))
}

#[tauri::command]
async fn admin_encerrar_teste(id: String) -> Result<(), String> {
    no_painel!(encerrar_teste(&id))
}

#[tauri::command]
async fn admin_publicar_teste(id: String, versao: String) -> Result<admin::Publicacao, String> {
    no_painel!(publicar_teste(&id, &versao))
}

#[tauri::command]
async fn admin_avisar_teste(id: String, forcar: bool) -> Result<admin::AvisoTeste, String> {
    no_painel!(avisar_teste(&id, forcar))
}

#[tauri::command]
async fn admin_fila(status: String) -> Result<Vec<admin::ItemFila>, String> {
    no_painel!(fila(&status))
}

#[tauri::command]
async fn admin_reenviar(id: String) -> Result<(), String> {
    no_painel!(reenviar(&id))
}

#[tauri::command]
async fn admin_aviso(mensagem: String) -> Result<(), String> {
    no_painel!(aviso(&mensagem))
}

// --- Servidores (E12) -------------------------------------------------------

use ligeirinho_core::servidores;

#[tauri::command]
fn servidores_listar() -> Result<Vec<servidores::Servidor>, String> {
    Ok(servidores::listar(&pastas()?.raiz))
}

/// Skin de outro jogador (amigos), para mostrar a cabeça.
#[tauri::command]
async fn skin_de(uuid: String) -> Option<String> {
    ligeirinho_core::skins::de(&net::cliente(), &uuid).await
}

/// Modelo (JSON) ou textura (data URL) de um cosmético, buscado pelo núcleo (o webview não recebe CORS).
#[tauri::command]
async fn cosmeticos_arquivo(cosmeticos: State<'_, Arc<Cosmeticos>>, url: String) -> Result<String, String> {
    cache_cosmeticos::arquivo(&pastas()?.raiz, &cosmeticos, &url).await.texto()
}

/// Skin (URL da Mojang) como data URL, para o boneco 3D.
#[tauri::command]
async fn skin_imagem(url: String) -> Option<String> {
    ligeirinho_core::skins::imagem(&net::cliente(), &url).await
}

#[tauri::command]
fn servidores_ultimo() -> Result<Option<servidores::Ultimo>, String> {
    Ok(servidores::ultimo(&pastas()?.raiz))
}

#[tauri::command]
async fn servidores_ping(endereco: String) -> Result<servidores::Status, String> {
    servidores::ping(&endereco).await.texto()
}

#[tauri::command]
fn servidores_adicionar(nome: String, endereco: String) -> Result<servidores::Servidor, String> {
    servidores::adicionar(&pastas()?.raiz, &nome, &endereco).texto()
}

#[tauri::command]
fn servidores_editar(endereco: String, nome: String, novo_endereco: String) -> Result<servidores::Servidor, String> {
    servidores::editar(&pastas()?.raiz, &endereco, &nome, &novo_endereco).texto()
}

#[tauri::command]
fn servidores_mover(endereco: String, delta: i32) -> Result<(), String> {
    servidores::mover(&pastas()?.raiz, &endereco, delta).texto()
}

/// Abre a instância já conectando no servidor (`host[:porta]`). Usado pela tela, pelos convites
/// e pelo Entrar na sessão de um amigo (o endereço vem da presença dele).
#[tauri::command]
fn servidores_entrar(app: AppHandle, jogo: State<'_, Arc<Jogo>>, contas: State<'_, Arc<Contas>>, client: State<'_, Arc<ClientMod>>, instancia_id: String, endereco: String) -> Result<(), String> {
    jogar(app, jogo, contas, client, instancia_id, Some(endereco))
}

#[tauri::command]
fn servidores_remover(endereco: String) -> Result<(), String> {
    servidores::remover(&pastas()?.raiz, &endereco).texto()
}

/// Instâncias de outros launchers neste computador (Prism, MultiMC, CurseForge, oficial).
#[tauri::command]
async fn importar_procurar() -> Vec<ligeirinho_core::importar::Encontrada> {
    tauri::async_runtime::spawn_blocking(ligeirinho_core::importar::procurar).await.unwrap_or_default()
}

/// Importa a instância achada em `pasta` (de novo procurada aqui: o caminho não vem livre do webview).
#[tauri::command]
async fn importar_instancia(pasta: String) -> Result<Instancia, String> {
    let achada = tauri::async_runtime::spawn_blocking(ligeirinho_core::importar::procurar)
        .await
        .texto()?
        .into_iter()
        .find(|e| e.pasta.to_string_lossy() == pasta)
        .ok_or("Essa instância não está mais lá.")?;
    if achada.motivo.is_none() {
        let disponiveis = instancias::versoes(&net::cliente(), &achada.loader).await.texto()?;
        instancias::validar(&achada.loader, &achada.versao, &disponiveis).texto()?;
    }
    let p = pastas()?;
    tauri::async_runtime::spawn_blocking(move || ligeirinho_core::importar::importar(&p, &achada)).await.texto()?.texto()
}

#[tauri::command]
fn instancias_renomear(id: String, nome: String) -> Result<Instancia, String> {
    instancias::renomear(&pastas()?, &id, &nome).texto()
}

#[tauri::command]
async fn instancias_duplicar(id: String) -> Result<Instancia, String> {
    tauri::async_runtime::spawn_blocking(move || instancias::duplicar(&pastas()?, &id).texto())
        .await
        .texto()?
}

#[tauri::command]
fn instancias_remover(jogo: State<'_, Arc<Jogo>>, id: String) -> Result<(), String> {
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de apagar uma instância.".into());
    }
    instancias::remover(&pastas()?, &id).texto()
}

/// `icone`: `bloco:<nome>` ou `imagem` (com `imagem` = PNG em data URL).
#[tauri::command]
fn instancias_icone(id: String, icone: String, imagem: Option<String>) -> Result<Instancia, String> {
    instancias::definir_icone(&pastas()?, &id, &icone, imagem.as_deref()).texto()
}

/// Perfil de desempenho só desta instância; sem `perfil`, ela segue as Configurações.
#[tauri::command]
fn instancias_perfil(id: String, perfil: Option<String>) -> Result<Instancia, String> {
    instancias::definir_perfil(&pastas()?, &id, perfil.as_deref()).texto()
}

#[tauri::command]
fn instancias_abrir_pasta(id: String) -> Result<(), String> {
    let i = instancias::achar(&pastas()?, &id).ok_or("Instância não encontrada.")?;
    let pasta = pastas()?.instancia(&i.id);
    abrir_pasta(&pasta)
}

#[derive(Clone, Serialize)]
struct ProgressoModpack {
    feitos: usize,
    total: usize,
}

fn progresso_modpack(app: &AppHandle) -> ligeirinho_core::download::AoProgredir {
    let app = app.clone();
    Arc::new(move |p| {
        let _ = app.emit("modpack-progresso", ProgressoModpack { feitos: p.feitos, total: p.total });
    })
}

#[tauri::command]
async fn modpack_buscar(termo: String, ordem: String, offset: u32, quantidade: Option<u32>) -> Result<Pagina, String> {
    modpack::buscar(&net::cliente(), &termo, &ordem, offset, quantidade.unwrap_or(25)).await.texto()
}

#[tauri::command]
async fn modpack_instalar(app: AppHandle, projeto: String) -> Result<Instancia, String> {
    modpack::instalar(&net::cliente(), &pastas()?, &projeto, Some(progresso_modpack(&app))).await.texto()
}

/// `.mrpack` arrastado para a janela.
#[tauri::command]
async fn modpack_importar(app: AppHandle, caminho: String) -> Result<Instancia, String> {
    if !caminho.to_lowercase().ends_with(".mrpack") {
        return Err("Só arquivos .mrpack podem ser importados aqui.".into());
    }
    modpack::importar(&net::cliente(), &pastas()?, std::path::Path::new(&caminho), None, Some(progresso_modpack(&app))).await.texto()
}

/// Janela do sistema para escolher um `.mrpack` (alternativa a arrastar). `None` = cancelou.
/// O diálogo é aberto pelo núcleo: o webview continua sem permissão de plugins.
#[tauri::command]
async fn modpack_escolher(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Escolha o modpack (.mrpack)")
        .add_filter("Modpack do Modrinth", &["mrpack"])
        .pick_file(move |arq| drop(tx.send(arq)));
    let arq = rx.await.ok().flatten()?;
    arq.into_path().ok().map(|p| p.display().to_string())
}

/// Salva em Downloads e abre a pasta com o arquivo.
#[tauri::command]
async fn modpack_exportar(id: String) -> Result<String, String> {
    let destino = dirs::download_dir().or_else(dirs::home_dir).ok_or("Não achei a pasta Downloads.")?;
    let arq = modpack::exportar(&net::cliente(), &pastas()?, &id, &destino).await.texto()?;
    let _ = open::that_detached(&destino);
    Ok(arq.display().to_string())
}

/// Verificar e reparar: confere e baixa de novo o que estiver estragado (com o jogo fechado).
#[tauri::command]
async fn instancias_reparar(app: AppHandle, jogo: State<'_, Arc<Jogo>>, id: String) -> Result<iniciar::Reparo, String> {
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de reparar.".into());
    }
    let (loader, versao, pasta) = instancia(&id).ok_or("instância desconhecida")?;
    let http = net::cliente();
    let pastas = pastas()?;
    let progresso = avisar_progresso(&app, "reparo-progresso");
    let id_versao = loaders::garantir(&http, &pastas, loader.fixado(versao_loader(&pasta)), &versao).await.texto()?;
    iniciar::reparar(&http, &pastas, &id_versao, progresso).await.texto()
}

/// Tira do cache de downloads o que nenhuma instância usa mais. Devolve os bytes liberados.
#[tauri::command]
async fn cache_limpar() -> Result<u64, String> {
    let p = pastas()?;
    tauri::async_runtime::spawn_blocking(move || ligeirinho_core::download::limpar_cache(&p.raiz)).await.texto()
}

#[tauri::command]
fn logs_listar(instancia: String) -> Result<Vec<logs::ArquivoLog>, String> {
    let (_, _, pasta) = self::instancia(&instancia).ok_or("instância desconhecida")?;
    Ok(logs::listar(&pastas()?, &pasta))
}

#[tauri::command]
async fn logs_ler(instancia: String, arquivo: String) -> Result<String, String> {
    let (_, _, pasta) = self::instancia(&instancia).ok_or("instância desconhecida")?;
    bloqueante(move |p| logs::ler(&p, &pasta, &arquivo)).await
}

/// Só quando o jogador pede, depois de confirmar na tela: publica no mclo.gs.
#[tauri::command]
async fn logs_publicar(texto: String) -> Result<String, String> {
    logs::publicar(&net::cliente(), &texto).await.texto()
}

#[tauri::command]
fn instancias_atalho(id: String) -> Result<String, String> {
    let pastas = pastas()?;
    bandeja::criar_atalho(&pastas, &id).map(|p| p.display().to_string())
}

/// Joga a instância pedida (atalho, bandeja) ou a última jogada, avisando a tela.
fn jogar_de_fora(app: &AppHandle, id: Option<String>) {
    let Ok(pastas) = Pastas::padrao() else { return };
    let Some(id) = id.or_else(|| bandeja::ultima_instancia(&pastas)) else { return };
    let (jogo, contas, client) =
        (app.state::<Arc<Jogo>>().inner().clone(), app.state::<Arc<Contas>>().inner().clone(), app.state::<Arc<ClientMod>>().inner().clone());
    // A tela acompanha o progresso pelo evento; ela já sabe qual instância é.
    let _ = app.emit("jogo-externo", id.clone());
    if let Err(e) = comecar(app.clone(), jogo, contas, client, &id, None) {
        let _ = app.emit("jogo-estado", EstadoJogo::Falhou { mensagem: e });
    }
}

/// Id deste computador, também passado ao mod (`-Dligeirinho.dispositivo`).
static DISPOSITIVO: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// "Ligeirinho Client 1.0.3" ou, em versão de teste, "Ligeirinho Client 1.0.3 · Teste 6".
fn titulo_janela() -> String {
    let versao = env!("CARGO_PKG_VERSION");
    match versao.split_once("-tester.") {
        Some((base, n)) => format!("Ligeirinho Client {base} · Teste {n}"),
        None => format!("Ligeirinho Client {versao}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // O launcher quase não faz nada em paralelo: 2 threads de trabalho no lugar de uma por
    // núcleo (cada uma reserva memória própria). Hash e disco vão para o pool de bloqueio.
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("ligeirinho-rt")
        .enable_all()
        .build()
        .expect("runtime do tokio");
    tauri::async_runtime::set(Box::leak(Box::new(rt)).handle().clone());
    let jogo = Arc::new(Jogo::default());
    let pastas = Pastas::padrao().expect("pasta de dados do sistema");
    ligeirinho_core::download::usar_cache(&pastas.raiz);
    // Antes de qualquer pedido: decide com qual API o launcher fala até fechar.
    let mut cfg = config::ler(&pastas, system::memoria_total_mb());
    if let Some(url) = cfg.servidor_teste.take()
        && !tauri::async_runtime::block_on(client_mod::usar_servidor_teste(&net::cliente(), &pastas, &url))
    {
        // Não é mais admin: desliga sozinho e volta à API normal.
        if let Err(e) = config::gravar(&pastas, &cfg) {
            eprintln!("[servidor de teste] não deu para desligar: {e}");
        }
    }
    // Este computador para a API (até 2 por conta, um ativo por vez; decisão 0024).
    let este = ligeirinho_core::dispositivo::deste(&pastas.raiz);
    let _ = DISPOSITIVO.set(este.id.clone());
    let sessao_api = Arc::new(ligeirinho_core::dispositivo::SessaoApi::new(este));
    let contas = Arc::new(Contas::new(pastas, net::cliente()));
    let cosmeticos = Arc::new(Cosmeticos::new(client_mod::api(), net::cliente()).com_sessao(sessao_api.clone()));
    let client = Arc::new(ClientMod::default());
    let api_amigos = Arc::new(ApiAmigos(Cosmeticos::new(client_mod::api(), net::cliente()).com_sessao(sessao_api)));
    let convites = Arc::new(Convites::default());
    let sala = Arc::new(salas::SalaAtual::default());
    // O título vai na config: vale também para a janela recriada ao voltar da bandeja.
    let mut contexto = tauri::generate_context!();
    for j in &mut contexto.config_mut().app.windows {
        j.title = titulo_janela();
    }
    tauri::Builder::default()
        // Precisa vir primeiro: um segundo launcher (atalho com --jogar) entrega os argumentos
        // para o que já está aberto e fecha.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            bandeja::mostrar(app);
            if let Some(id) = bandeja::instancia_dos_argumentos(&args) {
                jogar_de_fora(app, Some(id));
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(jogo.clone())
        .manage(client.clone())
        .manage(api_amigos.clone())
        .manage(contas.clone())
        .manage(cosmeticos)
        .manage(convites.clone())
        .manage(sala.clone())
        .setup(move |app| {
            // Versão mínima: a cada 426 da API e uma vez depois de a tela montar, sem atrasar a abertura.
            let recusado = app.handle().clone();
            versao::ao_recusar(move || conferir_minima(&recusado, true));
            if client_mod::api().starts_with("https://") {
                depois(app.handle(), 3000, |app| conferir_minima(&app, false));
            }
            iniciar_presenca(jogo.clone(), contas.clone(), api_amigos.clone());
            iniciar_convites(app.handle().clone(), jogo.clone(), contas.clone(), api_amigos.clone(), convites.clone());
            if let Err(e) = bandeja::criar(
                app.handle(),
                jogar_de_fora,
                |app| {
                    if let Some(tx) = app.state::<Arc<Jogo>>().fechar.lock().unwrap().take() {
                        let _ = tx.send(());
                    }
                },
                |app| {
                    let jogo = app.state::<Arc<Jogo>>();
                    if jogo.fechar.lock().unwrap().is_some() {
                        jogo.sair_depois.store(true, std::sync::atomic::Ordering::Relaxed);
                        bandeja::guardar(app);
                        if let Some(t) = app.tray_by_id("principal") {
                            let _ = t.set_visible(false);
                        }
                    } else {
                        app.exit(0);
                    }
                },
            ) {
                // Sem bandeja (ambiente sem suporte): fechar a janela fecha o launcher.
                eprintln!("[bandeja] não deu para criar: {e}");
            }
            // Aberto por um atalho: `--jogar <id>`. Espera a tela montar para ver o progresso.
            let args: Vec<String> = std::env::args().collect();
            if let Some(id) = bandeja::instancia_dos_argumentos(&args) {
                depois(app.handle(), 1500, move |app| jogar_de_fora(&app, Some(id)));
            }
            // Baixa ou confere o Ligeirinho Client logo ao abrir, em segundo plano.
            if !usa_mod_local() {
                let handle = app.handle().clone();
                let c = client.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = garantir_client(&handle, &c).await;
                });
            }
            // Só em desenvolvimento: LIGEIRINHO_AUTOJOGAR=pvp-classico inicia o jogo sozinho (teste sem clicar).
            #[cfg(debug_assertions)]
            if let Ok(id) = std::env::var("LIGEIRINHO_AUTOJOGAR") {
                depois(app.handle(), 4000, move |app| {
                    if let Err(e) = comecar(app, jogo, contas, client, &id, None) {
                        eprintln!("autojogar: {e}");
                    }
                });
            }
            #[cfg(not(debug_assertions))]
            let _ = (jogo, contas);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info_app,
            abrir_discord,
            login_link_abrir,
            discord_vincular,
            discord_cancelar,
            discord_desvincular,
            client_estado,
            client_verificar,
            ligeirinho_variante,
            instancias_instalar_ligeirinho,
            atualizacao_verificar,
            atualizacao_instalar,
            versao_minima,
            config_ler,
            config_gravar,
            sem_conexao_estado,
            servidor_teste_ler,
            servidor_teste_gravar,
            amigos_listar,
            amigos_pedir,
            amigos_responder,
            amigos_remover,
            backup_mundos,
            backup_listar,
            backup_criar,
            backup_restaurar,
            backup_apagar,
            backup_abrir_pasta,
            jogar,
            fechar_jogo,
            jogo_agora,
            listar_contas,
            protecao_contas,
            entrar_navegador,
            entrar_codigo,
            cancelar_login,
            ativar_conta,
            remover_conta,
            cosmeticos_catalogo,
            cosmeticos_arquivo,
            cosmeticos_salvos,
            cosmeticos_conferir,
            cosmeticos_guardar_miniatura,
            cosmeticos_eu,
            cosmeticos_equipar,
            conteudo_listar,
            conteudo_buscar,
            conteudo_projeto,
            conteudo_abrir_link,
            conteudo_instalar,
            conteudo_alternar,
            conteudo_remover,
            conteudo_adicionar,
            conteudo_atualizacoes,
            conteudo_atualizar_todos,
            conteudo_verificar,
            conteudo_boost,
            conteudo_boost_estado,
            conteudo_abrir_pasta,
            instancias_listar,
            instancias_versoes,
            instancias_criar,
            instancias_renomear,
            instancias_duplicar,
            instancias_remover,
            instancias_abrir_pasta,
            instancias_icone,
            instancias_perfil,
            instancias_jvm,
            instancias_jvm_gravar,
            java_detectar,
            java_inspecionar,
            instancias_atalho,
            instancias_reparar,
            logs_listar,
            gpu_detectada,
            skin_trocar,
            skin_usar,
            skin_historico,
            skin_guardada,
            skin_importar,
            skin_sincronizar,
            skin_imagem,
            skin_resetar,
            sessao_api_estado,
            sessao_api_usar_aqui,
            dispositivos_listar,
            dispositivos_desconectar,
            premium_meu,
            premium_ativar,
            privacidade_meus_dados,
            privacidade_apagar,
            crash_enviar,
            crash_fechar,
            crash_pagina_mod,
            cache_limpar,
            logs_ler,
            logs_publicar,
            modpack_buscar,
            modpack_instalar,
            modpack_importar,
            modpack_escolher,
            importar_procurar,
            servidores_listar,
            servidores_ping,
            servidores_ultimo,
            skin_de,
            backup_mundos_todos,
            servidores_adicionar,
            servidores_remover,
            servidores_editar,
            servidores_mover,
            servidores_entrar,
            importar_instancia,
            modpack_exportar,
            convites_listar,
            convites_enviar,
            convites_responder,
            sessao_amigo_procurar,
            tester_estado,
            tester_eu,
            conta_estado,
            conta_entrar,
            conta_ativar_key,
            tester_sair,
            tester_testes,
            tester_relatar,
            tester_duvida,
            bug_relatar,
            tester_instalar_mod,
            tester_mod_instalado,
            tester_voltar_mod,
            admin_estado,
            admin_entrar,
            admin_sair,
            admin_eu,
            admin_metricas,
            admin_membros,
            admin_convidar,
            admin_keys,
            admin_criar_keys,
            admin_contas,
            admin_conta,
            admin_suspender_conta,
            admin_reativar_conta,
            admin_remover_dispositivo,
            admin_cargos,
            admin_cargos_discord,
            admin_salvar_cargos_discord,
            admin_versao_minima,
            admin_salvar_versao_minima,
            admin_aprovar_item,
            admin_reprovar_item,
            admin_revogar_key,
            admin_online,
            admin_bugs,
            admin_mudar_bug,
            admin_bug_util,
            admin_relato_util,
            admin_testes,
            admin_teste,
            admin_encerrar_teste,
            admin_publicar_teste,
            admin_avisar_teste,
            admin_fila,
            admin_reenviar,
            admin_aviso,
            salas::sala_estado,
            salas::sala_abrir,
            salas::sala_olhar,
            salas::sala_entrar,
            salas::sala_sair,
            salas::sala_porta,
            salas::sala_expulsar,
            salas::sala_jogar,
            salas::sala_convidar
        ])
        .build(contexto)
        .expect("erro ao iniciar o Ligeirinho Launcher")
        .run(|app, ev| match ev {
            // A janela foi destruída (bandeja ou "esconder ao jogar"): o launcher continua.
            // Só "Sair" (exit com código) encerra de verdade.
            tauri::RunEvent::ExitRequested { code: None, api, .. } => {
                let jogando = app.state::<Arc<Jogo>>().fechar.lock().unwrap().is_some();
                if bandeja::existe() || jogando {
                    api.prevent_exit();
                }
            }
            tauri::RunEvent::Exit => {
                // Fecha a sala (avisa a API; os convidados veem a sala fechada na hora).
                let sala = app.state::<Arc<salas::SalaAtual>>().inner().clone();
                tauri::async_runtime::block_on(async move {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), sala.fechar()).await;
                });
                bandeja::podar_cache_webview(app)
            }
            _ => {}
        });
}
