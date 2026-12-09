//! Presença: o que o jogador está fazendo agora, para o Discord Rich Presence (IPC local) e,
//! quando a conta está ligada à API, para os amigos.
//!
//! Onde está dentro do jogo vem de `<instância>/ligeirinho/estado.json`, gravado pelo mod
//! (contrato em client/docs/contrato-launcher.md, seção 1). Instâncias sem o mod mostram só
//! "Jogando".

use std::sync::mpsc;
use std::time::Duration;

use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity};
use serde::Deserialize;

/// Id do aplicativo no Discord Developer Portal, fixado na compilação. Sem ele, o Rich Presence fica desligado.
pub const DISCORD_ID: Option<&str> = option_env!("LIGEIRINHO_DISCORD_ID");

/// Link do botão "Baixar o Ligeirinho" (a CI passa a variável vazia quando não está definida).
fn site() -> &'static str {
    option_env!("LIGEIRINHO_SITE_URL").filter(|u| u.starts_with("https://")).unwrap_or("https://github.com/VitorFerreiraCode/ligeirinho-launcher/releases")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Onde {
    Menu,
    UmJogador,
    Servidor(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Launcher,
    Jogando { instancia: String, desde_ms: i64, onde: Option<Onde> },
}

impl Estado {
    /// Status e servidor para a API de amigos.
    pub fn para_amigos(&self, mostrar_servidor: bool) -> (&'static str, Option<String>, Option<String>) {
        match self {
            Estado::Launcher => ("launcher", None, None),
            Estado::Jogando { instancia, onde, .. } => {
                let servidor = match onde {
                    Some(Onde::Servidor(s)) if mostrar_servidor => Some(s.clone()),
                    _ => None,
                };
                ("jogando", Some(instancia.clone()), servidor)
            }
        }
    }
}

#[derive(Deserialize)]
struct EstadoMod {
    onde: String,
    servidor: Option<String>,
}

/// Lê o `estado.json` do mod (None se não existir ou estiver inválido).
pub fn ler_estado_mod(pasta_instancia: &std::path::Path) -> Option<Onde> {
    let texto = std::fs::read_to_string(pasta_instancia.join("ligeirinho").join("estado.json")).ok()?;
    let e: EstadoMod = serde_json::from_str(&texto).ok()?;
    match e.onde.as_str() {
        "menu" => Some(Onde::Menu),
        "umJogador" => Some(Onde::UmJogador),
        "servidor" => {
            let s = e.servidor.filter(|s| servidor_valido(s))?;
            Some(Onde::Servidor(s))
        }
        _ => None,
    }
}

/// host[:porta] com caracteres comuns de domínio/IP (o texto vai para o Discord e para os amigos).
pub fn servidor_valido(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_' | '[' | ']'))
}

/// Textos do Discord: (detalhes, estado).
pub fn textos(e: &Estado, mostrar_servidor: bool) -> (String, Option<String>) {
    match e {
        Estado::Launcher => ("No launcher".into(), None),
        Estado::Jogando { instancia, onde, .. } => {
            let estado = match onde {
                Some(Onde::Menu) => Some("No menu".to_string()),
                Some(Onde::UmJogador) => Some("Um jogador".to_string()),
                Some(Onde::Servidor(s)) if mostrar_servidor => Some(format!("Em {s}")),
                Some(Onde::Servidor(_)) => Some("Em um servidor".to_string()),
                None => None,
            };
            (format!("Jogando {instancia}"), estado)
        }
    }
}

enum Pedido {
    Mostrar(Estado, bool),
    Limpar,
}

/// Fala com o Discord numa thread própria (o IPC é bloqueante). Se o Discord não estiver aberto,
/// tenta de novo a cada 20 s, sem incomodar ninguém.
pub struct Discord {
    tx: Option<mpsc::Sender<Pedido>>,
}

impl Discord {
    pub fn iniciar() -> Self {
        let Some(id) = DISCORD_ID.filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_digit())) else { return Self { tx: None } };
        let (tx, rx) = mpsc::channel::<Pedido>();
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || laco(id, rx))
            .map(|_| Self { tx: Some(tx) })
            .unwrap_or(Self { tx: None })
    }

    pub fn mostrar(&self, e: &Estado, mostrar_servidor: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Pedido::Mostrar(e.clone(), mostrar_servidor));
        }
    }

    pub fn limpar(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Pedido::Limpar);
        }
    }
}

fn laco(id: &str, rx: mpsc::Receiver<Pedido>) {
    let mut cliente: Option<DiscordIpcClient> = None;
    let mut ultimo: Option<Pedido> = None;
    loop {
        // Espera um pedido novo; sem pedido, acorda de tempos em tempos para reconectar.
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(p) => ultimo = Some(p),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // Junta pedidos acumulados: só o mais recente importa.
        while let Ok(p) = rx.try_recv() {
            ultimo = Some(p);
        }
        let Some(pedido) = &ultimo else { continue };
        if cliente.is_none() {
            let mut c = DiscordIpcClient::new(id);
            if c.connect().is_err() {
                continue;
            }
            cliente = Some(c);
        }
        let c = cliente.as_mut().unwrap();
        let ok = match pedido {
            Pedido::Limpar => c.clear_activity().is_ok(),
            Pedido::Mostrar(e, mostrar_servidor) => c.set_activity(atividade(e, *mostrar_servidor)).is_ok(),
        };
        if !ok {
            // Discord fechou: tenta de novo na próxima volta.
            let _ = c.close();
            cliente = None;
        }
    }
    if let Some(mut c) = cliente {
        let _ = c.clear_activity();
        let _ = c.close();
    }
}

fn atividade(e: &Estado, mostrar_servidor: bool) -> activity::Activity<'static> {
    let (detalhes, estado) = textos(e, mostrar_servidor);
    let mut a = activity::Activity::new()
        .details(detalhes)
        .assets(activity::Assets::new().large_image("logo").large_text("Ligeirinho"))
        .buttons(vec![activity::Button::new("Baixar o Ligeirinho", site())]);
    if let Some(s) = estado {
        a = a.state(s);
    }
    if let Estado::Jogando { desde_ms, .. } = e {
        a = a.timestamps(activity::Timestamps::new().start(*desde_ms));
    }
    a
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn textos_respeitam_mostrar_servidor() {
        let e = Estado::Jogando { instancia: "PvP clássico".into(), desde_ms: 0, onde: Some(Onde::Servidor("mc.exemplo.com".into())) };
        assert_eq!(textos(&e, true), ("Jogando PvP clássico".into(), Some("Em mc.exemplo.com".into())));
        assert_eq!(textos(&e, false).1, Some("Em um servidor".into()));
        assert_eq!(e.para_amigos(false), ("jogando", Some("PvP clássico".into()), None));
        assert_eq!(textos(&Estado::Launcher, true), ("No launcher".into(), None));
    }

    #[test]
    fn le_estado_do_mod() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("ligeirinho");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("estado.json"), r#"{"formato":1,"onde":"servidor","servidor":"mc.exemplo.com:25565","desde":1}"#).unwrap();
        assert_eq!(ler_estado_mod(d.path()), Some(Onde::Servidor("mc.exemplo.com:25565".into())));
        std::fs::write(p.join("estado.json"), r#"{"onde":"servidor","servidor":"<script>"}"#).unwrap();
        assert_eq!(ler_estado_mod(d.path()), None);
        std::fs::write(p.join("estado.json"), r#"{"onde":"menu"}"#).unwrap();
        assert_eq!(ler_estado_mod(d.path()), Some(Onde::Menu));
    }
}
