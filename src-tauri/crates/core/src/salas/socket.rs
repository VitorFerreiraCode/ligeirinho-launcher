//! Os dois "sockets" que o QUIC da sala usa (`quinn::AsyncUdpSocket`):
//! - [`SocketUdp`]: UDP de verdade (IPv4 e IPv6 no mesmo socket). Além do QUIC, ele mesmo responde às
//!   sondas de perfuração do NAT e entrega as respostas STUN; assim STUN, perfuração e QUIC saem da
//!   mesma porta, que é a que o NAT abriu;
//! - [`SocketRelay`]: datagramas por canais, ligados ao WebSocket da API (ou a um relay de teste).
//!   O par aparece com um endereço falso. A criptografia é a mesma do caminho direto.

use std::collections::HashMap;
use std::fmt;
use std::io::{self, IoSliceMut};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::io::ReadBuf;
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};

use super::stun;

// ---------- sondas de perfuração ----------

/// Prefixo das sondas. O primeiro byte zerado não é QUIC (bit fixo apagado) nem STUN (sem cookie).
const SONDA: &[u8; 4] = b"\0LGP";
const PING: u8 = 1;
const PONG: u8 = 2;
pub const TAMANHO_SONDA: usize = 13;

pub fn sonda(tipo: u8, nonce: &[u8; 8]) -> [u8; TAMANHO_SONDA] {
    let mut s = [0u8; TAMANHO_SONDA];
    s[..4].copy_from_slice(SONDA);
    s[4] = tipo;
    s[5..].copy_from_slice(nonce);
    s
}

pub fn ping(nonce: &[u8; 8]) -> [u8; TAMANHO_SONDA] {
    sonda(PING, nonce)
}

/// (tipo, nonce) de uma sonda.
pub fn ler_sonda(p: &[u8]) -> Option<(u8, [u8; 8])> {
    if p.len() != TAMANHO_SONDA || &p[..4] != SONDA || !(p[4] == PING || p[4] == PONG) {
        return None;
    }
    Some((p[4], p[5..].try_into().ok()?))
}

// ---------- endereços ----------

/// IPv4 mapeado em IPv6 (`::ffff:a.b.c.d`) volta a ser IPv4.
pub fn normalizar(a: SocketAddr) -> SocketAddr {
    match a {
        SocketAddr::V6(v6) => match v6.ip().to_ipv4_mapped() {
            Some(v4) => SocketAddr::new(v4.into(), v6.port()),
            None => a,
        },
        a => a,
    }
}

/// Endereço falso de cada convidado no relay do anfitrião (fd00::/8 é privado e nunca sai na rede).
pub fn endereco_relay(slot: u8) -> SocketAddr {
    SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::new(0xfd00, 0x6c67, 0x7265, 0x6c61, 0, 0, 0, slot as u16), 1, 0, 0))
}

pub fn slot_do_relay(a: SocketAddr) -> Option<u8> {
    match a {
        SocketAddr::V6(v6) if v6.ip().segments()[..4] == [0xfd00, 0x6c67, 0x7265, 0x6c61] => u8::try_from(v6.ip().segments()[7]).ok(),
        _ => None,
    }
}

/// Erros de recepção que não significam nada: no Windows, um envio para porta fechada (comum na
/// perfuração) faz o próximo `recv` falhar com "connection reset".
fn ignoravel(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionRefused | io::ErrorKind::Interrupted)
}

// ---------- UDP de verdade ----------

pub struct SocketUdp {
    io: UdpSocket,
    /// Socket IPv6 que também fala IPv4 (endereços mapeados).
    duplo: bool,
    stun: Mutex<HashMap<[u8; 12], oneshot::Sender<SocketAddr>>>,
    /// Quem espera os "pong" de cada nonce (o convidado procurando o caminho).
    pongs: Mutex<HashMap<[u8; 8], mpsc::UnboundedSender<SocketAddr>>>,
}

impl fmt::Debug for SocketUdp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocketUdp").field("local", &self.io.local_addr().ok()).finish_non_exhaustive()
    }
}

impl SocketUdp {
    /// Abre em `[::]:0` (IPv4 e IPv6) ou, sem IPv6 no sistema, em `0.0.0.0:0`. `apenas_loopback` é
    /// para os testes.
    pub fn abrir(apenas_loopback: bool) -> io::Result<Arc<Self>> {
        let (s, duplo) = if apenas_loopback {
            (Self::v4(Ipv4Addr::LOCALHOST)?, false)
        } else {
            match Self::duplo() {
                Ok(s) => (s, true),
                Err(_) => (Self::v4(Ipv4Addr::UNSPECIFIED)?, false),
            }
        };
        s.set_nonblocking(true)?;
        Ok(Arc::new(Self { io: UdpSocket::from_std(s.into())?, duplo, stun: Mutex::default(), pongs: Mutex::default() }))
    }

    fn duplo() -> io::Result<Socket> {
        let s = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        s.set_only_v6(false)?;
        s.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)).into())?;
        Ok(s)
    }

    fn v4(ip: Ipv4Addr) -> io::Result<Socket> {
        let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        s.bind(&SocketAddr::from((ip, 0)).into())?;
        Ok(s)
    }

    pub fn porta(&self) -> u16 {
        self.io.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    pub fn tem_ipv6(&self) -> bool {
        self.duplo
    }

    fn destino(&self, a: SocketAddr) -> SocketAddr {
        match a {
            SocketAddr::V4(v4) if self.duplo => SocketAddr::new(v4.ip().to_ipv6_mapped().into(), v4.port()),
            a => a,
        }
    }

    /// Envio cru (sondas, STUN), sem esperar: se o buffer estiver cheio, o pacote se perde, como na rede.
    pub fn enviar_cru(&self, dados: &[u8], para: SocketAddr) {
        // Direto no sistema, sem a prontidão guardada do tokio (logo depois de abrir, ela ainda não
        // foi vista e o envio voltaria WouldBlock à toa).
        let _ = socket2::SockRef::from(&self.io).send_to(dados, &self.destino(para).into());
    }

    /// Endereço público visto pelo servidor STUN (o socket precisa estar dentro de um `quinn::Endpoint`
    /// para as respostas serem lidas).
    pub async fn stun(&self, servidor: SocketAddr, espera: Duration) -> Option<SocketAddr> {
        if servidor.is_ipv6() && !self.duplo {
            return None;
        }
        let t: [u8; 12] = rand_bytes();
        let (tx, rx) = oneshot::channel();
        self.stun.lock().unwrap().insert(t, tx);
        let pedido = stun::pedido(&t);
        let mut rx = std::pin::pin!(rx);
        // Reenvia algumas vezes: UDP pode perder o primeiro pacote.
        let mut resultado = None;
        for _ in 0..3 {
            self.enviar_cru(&pedido, servidor);
            if let Ok(Ok(a)) = tokio::time::timeout(espera / 3, &mut rx).await {
                resultado = Some(normalizar(a));
                break;
            }
        }
        self.stun.lock().unwrap().remove(&t);
        resultado
    }

    /// Registra um nonce: cada "pong" com ele chega em `tx` com o endereço de quem respondeu.
    pub fn esperar_pongs(&self, nonce: [u8; 8], tx: mpsc::UnboundedSender<SocketAddr>) {
        self.pongs.lock().unwrap().insert(nonce, tx);
    }

    pub fn largar_pongs(&self, nonce: &[u8; 8]) {
        self.pongs.lock().unwrap().remove(nonce);
    }

    /// Trata o pacote se ele for nosso (STUN ou sonda). `true` = não é QUIC, não repassar.
    fn interceptar(&self, p: &[u8], de: SocketAddr) -> bool {
        if let Some((tipo, nonce)) = ler_sonda(p) {
            if tipo == PING {
                self.enviar_cru(&sonda(PONG, &nonce), de);
            } else if let Some(tx) = self.pongs.lock().unwrap().get(&nonce) {
                let _ = tx.send(de);
            }
            return true;
        }
        if stun::e_stun(p) {
            if let Some((t, a)) = stun::ler_resposta(p)
                && let Some(tx) = self.stun.lock().unwrap().remove(&t)
            {
                let _ = tx.send(a);
            }
            return true;
        }
        false
    }
}

pub fn rand_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("gerador aleatório do sistema");
    b
}

#[derive(Debug)]
struct PollerUdp(Arc<SocketUdp>);

impl UdpPoller for PollerUdp {
    fn poll_writable(self: Pin<&mut Self>, cx: &mut Context) -> Poll<io::Result<()>> {
        self.0.io.poll_send_ready(cx)
    }
}

impl AsyncUdpSocket for SocketUdp {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Box::pin(PollerUdp(self))
    }

    fn try_send(&self, t: &Transmit) -> io::Result<()> {
        // max_transmit_segments = 1: sempre um datagrama só.
        self.io.try_send_to(t.contents, self.destino(t.destination)).map(|_| ())
    }

    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        loop {
            let mut rb = ReadBuf::new(&mut bufs[0]);
            let de = match self.io.poll_recv_from(cx, &mut rb) {
                Poll::Ready(Ok(a)) => normalizar(a),
                Poll::Ready(Err(e)) if ignoravel(&e) => continue,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            };
            let n = rb.filled().len();
            if self.interceptar(&bufs[0][..n], de) {
                continue;
            }
            meta[0] = RecvMeta { addr: de, len: n, stride: n, ecn: None, dst_ip: None };
            return Poll::Ready(Ok(1));
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.io.local_addr()
    }
}

// ---------- relay ----------

/// Datagrama do relay com o endereço (falso) do par.
pub type Datagrama = (SocketAddr, Vec<u8>);

/// Fila de saída do relay: se encher (WebSocket lento), descarta como a rede faria.
pub const FILA_RELAY: usize = 512;

pub struct SocketRelay {
    local: SocketAddr,
    saida: mpsc::Sender<Datagrama>,
    entrada: Mutex<mpsc::Receiver<Datagrama>>,
}

impl fmt::Debug for SocketRelay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocketRelay").field("local", &self.local).finish_non_exhaustive()
    }
}

impl SocketRelay {
    /// Devolve o socket, a ponta para entregar o que chega (`entrada`) e a ponta que recebe o que sai.
    pub fn novo(local: SocketAddr) -> (Arc<Self>, mpsc::Sender<Datagrama>, mpsc::Receiver<Datagrama>) {
        let (tx_entrada, rx_entrada) = mpsc::channel(FILA_RELAY);
        let (tx_saida, rx_saida) = mpsc::channel(FILA_RELAY);
        (Arc::new(Self { local, saida: tx_saida, entrada: Mutex::new(rx_entrada) }), tx_entrada, rx_saida)
    }
}

#[derive(Debug)]
struct PollerSempre;

impl UdpPoller for PollerSempre {
    fn poll_writable(self: Pin<&mut Self>, _: &mut Context) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

impl AsyncUdpSocket for SocketRelay {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Box::pin(PollerSempre)
    }

    fn try_send(&self, t: &Transmit) -> io::Result<()> {
        let _ = self.saida.try_send((t.destination, t.contents.to_vec()));
        Ok(())
    }

    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        let mut rx = self.entrada.lock().unwrap();
        loop {
            match rx.poll_recv(cx) {
                Poll::Ready(Some((de, dados))) => {
                    if dados.len() > bufs[0].len() {
                        continue;
                    }
                    bufs[0][..dados.len()].copy_from_slice(&dados);
                    meta[0] = RecvMeta { addr: de, len: dados.len(), stride: dados.len(), ecn: None, dst_ip: None };
                    return Poll::Ready(Ok(1));
                }
                // Relay fechado: fica quieto (o QUIC cai sozinho pelo tempo sem resposta).
                Poll::Ready(None) | Poll::Pending => return Poll::Pending,
            }
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.local)
    }

    fn may_fragment(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sondas() {
        let n = [1, 2, 3, 4, 5, 6, 7, 8];
        let p = ping(&n);
        assert_eq!(ler_sonda(&p), Some((PING, n)));
        assert_eq!(p[0] & 0x40, 0, "não pode parecer QUIC");
        assert!(!stun::e_stun(&p));
        assert_eq!(ler_sonda(&p[..12]), None);
        assert_eq!(ler_sonda(&sonda(9, &n)), None);
    }

    #[test]
    fn enderecos() {
        assert_eq!(normalizar("[::ffff:1.2.3.4]:5".parse().unwrap()), "1.2.3.4:5".parse().unwrap());
        assert_eq!(normalizar("[2001:db8::1]:5".parse().unwrap()), "[2001:db8::1]:5".parse().unwrap());
        for s in [1u8, 7, 10, 255] {
            assert_eq!(slot_do_relay(endereco_relay(s)), Some(s));
        }
        assert_eq!(slot_do_relay("[2001:db8::1]:1".parse().unwrap()), None);
    }

    #[tokio::test]
    async fn responde_ping_com_pong_no_mesmo_socket() {
        let a = SocketUdp::abrir(true).unwrap();
        let b = SocketUdp::abrir(true).unwrap();
        let addr_a: SocketAddr = (Ipv4Addr::LOCALHOST, a.porta()).into();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let nonce = rand_bytes();
        b.esperar_pongs(nonce, tx);
        // Os dois sockets precisam de alguém lendo: um laço simples de poll_recv faz o papel do quinn.
        for s in [a.clone(), b.clone()] {
            tokio::spawn(async move {
                let mut buf = [0u8; 1500];
                loop {
                    let mut meta = [RecvMeta::default()];
                    let mut bufs = [IoSliceMut::new(&mut buf)];
                    if std::future::poll_fn(|cx| s.poll_recv(cx, &mut bufs, &mut meta)).await.is_err() {
                        return;
                    }
                }
            });
        }
        b.enviar_cru(&ping(&nonce), addr_a);
        let de = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
        assert_eq!(de, addr_a);
    }
}
