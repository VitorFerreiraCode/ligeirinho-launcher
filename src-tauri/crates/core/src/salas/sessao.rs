//! A sala com a API: WebSocket autenticado em `/v1/salas/ws` para a sinalização (JSON) e o relay
//! (frames binários). Liga as pontas de `no.rs` ao que a API manda e guarda o estado para a tela.
//! Se o WebSocket cair, volta sozinho com a chave de retomada (a API guarda a vaga por 30 s); as
//! conexões diretas continuam funcionando enquanto isso.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::BoxFuture;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};

use super::cripto::{self, Impressao};
use super::lan::{self, MundoLan};
use super::no::{Anfitriao, Convidado, InfoConvidado, Opcoes, PontaRelay, Via};
use super::socket;
use crate::amigos::PresencaInstancia;
use crate::{Erro, Resultado};

/// Token da sessão da API (`true` = pedir um novo, o guardado foi recusado).
pub type FonteToken = Arc<dyn Fn(bool) -> BoxFuture<'static, Resultado<String>> + Send + Sync>;

/// Onde fica a API e como autenticar.
#[derive(Clone)]
pub struct Api {
    pub base: String,
    pub token: FonteToken,
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const ESPERA_RESPOSTA: Duration = Duration::from_secs(15);
/// A API guarda a vaga por 30 s: tenta voltar dentro disso.
const TENTAR_VOLTAR: Duration = Duration::from_secs(25);

// ---------- protocolo ----------

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Membro {
    pub slot: u8,
    pub uuid: String,
    pub nome: String,
    #[serde(default)]
    pub anfitriao: bool,
    #[serde(default)]
    pub online: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Dono {
    pub uuid: String,
    pub nome: String,
}

/// O que dá para ver de uma sala antes de entrar (`GET /v1/salas/<código>`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResumoSala {
    pub codigo: String,
    pub dono: Dono,
    pub instancia: PresencaInstancia,
    #[serde(default)]
    pub convidados: u32,
    #[serde(default)]
    pub vagas: u32,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct InfoAnfitriao {
    pub fp: String,
    #[serde(default)]
    pub candidatos: Vec<String>,
}

/// Mensagens da API.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Recebida {
    Ola { nome: String },
    Criada { codigo: String, chave: String },
    Entrou { slot: u8, chave: String, sala: ResumoSala, anfitriao: InfoAnfitriao },
    Convidado { slot: u8, uuid: String, nome: String, fp: String, #[serde(default)] candidatos: Vec<String> },
    Candidatos { slot: u8, lista: Vec<String> },
    Anfitriao { fp: String, #[serde(default)] candidatos: Vec<String> },
    Saiu { slot: u8 },
    Membros { lista: Vec<Membro> },
    Fechada { motivo: String },
    Erro { codigo: String, mensagem: String },
    #[serde(other)]
    Outra,
}

pub fn ler(texto: &str) -> Option<Recebida> {
    serde_json::from_str(texto).ok()
}

/// Candidatos válidos (ip:porta); o resto é ignorado.
pub fn enderecos(v: &[String]) -> Vec<SocketAddr> {
    v.iter().filter_map(|s| s.parse::<SocketAddr>().ok()).filter(|a| a.port() != 0).collect()
}

fn textos(v: &[SocketAddr]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
}

/// Instância como a API aceita (sem o ícone, que não cabe na mensagem).
fn instancia_json(i: &PresencaInstancia) -> serde_json::Value {
    serde_json::json!({ "nome": i.nome, "minecraft": i.minecraft, "loader": i.loader, "modpack": i.modpack })
}

/// Endereço do WebSocket a partir da base da API (`http` vira `ws`, `https` vira `wss`).
pub fn url_ws(base: &str) -> Resultado<String> {
    let mut u = url::Url::parse(base.trim_end_matches('/')).map_err(|_| Erro::Sala("Endereço da API inválido.".into()))?;
    let esquema = match u.scheme() {
        "https" => "wss",
        "http" => "ws",
        _ => return Err(Erro::Sala("Endereço da API inválido.".into())),
    };
    u.set_scheme(esquema).map_err(|_| Erro::Sala("Endereço da API inválido.".into()))?;
    u.set_path("/v1/salas/ws");
    Ok(u.to_string())
}

/// Código como a API guarda: maiúsculas, sem espaços nem hífen.
pub fn normalizar_codigo(c: &str) -> String {
    c.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_uppercase()
}

pub fn codigo_valido(c: &str) -> bool {
    c.len() == 6 && c.chars().all(|c| "ABCDEFGHJKMNPQRSTUVWXYZ23456789".contains(c))
}

fn conector() -> Resultado<Connector> {
    use rustls_platform_verifier::BuilderVerifierExt;
    let prov = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(prov)
        .with_safe_default_protocol_versions()
        .and_then(|b| b.with_platform_verifier())
        .map_err(|e| Erro::Sala(format!("TLS: {e}")))?
        .with_no_client_auth();
    Ok(Connector::Rustls(Arc::new(cfg)))
}

const FORA_DO_AR: &str = "Não deu para falar com o servidor do Ligeirinho. Verifique a internet e tente de novo.";

async fn conectar_ws(api: &Api) -> Resultado<Ws> {
    let url = url_ws(&api.base)?;
    for forcar in [false, true] {
        let token = (api.token)(forcar).await?;
        let mut pedido = url.as_str().into_client_request().map_err(|e| Erro::Sala(e.to_string()))?;
        let valor = format!("Bearer {token}").parse().map_err(|_| Erro::Sala("Token inválido.".into()))?;
        pedido.headers_mut().insert("authorization", valor);
        let conexao = tokio_tungstenite::connect_async_tls_with_config(pedido, None, false, Some(conector()?));
        match tokio::time::timeout(ESPERA_RESPOSTA, conexao).await {
            Ok(Ok((ws, _))) => return Ok(ws),
            Ok(Err(tungstenite::Error::Http(r))) => {
                if r.status().as_u16() == 401 && !forcar {
                    continue;
                }
                let msg = r
                    .body()
                    .as_deref()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok())
                    .and_then(|v| v["mensagem"].as_str().map(str::to_string))
                    .unwrap_or_else(|| format!("O servidor recusou a sala ({}).", r.status().as_u16()));
                return Err(Erro::Sala(msg));
            }
            _ => return Err(Erro::ForaDoAr(FORA_DO_AR.into())),
        }
    }
    Err(Erro::Sala("Sua sessão venceu. Entre de novo na conta.".into()))
}

async fn mandar(ws: &mut Ws, msg: serde_json::Value) -> Resultado<()> {
    ws.send(Message::Text(msg.to_string().into())).await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))
}

/// Espera a primeira mensagem que `f` aceitar; um `erro` da API vira o erro da chamada.
async fn esperar<T>(ws: &mut Ws, mut f: impl FnMut(Recebida) -> Option<T>) -> Resultado<T> {
    let fim = tokio::time::Instant::now() + ESPERA_RESPOSTA;
    loop {
        let m = tokio::time::timeout_at(fim, ws.next()).await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?;
        match m {
            Some(Ok(Message::Text(t))) => match ler(t.as_str()) {
                Some(Recebida::Erro { mensagem, .. }) => return Err(Erro::Sala(mensagem)),
                Some(Recebida::Fechada { motivo }) => return Err(Erro::Sala(motivo)),
                Some(r) => {
                    if let Some(x) = f(r) {
                        return Ok(x);
                    }
                }
                None => {}
            },
            Some(Ok(_)) => {}
            _ => return Err(Erro::ForaDoAr(FORA_DO_AR.into())),
        }
    }
}

// ---------- estado para a tela ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fase {
    /// Convidado procurando o caminho até o anfitrião.
    Conectando,
    /// Anfitrião com a sala aberta; convidado ligado ao anfitrião.
    Aberta,
    /// O WebSocket caiu e o launcher está voltando.
    Reconectando,
    Fechada,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoSala {
    pub anfitriao: bool,
    pub codigo: String,
    pub fase: Fase,
    /// Motivo de a sala ter fechado, ou o último problema.
    pub aviso: Option<String>,
    pub dono: Option<Dono>,
    pub instancia: Option<PresencaInstancia>,
    /// Anfitrião: mundo LAN detectado e a porta digitada à mão.
    pub mundo: Option<MundoLan>,
    pub porta_manual: Option<u16>,
    /// Anfitrião: cada convidado com a via e o ping. Convidado: quem está na sala (sem via).
    pub convidados: Vec<InfoConvidado>,
    pub vagas: u32,
    /// Convidado: como está ligado e o endereço para o jogo (127.0.0.1:porta).
    pub via: Option<Via>,
    pub ping_ms: Option<u32>,
    pub endereco: Option<String>,
}

#[derive(Debug, Clone)]
struct Compartilhado {
    codigo: String,
    chave: String,
    fase: Fase,
    aviso: Option<String>,
    dono: Option<Dono>,
    instancia: Option<PresencaInstancia>,
    membros: Vec<Membro>,
    mundo: Option<MundoLan>,
    porta_manual: Option<u16>,
    vagas: u32,
}

enum Ponta {
    Anfitriao(Arc<Anfitriao>),
    Convidado(Arc<Convidado>),
}

/// Sala aberta (anfitrião) ou em que se entrou (convidado). Largar fecha tudo.
pub struct Sala {
    ponta: Ponta,
    estado: Arc<Mutex<Compartilhado>>,
    saida: mpsc::UnboundedSender<serde_json::Value>,
    tarefas: Vec<JoinHandle<()>>,
}

impl Sala {
    pub fn estado(&self) -> EstadoSala {
        let c = self.estado.lock().unwrap().clone();
        let mut e = EstadoSala {
            anfitriao: matches!(self.ponta, Ponta::Anfitriao(_)),
            codigo: c.codigo,
            fase: c.fase,
            aviso: c.aviso,
            dono: c.dono,
            instancia: c.instancia,
            mundo: c.mundo,
            porta_manual: c.porta_manual,
            convidados: Vec::new(),
            vagas: c.vagas,
            via: None,
            ping_ms: None,
            endereco: None,
        };
        match &self.ponta {
            Ponta::Anfitriao(a) => {
                e.convidados = a.convidados();
                // Nomes atualizados pela lista de membros da API.
                for i in &mut e.convidados {
                    if let Some(m) = c.membros.iter().find(|m| m.slot == i.slot) {
                        i.nome.clone_from(&m.nome);
                    }
                }
            }
            Ponta::Convidado(cv) => {
                e.convidados = c
                    .membros
                    .iter()
                    .map(|m| InfoConvidado { slot: m.slot, uuid: m.uuid.clone(), nome: m.nome.clone(), via: None, ping_ms: None })
                    .collect();
                if let Some((via, ping)) = cv.estado() {
                    (e.via, e.ping_ms) = (Some(via), Some(ping));
                }
                e.endereco = cv.porta_local().map(|p| format!("127.0.0.1:{p}"));
                if e.fase == Fase::Aberta && e.via.is_none() {
                    e.fase = Fase::Conectando;
                }
            }
        }
        e
    }

    /// Anfitrião: porta do mundo digitada à mão (servidor dedicado local); `None` volta à detecção.
    pub fn definir_porta(&self, porta: Option<u16>) {
        let mut c = self.estado.lock().unwrap();
        c.porta_manual = porta.filter(|p| *p != 0);
        if let Ponta::Anfitriao(a) = &self.ponta {
            a.definir_porta(c.porta_manual.or(c.mundo.as_ref().map(|m| m.porta)));
        }
    }

    pub fn expulsar(&self, slot: u8) {
        let _ = self.saida.send(serde_json::json!({ "t": "expulsar", "slot": slot }));
    }

    /// Avisa a API e fecha (o anfitrião fecha a sala para todos).
    pub async fn sair(mut self) {
        let _ = self.saida.send(serde_json::json!({ "t": "sair" }));
        // Dá um instante para a mensagem sair antes de derrubar o WebSocket.
        tokio::time::sleep(Duration::from_millis(300)).await;
        for t in self.tarefas.drain(..) {
            t.abort();
        }
    }

    /// A sala acabou (a API fechou ou não deu para voltar).
    pub fn fechada(&self) -> bool {
        self.estado.lock().unwrap().fase == Fase::Fechada
    }
}

impl Drop for Sala {
    fn drop(&mut self) {
        for t in &self.tarefas {
            t.abort();
        }
    }
}

fn fechar(estado: &Mutex<Compartilhado>, motivo: impl Into<String>) {
    let mut c = estado.lock().unwrap();
    c.fase = Fase::Fechada;
    c.aviso = Some(motivo.into());
}

// ---------- anfitrião ----------

/// Abre uma sala com a instância `instancia`. Volta com o código já criado.
pub async fn abrir(api: Api, instancia: PresencaInstancia, porta_manual: Option<u16>) -> Resultado<Sala> {
    abrir_com(api, instancia, porta_manual, Opcoes::default()).await
}

/// [`abrir`] com as opções da ponta (testes).
pub async fn abrir_com(api: Api, instancia: PresencaInstancia, porta_manual: Option<u16>, op: Opcoes) -> Resultado<Sala> {
    let (anf, relay) = Anfitriao::novo(op).await?;
    let anf = Arc::new(anf);
    let mut ws = conectar_ws(&api).await?;
    let pedido = serde_json::json!({
        "t": "criar",
        "instancia": instancia_json(&instancia),
        "fp": cripto::impressao_hex(&anf.fp),
        "candidatos": textos(&anf.candidatos),
    });
    mandar(&mut ws, pedido.clone()).await?;
    let (codigo, chave) = esperar(&mut ws, |r| match r {
        Recebida::Criada { codigo, chave } => Some((codigo, chave)),
        _ => None,
    })
    .await?;
    let estado = Arc::new(Mutex::new(Compartilhado {
        codigo,
        chave,
        fase: Fase::Aberta,
        aviso: None,
        dono: None,
        instancia: Some(instancia),
        membros: Vec::new(),
        mundo: None,
        porta_manual: porta_manual.filter(|p| *p != 0),
        vagas: 10,
    }));
    anf.definir_porta(porta_manual);

    // Detecção do mundo LAN enquanto a sala existir.
    let (tx_mundo, mut rx_mundo) = watch::channel(None);
    let detector = tokio::spawn(lan::detectar(tx_mundo));
    let seguir_mundo = {
        let (anf, estado) = (anf.clone(), estado.clone());
        tokio::spawn(async move {
            while rx_mundo.changed().await.is_ok() {
                let mundo = rx_mundo.borrow().clone();
                let mut c = estado.lock().unwrap();
                anf.definir_porta(c.porta_manual.or(mundo.as_ref().map(|m| m.porta)));
                c.mundo = mundo;
            }
        })
    };

    let (saida, rx_saida) = mpsc::unbounded_channel();
    let principal = tokio::spawn(rodar_anfitriao(api, anf.clone(), relay, ws, pedido, estado.clone(), rx_saida));
    Ok(Sala { ponta: Ponta::Anfitriao(anf), estado, saida, tarefas: vec![principal, detector, seguir_mundo] })
}

async fn rodar_anfitriao(api: Api, anf: Arc<Anfitriao>, mut relay: PontaRelay, ws: Ws, pedido: serde_json::Value, estado: Arc<Mutex<Compartilhado>>, mut saida: mpsc::UnboundedReceiver<serde_json::Value>) {
    let mut ws = Some(ws);
    loop {
        if let Some(w) = ws.take() {
            match bombear(w, &mut relay, &mut saida, |r| tratar_anfitriao(&anf, &estado, r), true).await {
                Fim::Fechada(motivo) => return fechar(&estado, motivo),
                Fim::Saiu => return fechar(&estado, "Você fechou a sala."),
                Fim::Caiu => {}
            }
        }
        // Volta com a chave de retomada: mesma sala, mesmo código.
        estado.lock().unwrap().fase = Fase::Reconectando;
        let (codigo, chave) = {
            let c = estado.lock().unwrap();
            (c.codigo.clone(), c.chave.clone())
        };
        let mut p = pedido.clone();
        p["retomar"] = serde_json::json!({ "codigo": codigo, "chave": chave });
        match voltar(&api, p, |r| matches!(r, Recebida::Criada { .. })).await {
            Some(w) => {
                estado.lock().unwrap().fase = Fase::Aberta;
                ws = Some(w);
            }
            None => return fechar(&estado, "A conexão com o servidor do Ligeirinho caiu e a sala fechou."),
        }
    }
}

/// Tenta reconectar e repetir o pedido até `TENTAR_VOLTAR`.
async fn voltar(api: &Api, pedido: serde_json::Value, ok: impl Fn(&Recebida) -> bool) -> Option<Ws> {
    let fim = tokio::time::Instant::now() + TENTAR_VOLTAR;
    while tokio::time::Instant::now() < fim {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let Ok(mut w) = conectar_ws(api).await else { continue };
        if mandar(&mut w, pedido.clone()).await.is_err() {
            continue;
        }
        match esperar(&mut w, |r| ok(&r).then_some(())).await {
            Ok(()) => return Some(w),
            // A API respondeu com erro (sala sumiu de vez): não adianta insistir.
            Err(Erro::Sala(_)) => return None,
            Err(_) => continue,
        }
    }
    None
}

fn tratar_anfitriao(anf: &Anfitriao, estado: &Mutex<Compartilhado>, r: Recebida) -> Option<Fim> {
    match r {
        Recebida::Convidado { slot, uuid, nome, fp, candidatos } => {
            if let Some(fp) = cripto::ler_impressao(&fp) {
                anf.admitir(slot, &uuid, &nome, fp, enderecos(&candidatos));
            }
        }
        Recebida::Candidatos { slot, lista } => anf.candidatos_do_convidado(slot, enderecos(&lista)),
        Recebida::Saiu { slot } => anf.remover(slot),
        Recebida::Membros { lista } => estado.lock().unwrap().membros = lista,
        Recebida::Criada { codigo, chave } => {
            let mut c = estado.lock().unwrap();
            (c.codigo, c.chave) = (codigo, chave);
        }
        Recebida::Erro { mensagem, .. } => estado.lock().unwrap().aviso = Some(mensagem),
        Recebida::Fechada { motivo } => return Some(Fim::Fechada(motivo)),
        _ => {}
    }
    None
}

enum Fim {
    Caiu,
    Fechada(String),
    Saiu,
}

/// Leva mensagens e datagramas entre o WebSocket e a ponta até algo acabar.
/// `anfitriao`: frames binários levam a vaga do convidado no primeiro byte.
async fn bombear(
    ws: Ws,
    relay: &mut PontaRelay,
    saida: &mut mpsc::UnboundedReceiver<serde_json::Value>,
    mut tratar: impl FnMut(Recebida) -> Option<Fim>,
    anfitriao: bool,
) -> Fim {
    let (mut tx, mut rx) = ws.split();
    loop {
        tokio::select! {
            m = rx.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    if let Some(r) = ler(t.as_str())
                        && let Some(fim) = tratar(r)
                    {
                        return fim;
                    }
                }
                Some(Ok(Message::Binary(b))) => {
                    let d = if anfitriao {
                        b.split_first().map(|(slot, resto)| (socket::endereco_relay(*slot), resto.to_vec()))
                    } else {
                        Some((socket::endereco_relay(0), b.to_vec()))
                    };
                    // Fila cheia: descarta, como a rede faria.
                    if let Some(d) = d { let _ = relay.entrada.try_send(d); }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Fim::Caiu,
                Some(Ok(_)) => {}
            },
            d = relay.saida.recv() => {
                let Some((para, dados)) = d else { return Fim::Caiu };
                let frame = if anfitriao {
                    let Some(slot) = socket::slot_do_relay(para) else { continue };
                    let mut f = Vec::with_capacity(dados.len() + 1);
                    f.push(slot);
                    f.extend_from_slice(&dados);
                    f
                } else {
                    dados
                };
                if tx.send(Message::Binary(frame.into())).await.is_err() { return Fim::Caiu; }
            }
            m = saida.recv() => {
                let Some(m) = m else { return Fim::Saiu };
                let sair = m["t"] == "sair";
                if tx.send(Message::Text(m.to_string().into())).await.is_err() { return Fim::Caiu; }
                if sair {
                    let _ = tx.close().await;
                    return Fim::Saiu;
                }
            }
        }
    }
}

// ---------- convidado ----------

/// O que o anfitrião mandou pela última vez (muda se ele voltar com outro certificado ou endereços).
#[derive(Clone, PartialEq, Eq)]
struct Alvo {
    fp: Impressao,
    candidatos: Vec<SocketAddr>,
}

/// Olha a sala antes de entrar (dono, versão e loader), para escolher a instância.
pub async fn olhar(http: &reqwest::Client, api: &Api, codigo: &str) -> Resultado<ResumoSala> {
    let codigo = normalizar_codigo(codigo);
    if !codigo_valido(&codigo) {
        return Err(Erro::Sala("O código da sala tem 6 letras e números.".into()));
    }
    let url = format!("{}/v1/salas/{codigo}", api.base.trim_end_matches('/'));
    for forcar in [false, true] {
        let token = (api.token)(forcar).await?;
        let r = http.get(&url).bearer_auth(token).send().await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?;
        let status = r.status().as_u16();
        let corpo = r.bytes().await.unwrap_or_default();
        if status == 401 && !forcar {
            continue;
        }
        if (200..300).contains(&status) {
            return serde_json::from_slice(&corpo).map_err(|_| Erro::Sala("Resposta inválida do servidor.".into()));
        }
        let msg = serde_json::from_slice::<serde_json::Value>(&corpo).ok().and_then(|v| v["mensagem"].as_str().map(str::to_string));
        return Err(Erro::Sala(msg.unwrap_or_else(|| format!("O servidor recusou ({status})."))));
    }
    Err(Erro::Sala("Sua sessão venceu. Entre de novo na conta.".into()))
}

/// Entra na sala `codigo`. Volta assim que a API aceita; a conexão com o anfitrião segue sozinha.
pub async fn entrar(api: Api, codigo: &str) -> Resultado<Sala> {
    entrar_com(api, codigo, Opcoes::default(), None).await
}

/// [`entrar`] com as opções da ponta e o tempo para achar o caminho direto (testes; zero força o relay).
pub async fn entrar_com(api: Api, codigo: &str, op: Opcoes, tempo_direto: Option<Duration>) -> Resultado<Sala> {
    let codigo = normalizar_codigo(codigo);
    if !codigo_valido(&codigo) {
        return Err(Erro::Sala("O código da sala tem 6 letras e números.".into()));
    }
    let (mut cv, relay) = Convidado::novo(op).await?;
    if let Some(t) = tempo_direto {
        cv.tempo_direto = t;
    }
    let cv = Arc::new(cv);
    let mut ws = conectar_ws(&api).await?;
    let pedido = serde_json::json!({ "t": "entrar", "codigo": codigo, "fp": cripto::impressao_hex(&cv.fp), "candidatos": textos(&cv.candidatos) });
    mandar(&mut ws, pedido.clone()).await?;
    let (chave, sala, anfitriao) = esperar(&mut ws, |r| match r {
        Recebida::Entrou { chave, sala, anfitriao, .. } => Some((chave, sala, anfitriao)),
        _ => None,
    })
    .await?;
    let fp = cripto::ler_impressao(&anfitriao.fp).ok_or_else(|| Erro::Sala("O anfitrião mandou um certificado inválido.".into()))?;
    let motd = format!("Sala de {} (Ligeirinho)", sala.dono.nome);
    let estado = Arc::new(Mutex::new(Compartilhado {
        codigo: sala.codigo.clone(),
        chave,
        fase: Fase::Conectando,
        aviso: None,
        dono: Some(sala.dono.clone()),
        instancia: Some(sala.instancia.clone()),
        membros: Vec::new(),
        mundo: None,
        porta_manual: None,
        vagas: sala.vagas,
    }));
    let (tx_alvo, rx_alvo) = watch::channel(Alvo { fp, candidatos: enderecos(&anfitriao.candidatos) });
    let ligacao = tokio::spawn(manter_ligado(cv.clone(), rx_alvo, estado.clone(), motd));
    let (saida, rx_saida) = mpsc::unbounded_channel();
    let principal = tokio::spawn(rodar_convidado(api, relay, ws, pedido, estado.clone(), rx_saida, tx_alvo));
    Ok(Sala { ponta: Ponta::Convidado(cv), estado, saida, tarefas: vec![principal, ligacao] })
}

/// Liga ao anfitrião e religa quando cair (ou quando ele mudar de endereço).
async fn manter_ligado(cv: Arc<Convidado>, mut alvo: watch::Receiver<Alvo>, estado: Arc<Mutex<Compartilhado>>, motd: String) {
    loop {
        let a = alvo.borrow_and_update().clone();
        match cv.conectar(a.fp, &a.candidatos).await {
            Ok(_) => {
                if let Err(e) = cv.abrir_portas(&motd).await {
                    estado.lock().unwrap().aviso = Some(e.to_string());
                }
                {
                    let mut c = estado.lock().unwrap();
                    c.fase = Fase::Aberta;
                    c.aviso = None;
                }
                tokio::select! {
                    _ = cv.caiu() => {}
                    r = alvo.changed() => if r.is_err() { return },
                }
            }
            Err(e) => {
                estado.lock().unwrap().aviso = Some(e.to_string());
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(3)) => {}
                    r = alvo.changed() => if r.is_err() { return },
                }
            }
        }
        let mut c = estado.lock().unwrap();
        if c.fase == Fase::Fechada {
            return;
        }
        c.fase = Fase::Conectando;
    }
}

async fn rodar_convidado(
    api: Api,
    mut relay: PontaRelay,
    ws: Ws,
    pedido: serde_json::Value,
    estado: Arc<Mutex<Compartilhado>>,
    mut saida: mpsc::UnboundedReceiver<serde_json::Value>,
    alvo: watch::Sender<Alvo>,
) {
    let tratar = |r: Recebida| -> Option<Fim> {
        match r {
            Recebida::Anfitriao { fp, candidatos } => {
                if let Some(fp) = cripto::ler_impressao(&fp) {
                    alvo.send_if_modified(|a| {
                        let novo = Alvo { fp, candidatos: enderecos(&candidatos) };
                        if *a != novo {
                            *a = novo;
                            true
                        } else {
                            false
                        }
                    });
                }
            }
            Recebida::Membros { lista } => estado.lock().unwrap().membros = lista,
            Recebida::Fechada { motivo } => return Some(Fim::Fechada(motivo)),
            Recebida::Erro { mensagem, .. } => estado.lock().unwrap().aviso = Some(mensagem),
            _ => {}
        }
        None
    };
    let mut ws = Some(ws);
    loop {
        if let Some(w) = ws.take() {
            match bombear(w, &mut relay, &mut saida, tratar, false).await {
                Fim::Fechada(motivo) => return fechar(&estado, motivo),
                Fim::Saiu => return fechar(&estado, "Você saiu da sala."),
                Fim::Caiu => {}
            }
        }
        let chave = estado.lock().unwrap().chave.clone();
        let mut p = pedido.clone();
        p["chave"] = chave.into();
        match voltar(&api, p, |r| matches!(r, Recebida::Entrou { .. })).await {
            Some(w) => ws = Some(w),
            None => return fechar(&estado, "A conexão com o servidor do Ligeirinho caiu e você saiu da sala."),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_mensagens_da_api() {
        assert_eq!(ler(r#"{"t":"criada","codigo":"ABC234","chave":"x","retomada":false,"vagas":10}"#), Some(Recebida::Criada { codigo: "ABC234".into(), chave: "x".into() }));
        assert_eq!(
            ler(r#"{"t":"convidado","slot":2,"uuid":"u","nome":"Steve","fp":"00","candidatos":["1.2.3.4:5"]}"#),
            Some(Recebida::Convidado { slot: 2, uuid: "u".into(), nome: "Steve".into(), fp: "00".into(), candidatos: vec!["1.2.3.4:5".into()] })
        );
        let entrou = ler(
            r#"{"t":"entrou","slot":1,"chave":"k","sala":{"codigo":"ABC234","dono":{"uuid":"a","nome":"Alex"},"instancia":{"nome":"Survival","minecraft":"1.21.4","loader":"fabric","modpack":null},"convidados":0,"vagas":10},"anfitriao":{"fp":"ff","candidatos":[],"online":true}}"#,
        );
        match entrou {
            Some(Recebida::Entrou { sala, .. }) => {
                assert_eq!(sala.dono.nome, "Alex");
                assert_eq!(sala.instancia.loader.as_deref(), Some("fabric"));
            }
            outra => panic!("{outra:?}"),
        }
        assert_eq!(ler(r#"{"t":"novidade","x":1}"#), Some(Recebida::Outra), "tipo novo da API não quebra");
        assert_eq!(ler("lixo"), None);
    }

    #[test]
    fn enderecos_e_codigo() {
        assert_eq!(enderecos(&["1.2.3.4:5".into(), "[::1]:9".into(), "x:1".into(), "1.2.3.4:0".into()]), vec!["1.2.3.4:5".parse().unwrap(), "[::1]:9".parse().unwrap()]);
        assert_eq!(normalizar_codigo(" abc-234 "), "ABC234");
        assert!(codigo_valido("ABC234"));
        assert!(!codigo_valido("ABC10O"));
        assert!(!codigo_valido("ABC23"));
    }

    #[test]
    fn url_do_websocket() {
        assert_eq!(url_ws("https://api.exemplo.com").unwrap(), "wss://api.exemplo.com/v1/salas/ws");
        assert_eq!(url_ws("http://127.0.0.1:8790/").unwrap(), "ws://127.0.0.1:8790/v1/salas/ws");
        assert!(url_ws("ftp://x").is_err());
    }

    #[test]
    fn instancia_vai_sem_icone() {
        let i = PresencaInstancia { nome: "A".into(), icone: Some("data:image/png;base64,AAAA".into()), modpack: None, minecraft: "1.8.9".into(), loader: None };
        let j = instancia_json(&i);
        assert!(j.get("icone").is_none());
        assert_eq!(j["minecraft"], "1.8.9");
    }
}
