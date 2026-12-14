//! Pedidos autenticados à API do Ligeirinho (amigos, dispositivos, premium).

use reqwest::Method;
use serde::de::DeserializeOwned;

use crate::Resultado;
use crate::contas::Contas;
use crate::cosmeticos::Cosmeticos;

/// `GET` autenticado na API do Ligeirinho.
pub(crate) async fn api_get<T: DeserializeOwned>(api: &Cosmeticos, contas: &Contas, caminho: &str) -> Resultado<T> {
    api.chamar(contas, Method::GET, caminho, None).await
}

/// Pedido autenticado em que a resposta não interessa, só o sucesso.
pub(crate) async fn api_acao(api: &Cosmeticos, contas: &Contas, metodo: Method, caminho: &str, corpo: Option<serde_json::Value>) -> Resultado<()> {
    api.chamar::<serde_json::Value>(contas, metodo, caminho, corpo).await.map(|_| ())
}
