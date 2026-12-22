//! Mundo aberto para LAN: o Minecraft anuncia `[MOTD]nome[/MOTD][AD]porta[/AD]` no multicast
//! 224.0.2.60:4445 a cada 1,5 s, e a lista "LAN" do multiplayer escuta esse mesmo endereço.
//! - No anfitrião, o launcher escuta o anúncio e descobre a porta sozinho (ninguém digita nada);
//! - no convidado, o launcher anuncia a sala nesse multicast, e ela aparece na lista do jogo.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket as StdUdp};
use std::time::Duration;

use serde::Serialize;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::watch;
use tokio::time::Instant;

pub const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
pub const PORTA: u16 = 4445;
/// O Minecraft anuncia a cada 1,5 s; depois disso sem anúncio, o mundo fechou.
const VALIDADE: Duration = Duration::from_secs(6);

/// Mundo LAN aberto neste computador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MundoLan {
    pub motd: String,
    pub porta: u16,
}

/// Mensagem do anúncio, no formato do jogo.
pub fn anuncio(motd: &str, porta: u16) -> String {
    // Sem colchetes no MOTD, para não quebrar a leitura do jogo.
    let motd: String = motd.chars().filter(|c| *c != '[' && *c != ']').take(64).collect();
    format!("[MOTD]{motd}[/MOTD][AD]{porta}[/AD]")
}

/// Lê um anúncio do jogo: (MOTD, porta).
pub fn ler_anuncio(texto: &str) -> Option<(String, u16)> {
    let entre = |a: &str, b: &str| -> Option<&str> {
        let i = texto.find(a)? + a.len();
        let f = texto[i..].find(b)? + i;
        Some(&texto[i..f])
    };
    let motd = entre("[MOTD]", "[/MOTD]").unwrap_or("").to_string();
    let porta: u16 = entre("[AD]", "[/AD]")?.trim().parse().ok()?;
    (porta != 0).then_some((motd, porta))
}

/// IPv4 da interface de saída (a que manda o multicast). Não envia nada: `connect` em UDP só escolhe a rota.
pub fn ip_principal() -> Option<Ipv4Addr> {
    let s = StdUdp::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(8, 8, 8, 8), 53)).ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() && !a.ip().is_loopback() => Some(*a.ip()),
        _ => None,
    }
}

/// Socket que escuta 224.0.2.60:4445 junto com o jogo (endereço reaproveitável).
fn socket_escuta() -> std::io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos"))))]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORTA)).into())?;
    s.join_multicast_v4(&GRUPO, &Ipv4Addr::UNSPECIFIED)?;
    if let Some(ip) = ip_principal() {
        // Em alguns sistemas o grupo precisa ser assinado na interface certa também.
        let _ = s.join_multicast_v4(&GRUPO, &ip);
    }
    s.set_nonblocking(true)?;
    UdpSocket::from_std(s.into())
}

/// Porta que aceita conexão em 127.0.0.1 (o anúncio é deste computador, não de outro na rede).
async fn porta_local_aberta(porta: u16) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_millis(800), tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, porta))).await,
        Ok(Ok(_))
    )
}

/// Escuta os anúncios até o `watch` ser largado. O valor é o mundo aberto agora (ou `None`).
/// Anúncios de outras salas do Ligeirinho e de outros computadores são ignorados.
pub async fn detectar(saida: watch::Sender<Option<MundoLan>>) {
    let sock = match socket_escuta() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[salas] não deu para escutar o multicast da LAN: {e}");
            return;
        }
    };
    let mut buf = [0u8; 1024];
    let mut visto = Instant::now();
    // Porta já conferida em 127.0.0.1 (não conecta a cada anúncio).
    let mut conferida: Option<u16> = None;
    loop {
        if saida.is_closed() {
            return;
        }
        let r = tokio::time::timeout(Duration::from_secs(2), sock.recv_from(&mut buf)).await;
        if let Ok(Ok((n, _))) = r
            && let Some((motd, porta)) = ler_anuncio(&String::from_utf8_lossy(&buf[..n]))
            && !motd.ends_with("(Ligeirinho)")
        {
            if conferida != Some(porta) {
                if !porta_local_aberta(porta).await {
                    continue;
                }
                conferida = Some(porta);
            }
            visto = Instant::now();
            let novo = Some(MundoLan { motd, porta });
            saida.send_if_modified(|v| if *v != novo { *v = novo; true } else { false });
        } else if visto.elapsed() > VALIDADE && saida.borrow().is_some() {
            conferida = None;
            let _ = saida.send(None);
        }
    }
}

/// Anuncia `motd` com `porta` no multicast a cada 1,5 s, saindo por `ip` (o jogo usa o IP de origem
/// do pacote como endereço do servidor). Roda até a tarefa ser abortada.
pub async fn anunciar(ip: Ipv4Addr, motd: String, porta: u16) {
    let abrir = || -> std::io::Result<UdpSocket> {
        let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        s.bind(&SocketAddr::from((ip, 0)).into())?;
        s.set_multicast_if_v4(&ip)?;
        s.set_multicast_loop_v4(true)?;
        s.set_multicast_ttl_v4(1)?;
        s.set_nonblocking(true)?;
        UdpSocket::from_std(s.into())
    };
    let sock = match abrir() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[salas] não deu para anunciar na LAN: {e}");
            return;
        }
    };
    let msg = anuncio(&motd, porta);
    let destino = SocketAddrV4::new(GRUPO, PORTA);
    loop {
        let _ = sock.send_to(msg.as_bytes(), destino).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_anuncio_do_jogo() {
        assert_eq!(ler_anuncio("[MOTD]Steve - Mundo Novo[/MOTD][AD]41234[/AD]"), Some(("Steve - Mundo Novo".into(), 41234)));
        assert_eq!(ler_anuncio("[MOTD][/MOTD][AD] 25565 [/AD]"), Some((String::new(), 25565)));
        assert_eq!(ler_anuncio("[AD]25565[/AD]"), Some((String::new(), 25565)), "sem MOTD ainda serve");
        assert_eq!(ler_anuncio("[MOTD]x[/MOTD][AD]0[/AD]"), None);
        assert_eq!(ler_anuncio("[MOTD]x[/MOTD][AD]99999[/AD]"), None);
        assert_eq!(ler_anuncio("[MOTD]x[/MOTD]"), None);
        assert_eq!(ler_anuncio("lixo"), None);
    }

    #[test]
    fn monta_anuncio_e_le_de_volta() {
        let a = anuncio("Sala de [Steve] (Ligeirinho)", 50123);
        assert_eq!(a, "[MOTD]Sala de Steve (Ligeirinho)[/MOTD][AD]50123[/AD]");
        assert_eq!(ler_anuncio(&a), Some(("Sala de Steve (Ligeirinho)".into(), 50123)));
    }
}
