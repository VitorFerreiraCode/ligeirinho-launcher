//! Amigos e presença (contrato em client/docs/api.md, seção "Amigos e presença").
//! Usa o mesmo login da API que os cosméticos (desafio da Mojang).

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::contas::Contas;
use crate::cosmeticos::Cosmeticos as Api;
use crate::{Erro, Resultado};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Amigo {
    pub uuid: String,
    pub nome: String,
    pub online: bool,
    pub status: Option<String>,
    pub instancia: Option<String>,
    pub servidor: Option<String>,
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pedido {
    pub uuid: String,
    pub nome: String,
    pub em: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListaAmigos {
    pub amigos: Vec<Amigo>,
    pub recebidos: Vec<Pedido>,
    pub enviados: Vec<Pedido>,
}

/// Nick do Minecraft: 3 a 16 letras, números ou _.
pub fn nick_valido(n: &str) -> bool {
    (3..=16).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// UUID sem hífen, em minúsculas.
fn uuid_valido(u: &str) -> bool {
    u.len() == 32 && u.chars().all(|c| c.is_ascii_hexdigit())
}

fn checar_uuid(u: &str) -> Resultado<()> {
    if uuid_valido(u) { Ok(()) } else { Err(Erro::Api("Jogador inválido.".into())) }
}

pub async fn listar(api: &Api, contas: &Contas) -> Resultado<ListaAmigos> {
    api.chamar(contas, Method::GET, "/v1/amigos", None).await
}

pub async fn pedir(api: &Api, contas: &Contas, nome: &str) -> Resultado<()> {
    let nome = nome.trim();
    if !nick_valido(nome) {
        return Err(Erro::Api("Digite o nick do Minecraft do seu amigo (3 a 16 letras, números ou _).".into()));
    }
    api.chamar::<serde_json::Value>(contas, Method::POST, "/v1/amigos/pedidos", Some(serde_json::json!({ "nome": nome }))).await.map(|_| ())
}

pub async fn aceitar(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::POST, &format!("/v1/amigos/pedidos/{uuid}/aceitar"), None).await.map(|_| ())
}

pub async fn recusar(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::POST, &format!("/v1/amigos/pedidos/{uuid}/recusar"), None).await.map(|_| ())
}

pub async fn remover(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::DELETE, &format!("/v1/amigos/{uuid}"), None).await.map(|_| ())
}

/// LGPD: tudo o que a nuvem guarda sobre a conta (jogador, amizades, pedidos, presença).
pub async fn meus_dados(api: &Api, contas: &Contas) -> Resultado<serde_json::Value> {
    api.chamar(contas, Method::GET, "/v1/eu/dados", None).await
}

/// LGPD: apaga a conta na nuvem, com amizades, pedidos e presença.
pub async fn apagar_meus_dados(api: &Api, contas: &Contas) -> Resultado<()> {
    api.chamar::<serde_json::Value>(contas, Method::DELETE, "/v1/eu", None).await.map(|_| ())
}

/// Avisa a API do que o jogador está fazendo (vale 90 s; o launcher manda a cada 30 s).
pub async fn presenca(api: &Api, contas: &Contas, status: &str, instancia: Option<&str>, servidor: Option<&str>, mostrar_servidor: bool) -> Resultado<()> {
    let corpo = serde_json::json!({ "status": status, "instancia": instancia, "servidor": servidor, "mostrarServidor": mostrar_servidor });
    api.chamar::<serde_json::Value>(contas, Method::PUT, "/v1/eu/presenca", Some(corpo)).await.map(|_| ())
}

pub async fn sair(api: &Api, contas: &Contas) -> Resultado<()> {
    api.chamar::<serde_json::Value>(contas, Method::DELETE, "/v1/eu/presenca", None).await.map(|_| ())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn valida_nick_e_uuid() {
        assert!(nick_valido("Steve_PvP"));
        assert!(!nick_valido("ab"));
        assert!(!nick_valido("nome com espaço"));
        assert!(!nick_valido("../../x"));
        assert!(uuid_valido("0123456789abcdef0123456789abcdef"));
        assert!(!uuid_valido("../aceitar"));
    }
}
