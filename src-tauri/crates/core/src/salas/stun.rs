//! STUN mínimo (RFC 5389): só o Binding Request, para descobrir o endereço público (IP:porta) que o
//! NAT deu ao socket UDP da sala. A resposta chega pelo próprio socket da sala (ver `socket.rs`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// Servidores públicos consultados (os dois, para notar NAT simétrico: portas diferentes).
pub const SERVIDORES: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];

pub const COOKIE: u32 = 0x2112_A442;
const BINDING_REQUEST: u16 = 0x0001;
const BINDING_SUCCESS: u16 = 0x0101;
const MAPPED_ADDRESS: u16 = 0x0001;
const XOR_MAPPED_ADDRESS: u16 = 0x0020;

/// Binding Request de 20 bytes, sem atributos.
pub fn pedido(transacao: &[u8; 12]) -> [u8; 20] {
    let mut p = [0u8; 20];
    p[0..2].copy_from_slice(&BINDING_REQUEST.to_be_bytes());
    // p[2..4]: tamanho dos atributos = 0
    p[4..8].copy_from_slice(&COOKIE.to_be_bytes());
    p[8..20].copy_from_slice(transacao);
    p
}

/// Parece uma mensagem STUN (os dois primeiros bits zerados e o magic cookie no lugar)?
pub fn e_stun(pacote: &[u8]) -> bool {
    pacote.len() >= 20 && pacote[0] & 0xC0 == 0 && pacote[4..8] == COOKIE.to_be_bytes()
}

/// Lê uma Binding Success Response: (transação, endereço mapeado). XOR-MAPPED-ADDRESS tem preferência.
pub fn ler_resposta(pacote: &[u8]) -> Option<([u8; 12], SocketAddr)> {
    if !e_stun(pacote) || u16::from_be_bytes([pacote[0], pacote[1]]) != BINDING_SUCCESS {
        return None;
    }
    let tamanho = u16::from_be_bytes([pacote[2], pacote[3]]) as usize;
    let attrs = pacote.get(20..20 + tamanho)?;
    let transacao: [u8; 12] = pacote[8..20].try_into().ok()?;
    let mut mapeado = None;
    let mut i = 0;
    while i + 4 <= attrs.len() {
        let tipo = u16::from_be_bytes([attrs[i], attrs[i + 1]]);
        let len = u16::from_be_bytes([attrs[i + 2], attrs[i + 3]]) as usize;
        let valor = attrs.get(i + 4..i + 4 + len)?;
        match tipo {
            XOR_MAPPED_ADDRESS => {
                if let Some(a) = ler_endereco(valor, Some(&transacao)) {
                    return Some((transacao, a));
                }
            }
            MAPPED_ADDRESS => mapeado = mapeado.or_else(|| ler_endereco(valor, None)),
            _ => {}
        }
        // Atributos vêm alinhados em 4 bytes.
        i += 4 + len.div_ceil(4) * 4;
    }
    mapeado.map(|a| (transacao, a))
}

/// Valor de (XOR-)MAPPED-ADDRESS: 0, família (1 = IPv4, 2 = IPv6), porta e IP.
fn ler_endereco(v: &[u8], xor: Option<&[u8; 12]>) -> Option<SocketAddr> {
    if v.len() < 4 {
        return None;
    }
    let cookie = COOKIE.to_be_bytes();
    let mut porta = u16::from_be_bytes([v[2], v[3]]);
    if xor.is_some() {
        porta ^= (COOKIE >> 16) as u16;
    }
    let ip = match v[1] {
        1 => {
            let b: [u8; 4] = v.get(4..8)?.try_into().ok()?;
            let b = if xor.is_some() { std::array::from_fn(|i| b[i] ^ cookie[i]) } else { b };
            IpAddr::V4(Ipv4Addr::from(b))
        }
        2 => {
            let b: [u8; 16] = v.get(4..20)?.try_into().ok()?;
            let b = match xor {
                Some(t) => {
                    let mut chave = [0u8; 16];
                    chave[..4].copy_from_slice(&cookie);
                    chave[4..].copy_from_slice(t);
                    std::array::from_fn(|i| b[i] ^ chave[i])
                }
                None => b,
            };
            IpAddr::V6(Ipv6Addr::from(b))
        }
        _ => return None,
    };
    Some(SocketAddr::new(ip, porta))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Monta uma resposta como a de um servidor de verdade.
    fn resposta(t: &[u8; 12], attrs: &[u8]) -> Vec<u8> {
        let mut r = vec![0x01, 0x01];
        r.extend_from_slice(&(attrs.len() as u16).to_be_bytes());
        r.extend_from_slice(&COOKIE.to_be_bytes());
        r.extend_from_slice(t);
        r.extend_from_slice(attrs);
        r
    }

    #[test]
    fn pedido_tem_o_formato_certo() {
        let t = [7u8; 12];
        let p = pedido(&t);
        assert_eq!(&p[..4], &[0, 1, 0, 0]);
        assert_eq!(&p[4..8], &[0x21, 0x12, 0xA4, 0x42]);
        assert_eq!(&p[8..], &t);
        assert!(e_stun(&p));
        assert!(!e_stun(&[0xC0; 20]), "pacote QUIC não é STUN");
    }

    #[test]
    fn le_xor_mapped_ipv4() {
        // 203.0.113.5:54321 com XOR do cookie.
        let t = [1u8; 12];
        let porta = 54321u16 ^ 0x2112;
        let ip = [203 ^ 0x21, 0 ^ 0x12, 113 ^ 0xA4, 5 ^ 0x42];
        let mut attr = vec![0x00, 0x20, 0x00, 0x08, 0x00, 0x01];
        attr.extend_from_slice(&porta.to_be_bytes());
        attr.extend_from_slice(&ip);
        let (tt, a) = ler_resposta(&resposta(&t, &attr)).unwrap();
        assert_eq!(tt, t);
        assert_eq!(a, "203.0.113.5:54321".parse().unwrap());
    }

    #[test]
    fn le_xor_mapped_ipv6_e_mapped_antigo() {
        let t: [u8; 12] = std::array::from_fn(|i| i as u8);
        let alvo: Ipv6Addr = "2001:db8::1234".parse().unwrap();
        let mut chave = [0u8; 16];
        chave[..4].copy_from_slice(&COOKIE.to_be_bytes());
        chave[4..].copy_from_slice(&t);
        let ip: [u8; 16] = std::array::from_fn(|i| alvo.octets()[i] ^ chave[i]);
        let mut attr = vec![0x00, 0x20, 0x00, 0x14, 0x00, 0x02];
        attr.extend_from_slice(&(443u16 ^ 0x2112).to_be_bytes());
        attr.extend_from_slice(&ip);
        assert_eq!(ler_resposta(&resposta(&t, &attr)).unwrap().1, SocketAddr::new(alvo.into(), 443));

        // Só MAPPED-ADDRESS (sem XOR), depois de um atributo desconhecido com tamanho ímpar (padding).
        let mut attr = vec![0x80, 0x22, 0x00, 0x03, b'a', b'b', b'c', 0x00];
        attr.extend_from_slice(&[0x00, 0x01, 0x00, 0x08, 0x00, 0x01, 0x1F, 0x90, 10, 0, 0, 7]);
        assert_eq!(ler_resposta(&resposta(&t, &attr)).unwrap().1, "10.0.0.7:8080".parse().unwrap());
    }

    #[test]
    fn recusa_lixo() {
        assert!(ler_resposta(&[]).is_none());
        assert!(ler_resposta(&pedido(&[0; 12])).is_none(), "pedido não é resposta");
        let t = [0u8; 12];
        assert!(ler_resposta(&resposta(&t, &[0x00, 0x20, 0x00, 0x08, 0x00])).is_none(), "atributo cortado");
    }
}
