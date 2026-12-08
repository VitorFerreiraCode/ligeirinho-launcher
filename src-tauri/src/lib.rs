// Ligeirinho Launcher — GPL-3.0-only
// Camada Tauri fina: a lógica fica em `ligeirinho-core`, e o webview só fala com ela por comandos e eventos.

use std::sync::{Arc, Mutex};

use ligeirinho_core::contas::{CodigoDispositivo, Conta, Contas};
use ligeirinho_core::conteudo::{self, Alvo, Instalado, Pagina};
use ligeirinho_core::instancias::{self, Instancia};
use ligeirinho_core::modpack;
use ligeirinho_core::cosmeticos::{self, Catalogo, Cosmeticos, Equipados, Eu, Tipo};
use ligeirinho_core::iniciar::{self, Etapa, Opcoes};
use ligeirinho_core::loaders::{self, Loader};
use ligeirinho_core::log4j::Conversor;
use ligeirinho_core::paths::{self, Pastas};
use ligeirinho_core::sessao::Sessao;
use ligeirinho_core::{net, system};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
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
    let pasta = paths::pasta_dados().map_err(|e| e.to_string())?;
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

/// Loader, versão e id (= pasta) de uma instância, pronta ou criada pelo jogador.
fn instancia(id: &str) -> Option<(Loader, String, String)> {
    let pastas = Pastas::padrao().ok()?;
    let i = instancias::achar(&pastas, id)?;
    let loader = match i.loader.as_str() {
        "fabric" => Loader::Fabric,
        "forge" => Loader::Forge,
        _ => Loader::Vanilla,
    };
    Some((loader, i.versao, i.id))
}

/// Sessão da conta ativa, com o token renovado se preciso. Em debug, sem conta, cai na sessão
/// offline de desenvolvimento (enquanto a Mojang não libera o login).
async fn sessao_atual(contas: &Contas) -> Result<Sessao, String> {
    if let Some(s) = contas.sessao_para_jogar().await.map_err(|e| e.to_string())? {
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
fn jogar(app: AppHandle, jogo: State<'_, Arc<Jogo>>, contas: State<'_, Arc<Contas>>, id: String) -> Result<(), String> {
    comecar(app, jogo.inner().clone(), contas.inner().clone(), &id)
}

fn comecar(app: AppHandle, jogo: Arc<Jogo>, contas: Arc<Contas>, id: &str) -> Result<(), String> {
    let (loader, versao, pasta) = instancia(id).ok_or("instância desconhecida")?;
    let (tx, rx) = oneshot::channel();
    {
        let mut atual = jogo.fechar.lock().unwrap();
        if atual.is_some() {
            return Err("O jogo já está aberto.".into());
        }
        *atual = Some(tx);
    }
    tauri::async_runtime::spawn(async move {
        let estado = |e: EstadoJogo| {
            let _ = app.emit("jogo-estado", e);
        };
        estado(EstadoJogo::Preparando);
        let resultado = match sessao_atual(&contas).await {
            Ok(sessao) => rodar(&app, loader, &versao, &pasta, &sessao, rx).await,
            Err(e) => Err(e),
        };
        jogo.fechar.lock().unwrap().take();
        match resultado {
            Ok(codigo) => estado(EstadoJogo::Fechado { codigo }),
            Err(mensagem) => estado(EstadoJogo::Falhou { mensagem }),
        }
    });
    Ok(())
}

async fn rodar(app: &AppHandle, loader: Loader, versao: &str, pasta: &str, sessao: &Sessao, fechar: oneshot::Receiver<()>) -> Result<Option<i32>, String> {
    let http = net::cliente();
    let pastas = Pastas::padrao().map_err(|e| e.to_string())?;
    let emissor = app.clone();
    let progresso = Arc::new(move |e: Etapa| {
        let (etapa, feitos, total) = match e {
            Etapa::Versao => ("versao", 0, 0),
            Etapa::Bibliotecas(p) => ("bibliotecas", p.feitos, p.total),
            Etapa::Assets(p) => ("assets", p.feitos, p.total),
            Etapa::Java(p) => ("java", p.feitos, p.total),
            Etapa::Iniciando => ("iniciando", 0, 0),
        };
        let _ = emissor.emit("jogo-progresso", Progresso { etapa, feitos, total });
    });
    progresso(Etapa::Versao);
    let id = loaders::garantir(&http, &pastas, loader, versao).await.map_err(|e| e.to_string())?;
    let preparada = iniciar::preparar(&http, &pastas, &id, progresso.clone()).await.map_err(|e| e.to_string())?;
    progresso(Etapa::Iniciando);

    // Memória pelo tamanho do modpack (mais mods, mais memória), sem passar da metade da RAM.
    let total = system::memoria_total_mb();
    let instancia = alvo(pasta).ok();
    let memoria = conteudo::memoria_recomendada(total, instancia.as_ref().map(conteudo::quantos_mods_ligados).unwrap_or(0));
    let mut jvm_extra = Vec::new();
    // Boost ligado: G1 ajustado para cliente (menos travadinhas de coleta de lixo).
    if let Some(a) = &instancia
        && conteudo::boost_ativo(a)
    {
        jvm_extra.extend(conteudo::JVM_BOOST.iter().map(|f| f.to_string()));
        // Memória inicial = máxima: o Java não perde tempo crescendo a memória durante o jogo.
        // Só em PC com 8 GB ou mais: com pouca RAM, separar tudo de uma vez tira memória do sistema.
        if total >= 8192 {
            jvm_extra.push(format!("-Xms{memoria}M"));
        }
    }
    #[cfg(debug_assertions)]
    if pasta == "pvp-classico" {
        let _ = app.emit("jogo-log", dev_local::instalar_mod(&pastas.instancia(pasta)));
        jvm_extra.push(format!("-Dligeirinho.api={}", dev_local::API));
        if sessao.tipo != "msa" {
            jvm_extra.push("-Dligeirinho.loginDev=true".into());
        }
    }
    let op = Opcoes { memoria_mb: memoria, pasta_jogo: pastas.instancia(pasta), largura: Some(1280), altura: Some(720), jvm_extra };
    let conversor = Arc::new(Mutex::new(Conversor::default()));
    let emissor = app.clone();
    let mut filho = iniciar::iniciar(
        &preparada,
        &pastas,
        sessao,
        &op,
        Arc::new(move |l| {
            for linha in conversor.lock().unwrap().linha(&l) {
                let _ = emissor.emit("jogo-log", linha);
            }
        }),
    )
    .map_err(|e| e.to_string())?;
    let _ = app.emit("jogo-estado", EstadoJogo::Rodando);
    tokio::select! {
        status = filho.wait() => Ok(status.map_err(|e| e.to_string())?.code()),
        _ = fechar => {
            let _ = filho.kill().await;
            Ok(None)
        }
    }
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
    contas.listar().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn protecao_contas(contas: State<'_, Arc<Contas>>) -> Result<&'static str, String> {
    Ok(contas.protecao().await)
}

/// Abre o navegador do sistema. Só pelo núcleo: o webview não ganha um "abrir qualquer link".
fn abrir_no_navegador(url: &str) {
    if let Err(e) = open::that_detached(url) {
        eprintln!("[contas] não abriu o navegador: {e}");
    }
}

#[tauri::command]
async fn entrar_navegador(contas: State<'_, Arc<Contas>>) -> Result<Conta, String> {
    contas.entrar_navegador(&abrir_no_navegador).await.map_err(|e| e.to_string())
}

/// Login por código: o código vai para a tela pelo evento `login-codigo` e a página da
/// Microsoft abre sozinha no navegador.
#[tauri::command]
async fn entrar_codigo(app: AppHandle, contas: State<'_, Arc<Contas>>) -> Result<Conta, String> {
    let ao_receber = move |c: &CodigoDispositivo| {
        let _ = app.emit("login-codigo", c.clone());
        abrir_no_navegador(&c.verification_uri);
    };
    contas.entrar_codigo(&ao_receber).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn cancelar_login(contas: State<'_, Arc<Contas>>) -> Result<(), String> {
    contas.cancelar_login().await;
    Ok(())
}

#[tauri::command]
async fn ativar_conta(contas: State<'_, Arc<Contas>>, id: String) -> Result<(), String> {
    contas.ativar(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn remover_conta(contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<Cosmeticos>>, id: String) -> Result<(), String> {
    contas.remover(&id).await.map_err(|e| e.to_string())?;
    cosmeticos.sair().await;
    Ok(())
}

// --- Cosméticos (Fase 5) ------------------------------------------------

/// Catálogo público, com `modelo` e `textura` como URLs da API (o webview busca direto).
#[tauri::command]
async fn cosmeticos_catalogo(cosmeticos: State<'_, Arc<Cosmeticos>>) -> Result<Catalogo, String> {
    cosmeticos.catalogo().await.map_err(|e| e.to_string())
}

/// Itens e equipados da conta ativa (em debug, sem conta, da conta de desenvolvimento).
#[tauri::command]
async fn cosmeticos_eu(contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<Cosmeticos>>) -> Result<Eu, String> {
    cosmeticos.eu(&contas).await.map_err(|e| e.to_string())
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
    cosmeticos.equipar(&contas, tipo, id.as_deref()).await.map_err(|e| e.to_string())
}

// --- Mods e conteúdo (Fase 5) -------------------------------------------

fn alvo(id: &str) -> Result<Alvo, String> {
    let (loader, versao, pasta) = instancia(id).ok_or("Instância não encontrada.")?;
    let pastas = Pastas::padrao().map_err(|e| e.to_string())?;
    let loader = match loader {
        Loader::Fabric => "fabric",
        Loader::Forge => "forge",
        Loader::Vanilla => "vanilla",
    };
    Ok(Alvo { pasta: pastas.instancia(&pasta), loader, versao })
}

fn ler_tipo(t: &str) -> Result<conteudo::Tipo, String> {
    conteudo::Tipo::de_texto(t).ok_or_else(|| "Tipo de conteúdo desconhecido.".into())
}

#[tauri::command]
fn conteudo_listar(instancia: String, tipo: String) -> Result<Vec<Instalado>, String> {
    conteudo::listar(&alvo(&instancia)?, ler_tipo(&tipo)?).map_err(|e| e.to_string())
}

#[tauri::command]
async fn conteudo_buscar(instancia: String, tipo: String, termo: String, ordem: String, offset: u32) -> Result<Pagina, String> {
    conteudo::buscar(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?, &termo, &ordem, offset).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn conteudo_instalar(instancia: String, tipo: String, projeto: String) -> Result<Vec<String>, String> {
    conteudo::instalar(&net::cliente(), &alvo(&instancia)?, ler_tipo(&tipo)?, &projeto).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn conteudo_alternar(instancia: String, tipo: String, arquivo: String, ativo: bool) -> Result<String, String> {
    conteudo::alternar(&alvo(&instancia)?, ler_tipo(&tipo)?, &arquivo, ativo).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn conteudo_remover(instancia: String, tipo: String, arquivo: String) -> Result<(), String> {
    conteudo::remover(&alvo(&instancia)?, ler_tipo(&tipo)?, &arquivo).await.map_err(|e| e.to_string())
}

/// Arquivos arrastados para a janela (caminhos vindos do evento de drag-and-drop do Tauri).
#[tauri::command]
async fn conteudo_adicionar(instancia: String, tipo: String, caminhos: Vec<String>) -> Result<Vec<String>, String> {
    let caminhos: Vec<std::path::PathBuf> = caminhos.into_iter().map(Into::into).collect();
    conteudo::adicionar(&alvo(&instancia)?, ler_tipo(&tipo)?, &caminhos).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn conteudo_boost(instancia: String, ligar: bool) -> Result<Vec<String>, String> {
    conteudo::boost(&net::cliente(), &alvo(&instancia)?, ligar).await.map_err(|e| e.to_string())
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
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    open::that_detached(&pasta).map_err(|e| e.to_string())
}

// --- Instâncias e modpacks (Fase 5) -----------------------------------------

fn pastas() -> Result<Pastas, String> {
    Pastas::padrao().map_err(|e| e.to_string())
}

#[tauri::command]
fn instancias_listar() -> Result<Vec<Instancia>, String> {
    Ok(instancias::listar(&pastas()?))
}

#[tauri::command]
async fn instancias_versoes(loader: String) -> Result<Vec<String>, String> {
    instancias::versoes(&net::cliente(), &loader).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn instancias_criar(nome: String, versao: String, loader: String) -> Result<Instancia, String> {
    let disponiveis = instancias::versoes(&net::cliente(), &loader).await.map_err(|e| e.to_string())?;
    instancias::validar(&loader, &versao, &disponiveis).map_err(|e| e.to_string())?;
    instancias::criar(&pastas()?, &nome, &versao, &loader, None).map_err(|e| e.to_string())
}

#[tauri::command]
fn instancias_renomear(id: String, nome: String) -> Result<Instancia, String> {
    instancias::renomear(&pastas()?, &id, &nome).map_err(|e| e.to_string())
}

#[tauri::command]
async fn instancias_duplicar(id: String) -> Result<Instancia, String> {
    tauri::async_runtime::spawn_blocking(move || instancias::duplicar(&pastas()?, &id).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn instancias_remover(jogo: State<'_, Arc<Jogo>>, id: String) -> Result<(), String> {
    if jogo.fechar.lock().unwrap().is_some() {
        return Err("Feche o jogo antes de apagar uma instância.".into());
    }
    instancias::remover(&pastas()?, &id).map_err(|e| e.to_string())
}

/// `icone`: `bloco:<nome>` ou `imagem` (com `imagem` = PNG em data URL).
#[tauri::command]
fn instancias_icone(id: String, icone: String, imagem: Option<String>) -> Result<Instancia, String> {
    instancias::definir_icone(&pastas()?, &id, &icone, imagem.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn instancias_abrir_pasta(id: String) -> Result<(), String> {
    let i = instancias::achar(&pastas()?, &id).ok_or("Instância não encontrada.")?;
    let pasta = pastas()?.instancia(&i.id);
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    open::that_detached(&pasta).map_err(|e| e.to_string())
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
async fn modpack_buscar(termo: String, ordem: String, offset: u32) -> Result<Pagina, String> {
    modpack::buscar(&net::cliente(), &termo, &ordem, offset).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn modpack_instalar(app: AppHandle, projeto: String) -> Result<Instancia, String> {
    modpack::instalar(&net::cliente(), &pastas()?, &projeto, Some(progresso_modpack(&app))).await.map_err(|e| e.to_string())
}

/// `.mrpack` arrastado para a janela.
#[tauri::command]
async fn modpack_importar(app: AppHandle, caminho: String) -> Result<Instancia, String> {
    if !caminho.to_lowercase().ends_with(".mrpack") {
        return Err("Só arquivos .mrpack podem ser importados aqui.".into());
    }
    modpack::importar(&net::cliente(), &pastas()?, std::path::Path::new(&caminho), None, Some(progresso_modpack(&app))).await.map_err(|e| e.to_string())
}

/// Salva em Downloads e abre a pasta com o arquivo.
#[tauri::command]
async fn modpack_exportar(id: String) -> Result<String, String> {
    let destino = dirs::download_dir().or_else(dirs::home_dir).ok_or("Não achei a pasta Downloads.")?;
    let arq = modpack::exportar(&net::cliente(), &pastas()?, &id, &destino).await.map_err(|e| e.to_string())?;
    let _ = open::that_detached(&destino);
    Ok(arq.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let jogo = Arc::new(Jogo::default());
    let pastas = Pastas::padrao().expect("pasta de dados do sistema");
    let contas = Arc::new(Contas::new(pastas, net::cliente()));
    let cosmeticos = Arc::new(Cosmeticos::new(cosmeticos::API_URL, net::cliente()));
    tauri::Builder::default()
        .manage(jogo.clone())
        .manage(contas.clone())
        .manage(cosmeticos)
        .setup(move |app| {
            // Só em desenvolvimento: LIGEIRINHO_AUTOJOGAR=pvp-classico inicia o jogo sozinho (teste sem clicar).
            #[cfg(debug_assertions)]
            if let Ok(id) = std::env::var("LIGEIRINHO_AUTOJOGAR") {
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    if let Err(e) = comecar(app, jogo, contas, &id) {
                        eprintln!("autojogar: {e}");
                    }
                });
            }
            #[cfg(not(debug_assertions))]
            let _ = (app, jogo, contas);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info_app,
            jogar,
            fechar_jogo,
            listar_contas,
            protecao_contas,
            entrar_navegador,
            entrar_codigo,
            cancelar_login,
            ativar_conta,
            remover_conta,
            cosmeticos_catalogo,
            cosmeticos_eu,
            cosmeticos_equipar,
            conteudo_listar,
            conteudo_buscar,
            conteudo_instalar,
            conteudo_alternar,
            conteudo_remover,
            conteudo_adicionar,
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
            modpack_buscar,
            modpack_instalar,
            modpack_importar,
            modpack_exportar
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Ligeirinho Launcher");
}
