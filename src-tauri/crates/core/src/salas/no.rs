//! As duas pontas do túnel, sem a API: o anfitrião (servidor QUIC que repassa cada stream para o mundo
//! LAN em 127.0.0.1) e o convidado (portas TCP locais em que cada conexão do jogo vira um stream).
//! A sinalização (quem entra, candidatos, impressões) chega de fora, em `sessao.rs` ou nos testes.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use quinn::{Connection, Endpoint, TokioRuntime};
use serde::Serialize;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::cripto::{self, Identidade, Impressao, Permitidos};
use super::lan;
use super::socket::{self, Datagrama, SocketRelay, SocketUdp};
use super::stun;
use crate::{Erro, Resultado};

/// Cabeçalho do stream: "conexão TCP do jogo". Outros valores ficam para versões futuras.
const STREAM_JOGO: u8 = 1;
/// Boas-vindas do anfitrião depois de conferir o certificado do convidado. No TLS 1.3 o cliente
/// termina o handshake antes de o servidor olhar o certificado dele, então sem isso o convidado
/// acharia que entrou mesmo quando foi recusado.
const BOAS_VINDAS: &[u8; 4] = b"LGP1";
/// Erros de fechamento enviados ao par.
const FECHOU: u32 = 0;
const SUBSTITUIDA: u32 = 1;

/// Como o convidado está ligado ao anfitrião.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Via {
    Direto,
    Relay,
}

/// Lado de uma sala ligado ao relay (WebSocket da API ou o relay de teste).
pub struct PontaRelay {
    /// O que chegou do relay, com o endereço falso do par.
    pub entrada: mpsc::Sender<Datagrama>,
    /// O que sai para o relay, com o endereço falso do par.
    pub saida: mpsc::Receiver<Datagrama>,
}

/// Opções das pontas (os testes usam só loopback e sem STUN).
#[derive(Debug, Clone, Copy)]
pub struct Opcoes {
    pub apenas_loopback: bool,
    pub stun: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self { apenas_loopback: false, stun: true }
    }
}

fn erro_io(contexto: &str) -> impl Fn(std::io::Error) -> Erro + '_ {
    move |e| Erro::Sala(format!("{contexto} ({e})."))
}

fn endpoint(socket: Arc<dyn quinn::AsyncUdpSocket>, servidor: Option<quinn::ServerConfig>) -> Resultado<Endpoint> {
    Endpoint::new_with_abstract_socket(cripto::config_endpoint(), servidor, socket, Arc::new(TokioRuntime)).map_err(erro_io("Não deu para abrir a sala"))
}

/// IPv6 global da interface de saída (sem enviar nada).
fn ip6_principal() -> Option<Ipv6Addr> {
    let s = std::net::UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888), 53)).ok()?;
    match s.local_addr().ok()?.ip() {
        // Só global (2000::/3): link-local precisaria do índice da interface.
        IpAddr::V6(ip) if ip.segments()[0] & 0xe000 == 0x2000 => Some(ip),
        _ => None,
    }
}

/// Endereços em que este socket pode ser alcançado: loopback (mesmo computador), IP da rede local,
/// IPv6 global e o endereço público que os servidores STUN viram.
pub async fn candidatos(socket: &SocketUdp, op: Opcoes) -> Vec<SocketAddr> {
    let porta = socket.porta();
    let mut v: Vec<SocketAddr> = vec![(Ipv4Addr::LOCALHOST, porta).into()];
    if op.apenas_loopback {
        return v;
    }
    if let Some(ip) = lan::ip_principal() {
        v.push((ip, porta).into());
    }
    if socket.tem_ipv6()
        && let Some(ip) = ip6_principal()
    {
        v.push((ip, porta).into());
    }
    if op.stun {
        let consultas = stun::SERVIDORES.iter().map(|s| async move {
            let alvo = tokio::net::lookup_host(*s).await.ok()?.find(SocketAddr::is_ipv4)?;
            socket.stun(alvo, Duration::from_millis(1500)).await
        });
        for a in futures::future::join_all(consultas).await.into_iter().flatten() {
            if !v.contains(&a) {
                v.push(a);
            }
        }
    }
    v
}

/// Manda pings para os candidatos do outro lado por alguns segundos (abre o NAT deste lado e
/// mostra ao outro que o caminho existe).
fn perfurar(socket: Arc<SocketUdp>, alvos: Vec<SocketAddr>, duracao: Duration) -> JoinHandle<()> {
    tokio::spawn(async move {
        let p = socket::ping(&socket::rand_bytes());
        let fim = tokio::time::Instant::now() + duracao;
        while tokio::time::Instant::now() < fim {
            for a in &alvos {
                socket.enviar_cru(&p, *a);
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    })
}

async fn ligar_tcp(tcp: TcpStream, envio: quinn::SendStream, recebe: quinn::RecvStream) {
    let _ = tcp.set_nodelay(true);
    let mut tcp = tcp;
    let mut quic = tokio::io::join(recebe, envio);
    let _ = tokio::io::copy_bidirectional(&mut tcp, &mut quic).await;
}

// ---------- anfitrião ----------

/// Convidado visto pelo anfitrião.
struct ConvidadoNo {
    uuid: String,
    nome: String,
    fp: Impressao,
    conexao: Option<(Connection, Via)>,
    perfuracao: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InfoConvidado {
    pub slot: u8,
    pub uuid: String,
    pub nome: String,
    /// `None`: ainda conectando (ou caiu).
    pub via: Option<Via>,
    pub ping_ms: Option<u32>,
}

type Convidados = Arc<Mutex<HashMap<u8, ConvidadoNo>>>;

pub struct Anfitriao {
    pub fp: Impressao,
    pub candidatos: Vec<SocketAddr>,
    socket: Arc<SocketUdp>,
    direto: Endpoint,
    relay: Endpoint,
    permitidos: Permitidos,
    convidados: Convidados,
    /// Porta do mundo LAN (ou do servidor local) para onde vão as conexões.
    porta_jogo: Arc<Mutex<Option<u16>>>,
    tarefas: Vec<JoinHandle<()>>,
}

impl Anfitriao {
    pub async fn novo(op: Opcoes) -> Resultado<(Self, PontaRelay)> {
        let id = Identidade::nova()?;
        let permitidos: Permitidos = Arc::default();
        let socket = SocketUdp::abrir(op.apenas_loopback).map_err(erro_io("Não deu para abrir a porta UDP da sala"))?;
        let direto = endpoint(socket.clone(), Some(cripto::servidor(&id, permitidos.clone(), false)?))?;
        let (sr, entrada, saida) = SocketRelay::novo(socket::endereco_relay(0));
        let relay = endpoint(sr, Some(cripto::servidor(&id, permitidos.clone(), true)?))?;
        let candidatos = candidatos(&socket, op).await;
        let convidados: Convidados = Arc::default();
        let porta_jogo = Arc::new(Mutex::new(None));
        let tarefas = vec![
            tokio::spawn(aceitar(direto.clone(), Via::Direto, convidados.clone(), porta_jogo.clone())),
            tokio::spawn(aceitar(relay.clone(), Via::Relay, convidados.clone(), porta_jogo.clone())),
        ];
        let a = Self { fp: id.fp, candidatos, socket, direto, relay, permitidos, convidados, porta_jogo, tarefas };
        Ok((a, PontaRelay { entrada, saida }))
    }

    pub fn definir_porta(&self, porta: Option<u16>) {
        *self.porta_jogo.lock().unwrap() = porta;
    }

    pub fn porta(&self) -> Option<u16> {
        *self.porta_jogo.lock().unwrap()
    }

    /// Convidado aceito pela sala: libera a impressão dele e começa a perfurar até os candidatos.
    pub fn admitir(&self, slot: u8, uuid: &str, nome: &str, fp: Impressao, candidatos: Vec<SocketAddr>) {
        let mut cs = self.convidados.lock().unwrap();
        if let Some(antigo) = cs.get(&slot)
            && antigo.fp != fp
        {
            self.remover_de(&mut cs, slot);
        }
        self.permitidos.lock().unwrap().insert(fp);
        let perfuracao = Some(perfurar(self.socket.clone(), self.alcancaveis(candidatos), Duration::from_secs(8)));
        match cs.get_mut(&slot) {
            Some(c) => {
                if let Some(p) = c.perfuracao.replace(perfuracao.unwrap()) {
                    p.abort();
                }
                (c.uuid, c.nome) = (uuid.into(), nome.into());
            }
            None => {
                cs.insert(slot, ConvidadoNo { uuid: uuid.into(), nome: nome.into(), fp, conexao: None, perfuracao });
            }
        }
    }

    /// O convidado mandou candidatos novos: perfura de novo.
    pub fn candidatos_do_convidado(&self, slot: u8, candidatos: Vec<SocketAddr>) {
        let mut cs = self.convidados.lock().unwrap();
        if let Some(c) = cs.get_mut(&slot) {
            let nova = perfurar(self.socket.clone(), self.alcancaveis(candidatos), Duration::from_secs(8));
            if let Some(p) = c.perfuracao.replace(nova) {
                p.abort();
            }
        }
    }

    fn alcancaveis(&self, v: Vec<SocketAddr>) -> Vec<SocketAddr> {
        v.into_iter().filter(|a| a.is_ipv4() || self.socket.tem_ipv6()).take(8).collect()
    }

    pub fn remover(&self, slot: u8) {
        let mut cs = self.convidados.lock().unwrap();
        self.remover_de(&mut cs, slot);
    }

    fn remover_de(&self, cs: &mut HashMap<u8, ConvidadoNo>, slot: u8) {
        if let Some(c) = cs.remove(&slot) {
            if !cs.values().any(|o| o.fp == c.fp) {
                self.permitidos.lock().unwrap().remove(&c.fp);
            }
            if let Some((con, _)) = c.conexao {
                con.close(FECHOU.into(), b"saiu da sala");
            }
            if let Some(p) = c.perfuracao {
                p.abort();
            }
        }
    }

    pub fn convidados(&self) -> Vec<InfoConvidado> {
        let cs = self.convidados.lock().unwrap();
        let mut v: Vec<InfoConvidado> = cs
            .iter()
            .map(|(slot, c)| {
                let viva = c.conexao.as_ref().filter(|(con, _)| con.close_reason().is_none());
                InfoConvidado {
                    slot: *slot,
                    uuid: c.uuid.clone(),
                    nome: c.nome.clone(),
                    via: viva.map(|(_, v)| *v),
                    ping_ms: viva.map(|(con, _)| con.rtt().as_millis().min(u32::MAX as u128) as u32),
                }
            })
            .collect();
        v.sort_by_key(|c| c.slot);
        v
    }
}

impl Drop for Anfitriao {
    fn drop(&mut self) {
        for t in &self.tarefas {
            t.abort();
        }
        for c in self.convidados.lock().unwrap().values() {
            if let Some(p) = &c.perfuracao {
                p.abort();
            }
        }
        self.direto.close(FECHOU.into(), b"sala fechada");
        self.relay.close(FECHOU.into(), b"sala fechada");
    }
}

/// Aceita as conexões de um endpoint e liga cada uma ao seu convidado (pela impressão do certificado).
async fn aceitar(ep: Endpoint, via: Via, convidados: Convidados, porta_jogo: Arc<Mutex<Option<u16>>>) {
    while let Some(entrando) = ep.accept().await {
        let convidados = convidados.clone();
        let porta_jogo = porta_jogo.clone();
        tokio::spawn(async move {
            let Ok(con) = entrando.await else { return };
            let Some(fp) = cripto::impressao_do_par(&con) else { return };
            {
                let mut cs = convidados.lock().unwrap();
                let Some(c) = cs.values_mut().find(|c| c.fp == fp) else {
                    con.close(FECHOU.into(), b"fora da sala");
                    return;
                };
                if let Some((antiga, _)) = c.conexao.replace((con.clone(), via)) {
                    antiga.close(SUBSTITUIDA.into(), b"conectou de novo");
                }
            }
            if let Ok(mut uni) = con.open_uni().await {
                let _ = uni.write_all(BOAS_VINDAS).await;
                let _ = uni.finish();
            }
            servir(con, porta_jogo).await;
        });
    }
}

/// Cada stream do convidado vira uma conexão TCP para o mundo LAN.
async fn servir(con: Connection, porta_jogo: Arc<Mutex<Option<u16>>>) {
    while let Ok((envio, mut recebe)) = con.accept_bi().await {
        let porta_jogo = porta_jogo.clone();
        tokio::spawn(async move {
            let mut cab = [0u8; 1];
            if recebe.read_exact(&mut cab).await.is_err() || cab[0] != STREAM_JOGO {
                return;
            }
            let Some(porta) = *porta_jogo.lock().unwrap() else { return };
            let Ok(Ok(tcp)) = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect((Ipv4Addr::LOCALHOST, porta))).await else { return };
            ligar_tcp(tcp, envio, recebe).await;
        });
    }
}

// ---------- convidado ----------

type ConexaoAtual = Arc<Mutex<Option<(Connection, Via)>>>;

pub struct Convidado {
    pub fp: Impressao,
    pub candidatos: Vec<SocketAddr>,
    id: Identidade,
    socket: Arc<SocketUdp>,
    direto: Endpoint,
    relay: Endpoint,
    atual: ConexaoAtual,
    op: Opcoes,
    /// Porta em 127.0.0.1 para o "Entrar" (e a da rede local, anunciada na lista LAN do jogo).
    porta_local: Mutex<Option<u16>>,
    tarefas: Mutex<Vec<JoinHandle<()>>>,
    /// Quanto tempo procurar o caminho direto antes de ir pelo relay.
    pub tempo_direto: Duration,
}

impl Convidado {
    pub async fn novo(op: Opcoes) -> Resultado<(Self, PontaRelay)> {
        let id = Identidade::nova()?;
        let socket = SocketUdp::abrir(op.apenas_loopback).map_err(erro_io("Não deu para abrir a porta UDP da sala"))?;
        let direto = endpoint(socket.clone(), None)?;
        let (sr, entrada, saida) = SocketRelay::novo(socket::endereco_relay(1));
        let relay = endpoint(sr, None)?;
        let candidatos = candidatos(&socket, op).await;
        let c = Self {
            fp: id.fp,
            candidatos,
            id,
            socket,
            direto,
            relay,
            atual: Arc::default(),
            op,
            porta_local: Mutex::new(None),
            tarefas: Mutex::default(),
            tempo_direto: Duration::from_secs(5),
        };
        Ok((c, PontaRelay { entrada, saida }))
    }

    /// Conecta ao anfitrião: primeiro procura um caminho direto (sondas em todos os candidatos ao mesmo
    /// tempo); se nenhum responder, vai pelo relay. Troca a conexão atual, se houver.
    pub async fn conectar(&self, fp_anfitriao: Impressao, candidatos: &[SocketAddr]) -> Resultado<Via> {
        let alvos: Vec<SocketAddr> = candidatos.iter().copied().filter(|a| a.is_ipv4() || self.socket.tem_ipv6()).take(8).collect();
        if let Some(caminho) = self.procurar_caminho(&alvos).await {
            let cfg = cripto::cliente(&self.id, fp_anfitriao, false)?;
            if let Ok(con) = self.direto.connect_with(cfg, caminho, cripto::NOME)
                && let Ok(Ok(con)) = tokio::time::timeout(Duration::from_secs(5), con).await
                && boas_vindas(&con).await
            {
                self.trocar(con, Via::Direto);
                return Ok(Via::Direto);
            }
        }
        let mut ultimo = String::from("tempo esgotado");
        for tentativa in 0..3 {
            if tentativa > 0 {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            let cfg = cripto::cliente(&self.id, fp_anfitriao, true)?;
            let con = self.relay.connect_with(cfg, socket::endereco_relay(0), cripto::NOME).map_err(|e| Erro::Sala(e.to_string()))?;
            match tokio::time::timeout(Duration::from_secs(8), con).await {
                Ok(Ok(con)) if boas_vindas(&con).await => {
                    self.trocar(con, Via::Relay);
                    return Ok(Via::Relay);
                }
                Ok(Ok(_)) => ultimo = "o anfitrião recusou a entrada".into(),
                Ok(Err(e)) => ultimo = e.to_string(),
                Err(_) => ultimo = "tempo esgotado".into(),
            }
        }
        Err(Erro::Sala(format!("Não deu para conectar ao anfitrião ({ultimo}).")))
    }

    /// Primeiro candidato do anfitrião que respondeu a uma sonda (ou nenhum, no tempo).
    async fn procurar_caminho(&self, alvos: &[SocketAddr]) -> Option<SocketAddr> {
        if alvos.is_empty() || self.tempo_direto.is_zero() {
            return None;
        }
        let nonce = socket::rand_bytes();
        let (tx, mut rx) = mpsc::unbounded_channel();
        self.socket.esperar_pongs(nonce, tx);
        let p = socket::ping(&nonce);
        let fim = tokio::time::Instant::now() + self.tempo_direto;
        let achado = loop {
            for a in alvos {
                self.socket.enviar_cru(&p, *a);
            }
            tokio::select! {
                a = rx.recv() => break a,
                _ = tokio::time::sleep(Duration::from_millis(150)) => {
                    if tokio::time::Instant::now() >= fim { break None; }
                }
            }
        };
        self.socket.largar_pongs(&nonce);
        achado
    }

    fn trocar(&self, con: Connection, via: Via) {
        if let Some((antiga, _)) = self.atual.lock().unwrap().replace((con, via)) {
            antiga.close(SUBSTITUIDA.into(), b"conectou de novo");
        }
    }

    /// Conexão atual viva: (via, ping em ms).
    pub fn estado(&self) -> Option<(Via, u32)> {
        let a = self.atual.lock().unwrap();
        a.as_ref().filter(|(c, _)| c.close_reason().is_none()).map(|(c, v)| (*v, c.rtt().as_millis().min(u32::MAX as u128) as u32))
    }

    /// Espera a conexão atual cair.
    pub async fn caiu(&self) {
        let con = self.atual.lock().unwrap().as_ref().map(|(c, _)| c.clone());
        match con {
            Some(c) => {
                c.closed().await;
            }
            None => futures::future::pending::<()>().await,
        }
    }

    /// Abre as portas locais do jogo (uma vez) e anuncia a sala na lista LAN com `motd`.
    /// Devolve a porta em 127.0.0.1.
    pub async fn abrir_portas(&self, motd: &str) -> Resultado<u16> {
        if let Some(p) = self.porta_local() {
            return Ok(p);
        }
        let local = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(erro_io("Não deu para abrir a porta local do jogo"))?;
        let porta = local.local_addr().map_err(erro_io("Porta local"))?.port();
        let mut novas = vec![tokio::spawn(atender(local, self.atual.clone()))];
        // A lista LAN do jogo usa o IP de origem do anúncio: precisa de uma porta nesse IP também.
        if !self.op.apenas_loopback
            && let Some(ip) = lan::ip_principal()
            && let Ok(rede) = TcpListener::bind((ip, 0)).await
            && let Ok(addr) = rede.local_addr()
        {
            novas.push(tokio::spawn(atender(rede, self.atual.clone())));
            novas.push(tokio::spawn(lan::anunciar(ip, motd.to_string(), addr.port())));
        }
        let mut guardada = self.porta_local.lock().unwrap();
        if let Some(p) = *guardada {
            // Outra chamada abriu antes: fica a dela.
            for t in novas {
                t.abort();
            }
            return Ok(p);
        }
        *guardada = Some(porta);
        self.tarefas.lock().unwrap().extend(novas);
        Ok(porta)
    }

    pub fn porta_local(&self) -> Option<u16> {
        *self.porta_local.lock().unwrap()
    }
}

impl Drop for Convidado {
    fn drop(&mut self) {
        for t in self.tarefas.get_mut().unwrap().iter() {
            t.abort();
        }
        if let Some((c, _)) = self.atual.lock().unwrap().take() {
            c.close(FECHOU.into(), b"saiu da sala");
        }
        self.direto.close(FECHOU.into(), b"saiu da sala");
        self.relay.close(FECHOU.into(), b"saiu da sala");
    }
}

/// Espera o anfitrião confirmar a entrada (fecha a conexão se não vier).
async fn boas_vindas(con: &Connection) -> bool {
    let ok = async {
        let mut uni = con.accept_uni().await.ok()?;
        let mut b = [0u8; 4];
        uni.read_exact(&mut b).await.ok()?;
        (&b == BOAS_VINDAS).then_some(())
    };
    let r = tokio::time::timeout(Duration::from_secs(5), ok).await.ok().flatten().is_some();
    if !r {
        con.close(FECHOU.into(), b"sem boas-vindas");
    }
    r
}

/// Só conexões deste computador: do loopback ou do próprio IP (a lista LAN conecta pelo IP da rede).
fn deste_computador(tcp: &TcpStream) -> bool {
    match (tcp.peer_addr(), tcp.local_addr()) {
        (Ok(par), Ok(local)) => par.ip().is_loopback() || par.ip() == local.ip(),
        _ => false,
    }
}

async fn atender(l: TcpListener, atual: ConexaoAtual) {
    while let Ok((tcp, _)) = l.accept().await {
        if !deste_computador(&tcp) {
            continue;
        }
        let con = atual.lock().unwrap().as_ref().filter(|(c, _)| c.close_reason().is_none()).map(|(c, _)| c.clone());
        let Some(con) = con else { continue };
        tokio::spawn(async move {
            let Ok((mut envio, recebe)) = con.open_bi().await else { return };
            if envio.write_all(&[STREAM_JOGO]).await.is_err() {
                return;
            }
            ligar_tcp(tcp, envio, recebe).await;
        });
    }
}
