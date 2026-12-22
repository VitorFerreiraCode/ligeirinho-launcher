//! Salas LAN P2P ("Jogar junto"): jogar num mundo aberto para LAN com amigos pela internet, sem
//! Hamachi, Radmin, e4mc nem mod.
//!
//! - `no`: as duas pontas do túnel (QUIC com TLS 1.3 e certificados fixados pela impressão digital);
//! - `socket`: UDP com perfuração de NAT e STUN no mesmo socket, e o relay por canais;
//! - `sessao`: a sinalização e o relay pelo WebSocket da API, com o estado para a tela;
//! - `lan`: o multicast do Minecraft (achar o mundo aberto e anunciar a sala na lista LAN);
//! - `stun`, `cripto`: STUN mínimo e a configuração TLS.
//!
//! Nada disto roda sem uma sala aberta.

pub mod cripto;
pub mod lan;
pub mod no;
pub mod sessao;
pub mod socket;
pub mod stun;

pub use no::{Anfitriao, Convidado, InfoConvidado, Opcoes, PontaRelay, Via};
pub use sessao::{Api, EstadoSala, FonteToken, ResumoSala, Sala};

/// Pseudo-servidor dos convites para a sala (o sistema de convites só leva `host[:porta]`):
/// `sala-<código>.ligeirinho.invalid`. O domínio `.invalid` nunca resolve (RFC 2606).
pub fn servidor_do_convite(codigo: &str) -> String {
    format!("sala-{}.ligeirinho.invalid", codigo.to_lowercase())
}

/// Código da sala num convite (o inverso de [`servidor_do_convite`]).
pub fn codigo_do_convite(servidor: &str) -> Option<String> {
    let c = servidor.strip_prefix("sala-")?.strip_suffix(".ligeirinho.invalid")?.to_uppercase();
    sessao::codigo_valido(&c).then_some(c)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn convite_para_a_sala() {
        let s = servidor_do_convite("ABC234");
        assert_eq!(s, "sala-abc234.ligeirinho.invalid");
        assert_eq!(codigo_do_convite(&s).as_deref(), Some("ABC234"));
        assert_eq!(codigo_do_convite("mush.com.br"), None);
        assert_eq!(codigo_do_convite("sala-0000.ligeirinho.invalid"), None);
    }
}
