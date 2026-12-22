//! TLS 1.3 ponta a ponta da sala (dentro do QUIC). Cada lado gera um certificado autoassinado efêmero
//! e manda só a impressão digital (SHA-256 do certificado) pela sinalização autenticada da API:
//! - o convidado aceita apenas o certificado do anfitrião com aquela impressão (pin);
//! - o anfitrião aceita apenas convidados cuja impressão chegou pela sala (TLS mútuo).
//!
//! Nem a API nem quem estiver no meio do caminho (o relay incluso) consegue ler ou trocar os dados.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, Error as ErroTls, SignatureScheme};
use sha2::{Digest, Sha256};

use crate::{Erro, Resultado};

pub const ALPN: &[u8] = b"ligeirinho-sala/1";
/// Nome usado no handshake (o certificado é conferido pela impressão, não pelo nome).
pub const NOME: &str = "sala.ligeirinho";

pub type Impressao = [u8; 32];

pub fn impressao(cert: &[u8]) -> Impressao {
    Sha256::digest(cert).into()
}

pub fn impressao_hex(fp: &Impressao) -> String {
    hex::encode(fp)
}

pub fn ler_impressao(s: &str) -> Option<Impressao> {
    let b = hex::decode(s).ok()?;
    b.try_into().ok()
}

fn provedor() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

fn erro(e: impl std::fmt::Display) -> Erro {
    Erro::Sala(format!("Não deu para preparar a criptografia da sala ({e})."))
}

/// Certificado efêmero deste lado (vale só enquanto a sala existir).
pub struct Identidade {
    cert: CertificateDer<'static>,
    chave: Vec<u8>,
    pub fp: Impressao,
}

impl Identidade {
    pub fn nova() -> Resultado<Self> {
        let c = rcgen::generate_simple_self_signed(vec![NOME.to_string()]).map_err(erro)?;
        let cert = c.cert.der().clone();
        let fp = impressao(&cert);
        Ok(Self { cert, chave: c.signing_key.serialize_der(), fp })
    }

    fn chave(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.chave.clone()))
    }
}

/// Impressões aceitas pelo anfitrião (os convidados da sala agora).
pub type Permitidos = Arc<Mutex<HashSet<Impressao>>>;

/// Transporte: keep-alive curto (mantém o NAT aberto) e streams para várias conexões do jogo.
pub fn transporte(relay: bool) -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.keep_alive_interval(Some(Duration::from_secs(4)));
    t.max_idle_timeout(Some(Duration::from_secs(20).try_into().expect("tempo")));
    t.max_concurrent_bidi_streams(256u32.into());
    // Um stream unidirecional: as boas-vindas do anfitrião (ver `no.rs`).
    t.max_concurrent_uni_streams(1u32.into());
    if relay {
        // Pelo relay, datagramas pequenos e fixos (o WebSocket não tem MTU para descobrir).
        t.initial_mtu(1200);
        t.mtu_discovery_config(None);
    }
    Arc::new(t)
}

pub fn config_endpoint() -> quinn::EndpointConfig {
    let mut c = quinn::EndpointConfig::default();
    // Nunca apagar o bit fixo do QUIC: é por ele que o socket separa QUIC de STUN e sondas.
    c.grease_quic_bit(false);
    c
}

pub fn servidor(id: &Identidade, permitidos: Permitidos, relay: bool) -> Resultado<quinn::ServerConfig> {
    let prov = provedor();
    let verificador = Arc::new(VerificaConvidados { permitidos, prov: prov.clone() });
    let mut tls = rustls::ServerConfig::builder_with_provider(prov)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(erro)?
        .with_client_cert_verifier(verificador)
        .with_single_cert(vec![id.cert.clone()], id.chave())
        .map_err(erro)?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let mut c = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls).map_err(erro)?));
    c.transport_config(transporte(relay));
    Ok(c)
}

pub fn cliente(id: &Identidade, anfitriao: Impressao, relay: bool) -> Resultado<quinn::ClientConfig> {
    let prov = provedor();
    let mut tls = rustls::ClientConfig::builder_with_provider(prov.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(erro)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(FixaAnfitriao { fp: anfitriao, prov }))
        .with_client_auth_cert(vec![id.cert.clone()], id.chave())
        .map_err(erro)?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let mut c = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).map_err(erro)?));
    c.transport_config(transporte(relay));
    Ok(c)
}

/// Impressão do certificado do outro lado de uma conexão já aberta.
pub fn impressao_do_par(c: &quinn::Connection) -> Option<Impressao> {
    let id = c.peer_identity()?;
    let certs = id.downcast::<Vec<CertificateDer<'static>>>().ok()?;
    certs.first().map(|c| impressao(c))
}

fn assinatura_tls13(prov: &CryptoProvider, msg: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, ErroTls> {
    rustls::crypto::verify_tls13_signature(msg, cert, dss, &prov.signature_verification_algorithms)
}

#[derive(Debug)]
struct FixaAnfitriao {
    fp: Impressao,
    prov: Arc<CryptoProvider>,
}

impl ServerCertVerifier for FixaAnfitriao {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, ErroTls> {
        if impressao(cert) == self.fp {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(ErroTls::General("certificado do anfitrião não confere".into()))
        }
    }

    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, ErroTls> {
        Err(ErroTls::General("só TLS 1.3".into()))
    }

    fn verify_tls13_signature(&self, msg: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, ErroTls> {
        assinatura_tls13(&self.prov, msg, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.prov.signature_verification_algorithms.supported_schemes()
    }
}

#[derive(Debug)]
struct VerificaConvidados {
    permitidos: Permitidos,
    prov: Arc<CryptoProvider>,
}

impl ClientCertVerifier for VerificaConvidados {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn verify_client_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, ErroTls> {
        if self.permitidos.lock().unwrap().contains(&impressao(cert)) {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(ErroTls::General("convidado fora da sala".into()))
        }
    }

    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, ErroTls> {
        Err(ErroTls::General("só TLS 1.3".into()))
    }

    fn verify_tls13_signature(&self, msg: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, ErroTls> {
        assinatura_tls13(&self.prov, msg, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.prov.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn impressao_em_hex_vai_e_volta() {
        let id = Identidade::nova().unwrap();
        let hex = impressao_hex(&id.fp);
        assert_eq!(hex.len(), 64);
        assert_eq!(ler_impressao(&hex), Some(id.fp));
        assert_eq!(ler_impressao("abc"), None);
        assert_ne!(Identidade::nova().unwrap().fp, id.fp, "cada sala tem um certificado novo");
    }
}
