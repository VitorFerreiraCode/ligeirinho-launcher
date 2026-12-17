//! Este computador para a API do Ligeirinho (decisão 0024): até 2 computadores por conta e um
//! só ativo por vez. O id é aleatório, criado na primeira vez e guardado em
//! `dispositivo-ligeirinho.json`; o nome é o do computador (aparece na lista para desconectar).

use std::path::Path;
use std::sync::Mutex;

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::contas::Contas;
use crate::cosmeticos::Cosmeticos as Api;
use crate::Resultado;

const ARQUIVO: &str = "dispositivo-ligeirinho.json";
/// Cabeçalho com o id deste computador nas chamadas de conta e de tester.
pub(crate) const CABECALHO: &str = "X-Ligeirinho-Dispositivo";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Dispositivo {
    pub id: String,
    pub nome: String,
}

fn id_valido(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) && id != "0".repeat(32)
}

/// O deste computador. Cria o id se ainda não existir (ou se o arquivo estiver estragado).
pub fn deste(raiz: &Path) -> Dispositivo {
    #[derive(Serialize, Deserialize)]
    struct Guardado {
        id: String,
    }
    let caminho = raiz.join(ARQUIVO);
    let id = crate::arquivos::ler_json::<Guardado>(&caminho)
        .map(|g| g.id)
        .filter(|id| id_valido(id))
        .unwrap_or_else(|| {
            let id = uuid::Uuid::new_v4().simple().to_string();
            let _ = std::fs::create_dir_all(raiz);
            let _ = std::fs::write(&caminho, serde_json::to_vec(&Guardado { id: id.clone() }).unwrap_or_default());
            id
        });
    #[cfg(target_os = "windows")]
    let sistema = "Windows";
    #[cfg(target_os = "macos")]
    let sistema = "macOS";
    #[cfg(target_os = "linux")]
    let sistema = "Linux";
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let sistema = "Computador";
    let nome = format!("{sistema} · {}", &id[..6]);
    Dispositivo { id, nome }
}

/// Um computador da conta, como a API devolve (datas ausentes viram `None`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Remoto {
    pub id: String,
    pub nome: String,
    pub desde: Option<String>,
    pub visto_em: Option<String>,
    /// É este computador.
    #[serde(default)]
    pub este: bool,
}

/// Por que a API está desligada neste computador.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Bloqueio {
    /// Outro computador entrou depois: este não entra de novo sozinho.
    OutroComputador,
    /// Computador novo com o limite cheio: escolher qual desconectar.
    Limite { dispositivos: Vec<RemotoResumo> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RemotoResumo {
    pub id: String,
    pub nome: String,
    pub visto_em: Option<String>,
}

/// Estado do login compartilhado entre os clientes da API (cosméticos e amigos).
#[derive(Debug, Default)]
pub struct SessaoApi {
    dispositivo: Option<Dispositivo>,
    substituir: Mutex<Option<String>>,
    bloqueio: Mutex<Option<Bloqueio>>,
}

impl SessaoApi {
    pub fn new(dispositivo: Dispositivo) -> Self {
        Self { dispositivo: Some(dispositivo), ..Default::default() }
    }
    pub fn dispositivo(&self) -> Option<&Dispositivo> {
        self.dispositivo.as_ref()
    }
    pub fn bloqueio(&self) -> Option<Bloqueio> {
        self.bloqueio.lock().ok().and_then(|b| b.clone())
    }
    pub(crate) fn bloquear(&self, b: Bloqueio) {
        if let Ok(mut g) = self.bloqueio.lock() {
            *g = Some(b);
        }
    }
    /// O jogador pediu para usar aqui (talvez desconectando outro): libera o próximo login.
    pub(crate) fn liberar(&self, substituir: Option<String>) {
        if let Ok(mut g) = self.bloqueio.lock() {
            *g = None;
        }
        if let Ok(mut s) = self.substituir.lock() {
            *s = substituir.filter(|id| id_valido(id));
        }
    }
    /// Campos que vão no corpo do login.
    pub(crate) fn corpo_login(&self) -> serde_json::Value {
        let substituir = self.substituir.lock().ok().and_then(|mut s| s.take());
        serde_json::json!({ "dispositivo": self.dispositivo, "substituir": substituir })
    }
}

pub const MSG_OUTRO_COMPUTADOR: &str =
    "Sua conta do Ligeirinho está em uso em outro computador. Para usar aqui, clique em \"Usar neste computador\".";

pub async fn listar(api: &Api, contas: &Contas) -> Resultado<serde_json::Value> {
    crate::api::api_get(api, contas, "/v1/eu/dispositivos").await
}

pub async fn desconectar(api: &Api, contas: &Contas, id: &str) -> Resultado<()> {
    if !id_valido(id) {
        return Err(crate::Erro::Api("Computador inválido.".into()));
    }
    crate::api::api_acao(api, contas, Method::DELETE, &format!("/v1/eu/dispositivos/{id}"), None).await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cria_e_mantem_o_id() {
        let pasta = std::env::temp_dir().join(format!("ligeirinho-disp-{}", uuid::Uuid::new_v4().simple()));
        let a = deste(&pasta);
        assert!(id_valido(&a.id));
        assert_eq!(deste(&pasta).id, a.id);
        std::fs::write(pasta.join(ARQUIVO), b"{\"id\":\"lixo\"}").unwrap();
        let b = deste(&pasta);
        assert!(id_valido(&b.id) && b.id != a.id);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn substituir_vale_uma_vez() {
        let s = SessaoApi::new(Dispositivo { id: "a".repeat(32), nome: "PC".into() });
        s.bloquear(Bloqueio::OutroComputador);
        s.liberar(Some("b".repeat(32)));
        assert!(s.bloqueio().is_none());
        assert_eq!(s.corpo_login()["substituir"], "b".repeat(32));
        assert!(s.corpo_login()["substituir"].is_null());
        assert_eq!(s.corpo_login()["dispositivo"]["nome"], "PC");
    }
}
