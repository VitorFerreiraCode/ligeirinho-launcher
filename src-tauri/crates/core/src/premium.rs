//! Premium por keys (decisão 0023; contrato em client/docs/api.md, seção "Premium").
//! Níveis: beta < vitalicia < dev < admin < owner. A key fica presa à conta do Minecraft (uuid);
//! e-mail opcional. Trocar só por key melhor.

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::contas::Contas;
use crate::cosmeticos::Cosmeticos as Api;
use crate::{Erro, Resultado};

pub const TIPOS: [&str; 5] = ["beta", "vitalicia", "dev", "admin", "owner"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Premium {
    /// None = sem Premium.
    pub tipo: Option<String>,
    /// Só o começo ("LIGE-ABCD-…"); a key inteira nunca volta da API.
    pub key: Option<String>,
    pub email: Option<String>,
    pub desde: Option<String>,
    pub expira_em: Option<String>,
}

/// Mesmas regras da API, para avisar antes de mandar: 16 caracteres sem 0/O/1/I/L, com ou sem traços.
pub fn normalizar_key(k: &str) -> Option<String> {
    const ALFABETO: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let s: String = k.to_uppercase().chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let s = s.strip_prefix("LIGE").unwrap_or(&s).to_string();
    (s.len() == 16 && s.chars().all(|c| ALFABETO.contains(c)))
        .then(|| format!("LIGE-{}-{}-{}-{}", &s[0..4], &s[4..8], &s[8..12], &s[12..16]))
}

fn email_valido(e: &str) -> bool {
    let Some((usuario, dominio)) = e.split_once('@') else { return false };
    !usuario.is_empty() && usuario.len() <= 64 && dominio.contains('.') && !dominio.starts_with('.') && !dominio.ends_with('.')
        && !e.chars().any(char::is_whitespace) && dominio.len() <= 200
}

pub async fn meu(api: &Api, contas: &Contas) -> Resultado<Premium> {
    api.chamar(contas, Method::GET, "/v1/eu/premium", None).await
}

pub async fn ativar(api: &Api, contas: &Contas, key: &str, email: &str) -> Resultado<Premium> {
    let key = normalizar_key(key).ok_or_else(|| Erro::Api("Essa key não existe. Confira se digitou certo (LIGE-XXXX-XXXX-XXXX-XXXX).".into()))?;
    // A key fica presa à conta do Minecraft (uuid do login). O e-mail é opcional, só para contato.
    let email = email.trim().to_lowercase();
    if !email.is_empty() && !email_valido(&email) {
        return Err(Erro::Api("Esse e-mail não parece válido. Ele é opcional: pode deixar em branco.".into()));
    }
    let email = (!email.is_empty()).then_some(email);
    api.chamar(contas, Method::POST, "/v1/eu/premium", Some(serde_json::json!({ "key": key, "email": email }))).await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza_a_key() {
        assert_eq!(normalizar_key("lige-tf8v-wwj5-wsgz-86pr").as_deref(), Some("LIGE-TF8V-WWJ5-WSGZ-86PR"));
        assert_eq!(normalizar_key(" TF8VWWJ5WSGZ86PR ").as_deref(), Some("LIGE-TF8V-WWJ5-WSGZ-86PR"));
        assert!(normalizar_key("LIGE-TF8V-WWJ5-WSGZ").is_none());
        assert!(normalizar_key("LIGE-0000-1111-OOOO-IIII").is_none());
    }

    #[test]
    fn confere_o_email() {
        assert!(email_valido("ana@exemplo.com"));
        assert!(!email_valido("ana@exemplo"));
        assert!(!email_valido("ana exemplo@x.com"));
        assert!(!email_valido("@x.com"));
    }
}
