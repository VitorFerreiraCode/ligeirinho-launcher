//! Cliente HTTP compartilhado.

use std::time::Duration;

pub fn cliente() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("LigeirinhoLauncher/", env!("CARGO_PKG_VERSION"), " (+https://github.com/VitorFerreiraCode/ligeirinho-launcher)"))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .expect("cliente HTTP")
}

pub async fn json<T: serde::de::DeserializeOwned>(http: &reqwest::Client, url: &str) -> crate::Resultado<T> {
    let erro_rede = |fonte| crate::Erro::Rede { url: url.to_string(), fonte };
    let bytes = http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(erro_rede)?.bytes().await.map_err(erro_rede)?;
    serde_json::from_slice(&bytes).map_err(|fonte| crate::Erro::Json { url: url.to_string(), fonte })
}

/// Envia `pedido` (já montado para `url`) e lê a resposta como JSON. Falha de rede, status de
/// erro ou corpo inválido viram `Erro::Rede`.
pub async fn enviar_json<T: serde::de::DeserializeOwned>(pedido: reqwest::RequestBuilder, url: &str) -> crate::Resultado<T> {
    let erro_rede = |fonte| crate::Erro::Rede { url: url.to_string(), fonte };
    pedido.send().await.and_then(|r| r.error_for_status()).map_err(erro_rede)?.json().await.map_err(erro_rede)
}
