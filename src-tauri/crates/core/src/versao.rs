//! Versão do launcher nas chamadas à API e a versão mínima que ela aceita.
//!
//! Todo pedido à API do Ligeirinho sai por [`EnviarApi::enviar_api`]: leva a versão no cabeçalho e,
//! num 426 (launcher desatualizado), avisa quem se registrou em [`ao_recusar`].

use std::future::Future;
use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::Resultado;

pub const CABECALHO: &str = "X-Ligeirinho-Versao";
pub const ATUAL: &str = env!("CARGO_PKG_VERSION");

static AO_RECUSAR: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Registra o que fazer quando a API recusa esta versão (uma vez, ao abrir o launcher).
pub fn ao_recusar(f: impl Fn() + Send + Sync + 'static) {
    let _ = AO_RECUSAR.set(Box::new(f));
}

pub trait EnviarApi {
    /// Envia para a API do Ligeirinho com a versão do launcher e repara no 426.
    fn enviar_api(self) -> impl Future<Output = reqwest::Result<reqwest::Response>> + Send;
}

impl EnviarApi for reqwest::RequestBuilder {
    async fn enviar_api(self) -> reqwest::Result<reqwest::Response> {
        let resp = self.header(CABECALHO, ATUAL).send().await?;
        if resp.status() == reqwest::StatusCode::UPGRADE_REQUIRED
            && let Some(f) = AO_RECUSAR.get()
        {
            f();
        }
        Ok(resp)
    }
}

/// Resposta de `GET /v1/launcher/minima`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Minima {
    #[serde(default, deserialize_with = "crate::conta::nulo")]
    pub minima: String,
    #[serde(default, deserialize_with = "crate::conta::nulo")]
    pub mensagem: String,
}

impl Minima {
    /// Esta versão é mais velha que a mínima. Compara só os números: a versão de teste da 1.0.4 vale
    /// como 1.0.4 (se a API discordar, o 426 dela decide).
    pub fn desatualizado(&self, atual: &str) -> bool {
        matches!((numeros(&self.minima), numeros(atual)), (Some(m), Some(a)) if a < m)
    }
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let base = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut n = [0; 3];
    for (i, p) in base.split('.').enumerate() {
        *n.get_mut(i)? = p.parse().ok()?;
    }
    Some(n)
}

pub async fn minima(http: &reqwest::Client, api: &str) -> Resultado<Minima> {
    let url = format!("{}/v1/launcher/minima", api.trim_end_matches('/'));
    let pedido = http.get(&url).header(CABECALHO, ATUAL).timeout(Duration::from_secs(20));
    crate::net::enviar_json(pedido, &url).await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn compara_com_a_minima() {
        let velho = |minima: &str, atual: &str| Minima { minima: minima.into(), ..Default::default() }.desatualizado(atual);
        assert!(velho("1.0.4", "1.0.3"));
        assert!(velho("1.10.0", "1.9.9"));
        assert!(velho("v2", "1.9.9-tester.3"));
        assert!(!velho("1.0.3", "1.0.3"));
        assert!(!velho("1.0.3", "1.0.3-tester.5"));
        // Sem mínima ou com lixo, ninguém fica de fora.
        assert!(!velho("", "1.0.3") && !velho("abc", "1.0.3") && !velho("1.2.3.4", "1.0.3"));
    }

    #[tokio::test]
    async fn manda_a_versao_e_avisa_no_426() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static AVISOS: AtomicUsize = AtomicUsize::new(0);
        ao_recusar(|| {
            AVISOS.fetch_add(1, Ordering::SeqCst);
        });
        let (api, h) = crate::conta::testes::servidor("426 Upgrade Required", r#"{"erro":"desatualizado","minima":"9.0.0"}"#).await;
        let r = reqwest::Client::new().get(&api).enviar_api().await.unwrap();
        assert_eq!(r.status(), 426);
        assert_eq!(AVISOS.load(Ordering::SeqCst), 1);
        let req = String::from_utf8(h.await.unwrap()).unwrap().to_lowercase();
        assert!(req.contains(&format!("x-ligeirinho-versao: {ATUAL}")), "{req}");
    }
}
