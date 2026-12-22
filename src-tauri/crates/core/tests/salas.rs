//! Salas LAN P2P de ponta a ponta em loopback, sem a API: anfitrião e convidado ligados direto e,
//! forçando, por um relay de teste em memória. Bytes TCP passam do "jogo" do convidado até o
//! "mundo LAN" do anfitrião e voltam.

use std::net::Ipv4Addr;
use std::time::Duration;

use ligeirinho_core::salas::socket::{endereco_relay, slot_do_relay};
use ligeirinho_core::salas::{Anfitriao, Convidado, Opcoes, PontaRelay, Via};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const LOOPBACK: Opcoes = Opcoes { apenas_loopback: true, stun: false };

/// "Mundo LAN" de mentira: devolve tudo o que recebe, em cada conexão.
async fn mundo_eco() -> u16 {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let porta = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let (mut r, mut w) = s.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    porta
}

/// Relay de teste: o que o anfitrião manda para a vaga 1 chega no convidado, e o contrário.
fn ligar_relay(mut anf: PontaRelay, mut conv: PontaRelay) {
    tokio::spawn(async move {
        loop {
            tokio::select! {
                d = anf.saida.recv() => {
                    let Some((para, dados)) = d else { return };
                    if slot_do_relay(para) == Some(1) { let _ = conv.entrada.send((endereco_relay(0), dados)).await; }
                }
                d = conv.saida.recv() => {
                    let Some((_, dados)) = d else { return };
                    let _ = anf.entrada.send((endereco_relay(1), dados)).await;
                }
            }
        }
    });
}

/// Manda `dados` pela porta local do convidado e confere que voltam iguais.
async fn conferir_eco(porta: u16, dados: &[u8]) {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, porta)).await.unwrap();
    let (mut r, mut w) = s.split();
    let enviar = async {
        w.write_all(dados).await.unwrap();
    };
    let mut volta = vec![0u8; dados.len()];
    let receber = async {
        r.read_exact(&mut volta).await.unwrap();
    };
    tokio::time::timeout(Duration::from_secs(20), async { tokio::join!(enviar, receber) }).await.expect("eco no tempo");
    assert!(volta == dados, "os bytes voltaram diferentes");
}

async fn montar(tempo_direto: Duration) -> (Anfitriao, Convidado) {
    let (anf, relay_anf) = Anfitriao::novo(LOOPBACK).await.unwrap();
    let (mut conv, relay_conv) = Convidado::novo(LOOPBACK).await.unwrap();
    conv.tempo_direto = tempo_direto;
    ligar_relay(relay_anf, relay_conv);
    anf.definir_porta(Some(mundo_eco().await));
    (anf, conv)
}

#[tokio::test]
async fn direto_em_loopback() {
    let (anf, conv) = montar(Duration::from_secs(3)).await;
    anf.admitir(1, "u", "Steve", conv.fp, conv.candidatos.clone());
    assert_eq!(conv.conectar(anf.fp, &anf.candidatos).await.unwrap(), Via::Direto);
    let porta = conv.abrir_portas("Sala de teste (Ligeirinho)").await.unwrap();
    conferir_eco(porta, b"\x10\x00handshake do minecraft").await;
    // Duas conexões do jogo ao mesmo tempo (o jogo e a lista de servidores).
    tokio::join!(conferir_eco(porta, &[7u8; 50_000]), conferir_eco(porta, &[9u8; 50_000]));
    let c = anf.convidados();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].via, Some(Via::Direto));
    assert!(c[0].ping_ms.is_some());
    assert_eq!(conv.estado().map(|e| e.0), Some(Via::Direto));
}

#[tokio::test]
async fn pelo_relay_quando_o_direto_falha() {
    // Sem procurar caminho direto: é o que acontece atrás de NAT simétrico ou CGNAT.
    let (anf, conv) = montar(Duration::ZERO).await;
    anf.admitir(1, "u", "Steve", conv.fp, Vec::new());
    assert_eq!(conv.conectar(anf.fp, &anf.candidatos).await.unwrap(), Via::Relay);
    let porta = conv.abrir_portas("Sala de teste (Ligeirinho)").await.unwrap();
    conferir_eco(porta, b"pelo relay").await;
    // Um chunk como o de um mundo carregando (vários datagramas, controle de fluxo do QUIC).
    let grande: Vec<u8> = (0..400_000u32).map(|i| (i % 251) as u8).collect();
    conferir_eco(porta, &grande).await;
    assert_eq!(anf.convidados()[0].via, Some(Via::Relay));
}

#[tokio::test]
async fn sem_entrar_pela_sala_o_anfitriao_recusa() {
    let (anf, conv) = montar(Duration::from_secs(2)).await;
    // O anfitrião não admitiu a impressão do convidado: TLS mútuo recusa, direto e pelo relay.
    assert!(conv.conectar(anf.fp, &anf.candidatos).await.is_err());
    assert!(anf.convidados().is_empty());
}

#[tokio::test]
async fn certificado_do_anfitriao_errado_nao_conecta() {
    let (anf, conv) = montar(Duration::from_secs(2)).await;
    anf.admitir(1, "u", "Steve", conv.fp, conv.candidatos.clone());
    // Alguém no meio do caminho (ou a API) trocou a impressão: o pin recusa.
    let outra = [0xAB; 32];
    assert!(conv.conectar(outra, &anf.candidatos).await.is_err());
}

#[tokio::test]
async fn expulsar_derruba_o_convidado() {
    let (anf, conv) = montar(Duration::from_secs(3)).await;
    anf.admitir(1, "u", "Steve", conv.fp, conv.candidatos.clone());
    conv.conectar(anf.fp, &anf.candidatos).await.unwrap();
    anf.remover(1);
    tokio::time::timeout(Duration::from_secs(5), conv.caiu()).await.expect("a conexão cai");
    assert!(conv.estado().is_none());
}

/// Login de desenvolvimento na API local (`DEV_LOGIN=1`).
async fn token_dev(base: &str, nome: &str) -> String {
    let r: serde_json::Value = reqwest::Client::new()
        .post(format!("{base}/v1/login/dev"))
        .json(&serde_json::json!({ "nome": nome }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    r["token"].as_str().expect("token do login dev").to_string()
}

fn api(base: &str, token: String) -> ligeirinho_core::salas::Api {
    ligeirinho_core::salas::Api { base: base.into(), token: std::sync::Arc::new(move |_| Box::pin(std::future::ready(Ok(token.clone())))) }
}

/// Pela API de verdade (sinalização e relay no WebSocket). Rode com a API local de pé:
/// `LIGEIRINHO_API_TESTE=http://127.0.0.1:8790 cargo test -p ligeirinho-core --test salas -- --ignored`.
#[tokio::test]
#[ignore = "precisa da API local com DEV_LOGIN=1 em LIGEIRINHO_API_TESTE"]
async fn de_ponta_a_ponta_pela_api() {
    use ligeirinho_core::amigos::PresencaInstancia;
    use ligeirinho_core::salas::sessao;
    let base = std::env::var("LIGEIRINHO_API_TESTE").unwrap_or_else(|_| "http://127.0.0.1:8790".into());
    for (tempo_direto, via) in [(Duration::from_secs(3), Via::Direto), (Duration::ZERO, Via::Relay)] {
        let instancia = PresencaInstancia { nome: "Survival".into(), icone: None, modpack: None, minecraft: "1.21.4".into(), loader: Some("fabric".into()) };
        let anf = sessao::abrir_com(api(&base, token_dev(&base, "AnfitriaoTeste").await), instancia, Some(mundo_eco().await), LOOPBACK).await.unwrap();
        let codigo = anf.estado().codigo;
        let resumo = sessao::olhar(&reqwest::Client::new(), &api(&base, token_dev(&base, "ConvidadoTeste").await), &codigo.to_lowercase()).await.unwrap();
        assert_eq!(resumo.dono.nome, "AnfitriaoTeste");
        assert_eq!(resumo.instancia.minecraft, "1.21.4");
        let conv = sessao::entrar_com(api(&base, token_dev(&base, "ConvidadoTeste").await), &codigo, LOOPBACK, Some(tempo_direto)).await.unwrap();
        let mut endereco = None;
        for _ in 0..100 {
            let e = conv.estado();
            if e.via.is_some() && e.endereco.is_some() {
                assert_eq!(e.via, Some(via));
                assert_eq!(e.dono.as_ref().map(|d| d.nome.as_str()), Some("AnfitriaoTeste"));
                endereco = e.endereco;
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let endereco = endereco.expect("o convidado conectou");
        let porta: u16 = endereco.rsplit_once(':').unwrap().1.parse().unwrap();
        conferir_eco(porta, &[42u8; 100_000]).await;
        let e = anf.estado();
        assert_eq!(e.convidados.len(), 1);
        assert_eq!(e.convidados[0].nome, "ConvidadoTeste");
        assert_eq!(e.convidados[0].via, Some(via));
        // O anfitrião fecha: o convidado vê a sala fechada.
        anf.sair().await;
        for _ in 0..50 {
            if conv.fechada() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(conv.fechada());
        assert_eq!(conv.estado().aviso.as_deref(), Some("O anfitrião fechou a sala."));
    }
}
