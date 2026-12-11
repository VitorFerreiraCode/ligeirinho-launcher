//! Servidores: lista (destaques + os salvos pelo jogador) e ping pelo protocolo do jogo.
//!
//! O ping é o "Server List Ping" que a tela Multijogador usa: handshake (estado 1) + pedido de
//! status, resposta em JSON com jogadores, versão, MOTD e ícone. Funciona com servidores de
//! 1.7 em diante e com proxies (BungeeCord, Velocity). O endereço segue o registro SRV
//! `_minecraft._tcp` quando não tem porta, como o jogo faz.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{Erro, Resultado};

const ARQUIVO: &str = "servidores-ligeirinho.json";
const PORTA: u16 = 25565;
const ESPERA: Duration = Duration::from_secs(5);
/// Resposta de status maior que isso não é de servidor de Minecraft.
const MAX_RESPOSTA: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Servidor {
    pub nome: String,
    pub endereco: String,
    /// Versão que o servidor pede ("1.8.9"); o launcher sugere a instância que bate.
    #[serde(default)]
    pub versao: Option<String>,
    /// Da lista do Ligeirinho (não dá para apagar, só esconder).
    #[serde(default)]
    pub destaque: bool,
}

/// Servidores brasileiros da lista do Ligeirinho. Só entram os que aceitam conta original.
/// A lista oficial vai sair da nuvem (painel do Ligeirinho); esta é a de fábrica.
pub fn destaques() -> Vec<Servidor> {
    [("Mush", "mush.com.br", "1.8.9")]
        .into_iter()
        .map(|(n, e, v)| Servidor { nome: n.into(), endereco: e.into(), versao: Some(v.into()), destaque: true })
        .collect()
}

fn caminho(dados: &Path) -> PathBuf {
    dados.join(ARQUIVO)
}

pub fn salvos(dados: &Path) -> Vec<Servidor> {
    std::fs::read(caminho(dados)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar(dados: &Path, lista: &[Servidor]) -> Resultado<()> {
    std::fs::create_dir_all(dados).map_err(|e| Erro::io(dados, e))?;
    let c = caminho(dados);
    let tmp = c.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(lista).expect("json")).map_err(|e| Erro::io(&tmp, e))?;
    std::fs::rename(&tmp, &c).map_err(|e| Erro::io(&c, e))
}

/// Destaques primeiro, depois os do jogador.
pub fn listar(dados: &Path) -> Vec<Servidor> {
    let mut l = destaques();
    l.extend(salvos(dados));
    l
}

/// "host", "host:porta" ou "[::1]:porta". Só confere o formato; quem diz se existe é o ping.
pub fn validar_endereco(endereco: &str) -> Resultado<(String, Option<u16>)> {
    let e = endereco.trim();
    let invalido = || Erro::Validacao(format!("Endereço inválido: {e}"));
    if e.is_empty() || e.len() > 253 || e.contains(['/', ' ', '@']) {
        return Err(invalido());
    }
    let (host, porta) = if let Some(resto) = e.strip_prefix('[') {
        let (h, p) = resto.split_once(']').ok_or_else(invalido)?;
        (h.to_string(), p.strip_prefix(':').map(|p| p.parse::<u16>().map_err(|_| invalido())).transpose()?)
    } else {
        match e.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h.to_string(), Some(p.parse::<u16>().map_err(|_| invalido())?)),
            _ => (e.to_string(), None),
        }
    };
    if host.is_empty() || porta == Some(0) {
        return Err(invalido());
    }
    Ok((host.to_ascii_lowercase(), porta))
}

pub fn adicionar(dados: &Path, nome: &str, endereco: &str) -> Resultado<Servidor> {
    validar_endereco(endereco)?;
    let nome = nome.trim();
    if nome.is_empty() || nome.chars().count() > 40 {
        return Err(Erro::Validacao("O nome precisa ter de 1 a 40 caracteres.".into()));
    }
    let mut l = salvos(dados);
    let e = endereco.trim().to_ascii_lowercase();
    if l.iter().chain(destaques().iter()).any(|s| s.endereco.eq_ignore_ascii_case(&e)) {
        return Err(Erro::Validacao("Esse servidor já está na lista.".into()));
    }
    let s = Servidor { nome: nome.into(), endereco: e, versao: None, destaque: false };
    l.push(s.clone());
    gravar(dados, &l)?;
    Ok(s)
}

pub fn remover(dados: &Path, endereco: &str) -> Resultado<()> {
    let mut l = salvos(dados);
    l.retain(|s| !s.endereco.eq_ignore_ascii_case(endereco));
    gravar(dados, &l)
}

/// Troca nome e/ou endereço de um servidor salvo (o endereço novo não pode repetir outro).
pub fn editar(dados: &Path, endereco: &str, nome: &str, novo_endereco: &str) -> Resultado<Servidor> {
    validar_endereco(novo_endereco)?;
    let nome = nome.trim();
    if nome.is_empty() || nome.chars().count() > 40 {
        return Err(Erro::Validacao("O nome precisa ter de 1 a 40 caracteres.".into()));
    }
    let novo = novo_endereco.trim().to_ascii_lowercase();
    let mut l = salvos(dados);
    let pos = l.iter().position(|s| s.endereco.eq_ignore_ascii_case(endereco)).ok_or_else(|| Erro::Validacao("Servidor não encontrado.".into()))?;
    let repetido = l.iter().enumerate().any(|(i, s)| i != pos && s.endereco.eq_ignore_ascii_case(&novo)) || destaques().iter().any(|s| s.endereco.eq_ignore_ascii_case(&novo));
    if repetido {
        return Err(Erro::Validacao("Esse servidor já está na lista.".into()));
    }
    l[pos].nome = nome.into();
    l[pos].endereco = novo;
    let s = l[pos].clone();
    gravar(dados, &l)?;
    Ok(s)
}

/// Sobe (`delta` < 0) ou desce (`delta` > 0) um servidor salvo na lista.
pub fn mover(dados: &Path, endereco: &str, delta: i32) -> Resultado<()> {
    let mut l = salvos(dados);
    let Some(pos) = l.iter().position(|s| s.endereco.eq_ignore_ascii_case(endereco)) else {
        return Ok(());
    };
    let destino = (pos as i64 + delta as i64).clamp(0, l.len() as i64 - 1) as usize;
    let s = l.remove(pos);
    l.insert(destino, s);
    gravar(dados, &l)
}

// --- Último servidor jogado ---------------------------------------------------

const ULTIMO: &str = "ultimo-servidor-ligeirinho.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Ultimo {
    pub endereco: String,
    /// Id da instância em que jogou.
    pub instancia: String,
    pub em: String,
}

/// Guarda onde o jogador entrou por último (pelo "Entrar" do launcher ou pelo aviso do mod).
pub fn registrar_ultimo(dados: &Path, endereco: &str, instancia: &str) -> Resultado<()> {
    validar_endereco(endereco)?;
    let u = Ultimo { endereco: endereco.trim().to_ascii_lowercase(), instancia: instancia.into(), em: chrono::Utc::now().to_rfc3339() };
    std::fs::create_dir_all(dados).map_err(|e| Erro::io(dados, e))?;
    let c = dados.join(ULTIMO);
    std::fs::write(&c, serde_json::to_vec(&u).expect("json")).map_err(|e| Erro::io(&c, e))
}

pub fn ultimo(dados: &Path) -> Option<Ultimo> {
    std::fs::read(dados.join(ULTIMO)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

// --- Endereço (SRV) -------------------------------------------------------------

/// Para onde conectar: com porta, direto; sem porta, o SRV `_minecraft._tcp` ou a 25565.
pub async fn resolver(endereco: &str) -> Resultado<(String, u16)> {
    let (host, porta) = validar_endereco(endereco)?;
    if let Some(p) = porta {
        return Ok((host, p));
    }
    if host.parse::<std::net::IpAddr>().is_err()
        && let Ok(r) = hickory_resolver::TokioResolver::builder_tokio().and_then(|b| b.build())
        && let Ok(Ok(l)) = tokio::time::timeout(ESPERA, r.srv_lookup(format!("_minecraft._tcp.{host}."))).await
        && let Some(srv) = l.answers().iter().find_map(|r| match &r.data {
            hickory_resolver::proto::rr::RData::SRV(s) => Some(s.clone()),
            _ => None,
        })
    {
        return Ok((srv.target.to_utf8().trim_end_matches('.').to_string(), srv.port));
    }
    Ok((host, PORTA))
}

// --- Ping ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub online: u32,
    pub max: u32,
    pub versao: String,
    /// MOTD em texto puro (sem códigos de cor).
    pub motd: String,
    pub latencia_ms: u32,
    /// `data:image/png;base64,...` (64×64), quando o servidor manda.
    pub icone: Option<String>,
}

fn varint(mut v: i32, saida: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            b |= 0x80;
        }
        saida.push(b);
        if v == 0 {
            break;
        }
    }
}

async fn ler_varint(s: &mut TcpStream) -> Resultado<i32> {
    let mut v: i32 = 0;
    for i in 0..5 {
        let b = s.read_u8().await.map_err(|_| Erro::Validacao("O servidor fechou a conexão.".into()))?;
        v |= ((b & 0x7f) as i32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(Erro::Validacao("Resposta inválida do servidor.".into()))
}

fn pacote(id: u8, corpo: &[u8]) -> Vec<u8> {
    let mut dentro = vec![id];
    dentro.extend_from_slice(corpo);
    let mut p = Vec::new();
    varint(dentro.len() as i32, &mut p);
    p.extend(dentro);
    p
}

/// Junta o texto de um componente de chat (string, `{text, extra}` ou lista), sem `§x`.
fn texto_chat(v: &serde_json::Value) -> String {
    let mut s = String::new();
    fn juntar(v: &serde_json::Value, s: &mut String) {
        match v {
            serde_json::Value::String(t) => s.push_str(t),
            serde_json::Value::Array(l) => l.iter().for_each(|x| juntar(x, s)),
            serde_json::Value::Object(o) => {
                if let Some(t) = o.get("text") {
                    juntar(t, s);
                }
                if let Some(e) = o.get("extra") {
                    juntar(e, s);
                }
            }
            _ => {}
        }
    }
    juntar(v, &mut s);
    let mut limpo = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        if x == '§' {
            c.next();
        } else {
            limpo.push(x);
        }
    }
    limpo.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn ler_status(json: &serde_json::Value, latencia_ms: u32) -> Status {
    let n = |p: &str| json.pointer(p).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    Status {
        online: n("/players/online"),
        max: n("/players/max"),
        versao: texto_chat(json.pointer("/version/name").unwrap_or(&serde_json::Value::Null)),
        motd: texto_chat(json.get("description").unwrap_or(&serde_json::Value::Null)),
        latencia_ms,
        icone: json.get("favicon").and_then(|f| f.as_str()).filter(|f| f.starts_with("data:image/png;base64,")).map(str::to_string),
    }
}

async fn ping_em(host_original: &str, destino: (String, u16)) -> Resultado<Status> {
    let mut s = TcpStream::connect((destino.0.as_str(), destino.1)).await.map_err(|_| Erro::Validacao("Servidor fora do ar ou endereço errado.".into()))?;
    let _ = s.set_nodelay(true);
    let mut corpo = Vec::new();
    varint(47, &mut corpo); // versão do protocolo: para status, qualquer uma serve
    varint(host_original.len() as i32, &mut corpo);
    corpo.extend_from_slice(host_original.as_bytes());
    corpo.extend_from_slice(&destino.1.to_be_bytes());
    varint(1, &mut corpo); // próximo estado: status
    let mut envio = pacote(0x00, &corpo);
    envio.extend(pacote(0x00, &[]));
    let inicio = Instant::now();
    s.write_all(&envio).await.map_err(|_| Erro::Validacao("O servidor fechou a conexão.".into()))?;
    let tamanho = ler_varint(&mut s).await?;
    let latencia = inicio.elapsed().as_millis().min(u32::MAX as u128) as u32;
    let id = ler_varint(&mut s).await?;
    let len = ler_varint(&mut s).await?;
    if id != 0 || tamanho <= 0 || len <= 0 || len as usize > MAX_RESPOSTA {
        return Err(Erro::Validacao("Resposta inválida do servidor.".into()));
    }
    let mut b = vec![0u8; len as usize];
    s.read_exact(&mut b).await.map_err(|_| Erro::Validacao("O servidor fechou a conexão.".into()))?;
    let json: serde_json::Value = serde_json::from_slice(&b).map_err(|_| Erro::Validacao("Resposta inválida do servidor.".into()))?;
    Ok(ler_status(&json, latencia))
}

/// Jogadores, versão, MOTD, ícone e latência. Desiste em 5 s.
pub async fn ping(endereco: &str) -> Resultado<Status> {
    let (host, _) = validar_endereco(endereco)?;
    let destino = resolver(endereco).await?;
    tokio::time::timeout(ESPERA, ping_em(&host, destino))
        .await
        .map_err(|_| Erro::Validacao("O servidor demorou demais para responder.".into()))?
}

#[cfg(test)]
mod testes {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn entende_enderecos() {
        assert_eq!(validar_endereco("Mush.com.br").unwrap(), ("mush.com.br".into(), None));
        assert_eq!(validar_endereco("1.2.3.4:25566").unwrap(), ("1.2.3.4".into(), Some(25566)));
        assert_eq!(validar_endereco("[::1]:25565").unwrap(), ("::1".into(), Some(25565)));
        assert!(validar_endereco("").is_err());
        assert!(validar_endereco("a:0").is_err());
        assert!(validar_endereco("http://x").is_err());
        assert!(validar_endereco("a:99999").is_err());
    }

    #[test]
    fn motd_sem_cores() {
        let v: serde_json::Value = serde_json::json!({ "text": "", "extra": [{ "text": "§aMush " }, "§lPvP\n  rede brasileira "] });
        assert_eq!(texto_chat(&v), "Mush PvP\nrede brasileira");
        assert_eq!(texto_chat(&serde_json::json!("§cOi")), "Oi");
    }

    #[test]
    fn salva_e_nao_repete() {
        let d = tempfile::tempdir().unwrap();
        adicionar(d.path(), "Amigos", "meu.servidor.com:25570").unwrap();
        assert!(adicionar(d.path(), "De novo", "MEU.servidor.com:25570").is_err());
        assert!(adicionar(d.path(), "Mush 2", "mush.com.br").is_err());
        assert_eq!(listar(d.path()).len(), destaques().len() + 1);
        adicionar(d.path(), "Outro", "outro.com").unwrap();
        mover(d.path(), "outro.com", -1).unwrap();
        assert_eq!(salvos(d.path())[0].endereco, "outro.com");
        editar(d.path(), "outro.com", "Outro 2", "outro2.com").unwrap();
        assert!(editar(d.path(), "outro2.com", "X", "meu.servidor.com:25570").is_err());
        remover(d.path(), "outro2.com").unwrap();
        remover(d.path(), "meu.servidor.com:25570").unwrap();
        assert!(ultimo(d.path()).is_none());
        registrar_ultimo(d.path(), "Mush.com.br", "pvp-classico").unwrap();
        assert_eq!(ultimo(d.path()).map(|u| (u.endereco, u.instancia)), Some(("mush.com.br".into(), "pvp-classico".into())));
        assert!(salvos(d.path()).is_empty());
    }

    /// Servidor falso que responde o status como um de verdade.
    #[tokio::test]
    async fn ping_num_servidor_local() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            // handshake + pedido de status
            let n = ler_varint(&mut s).await.unwrap();
            let mut h = vec![0; n as usize];
            s.read_exact(&mut h).await.unwrap();
            assert_eq!(h[0], 0);
            assert_eq!(ler_varint(&mut s).await.unwrap(), 1);
            assert_eq!(s.read_u8().await.unwrap(), 0);
            let json = r#"{"version":{"name":"1.8.x","protocol":47},"players":{"max":100,"online":7},"description":{"text":"COR_aServidor de teste"}}"#.replace("COR_", "\u{a7}");
            let json = json.as_bytes();
            let mut corpo = Vec::new();
            varint(json.len() as i32, &mut corpo);
            corpo.extend_from_slice(json);
            s.write_all(&pacote(0, &corpo)).await.unwrap();
        });
        let st = ping(&format!("127.0.0.1:{porta}")).await.unwrap();
        assert_eq!((st.online, st.max, st.versao.as_str(), st.motd.as_str()), (7, 100, "1.8.x", "Servidor de teste"));
    }

    #[tokio::test]
    async fn porta_fechada_da_erro_claro() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = l.local_addr().unwrap().port();
        drop(l);
        assert!(ping(&format!("127.0.0.1:{porta}")).await.unwrap_err().to_string().contains("fora do ar"));
    }

    /// Rede de verdade: `cargo test -p ligeirinho-core -- --ignored ping_real`.
    #[tokio::test]
    #[ignore]
    async fn ping_real() {
        for s in destaques() {
            let r = ping(&s.endereco).await;
            println!("{} ({:?}) → {:?}", s.nome, resolver(&s.endereco).await, r.as_ref().map(|x| (x.online, x.max, &x.versao, x.latencia_ms)));
            assert!(r.is_ok(), "{} não respondeu", s.nome);
        }
    }
}
