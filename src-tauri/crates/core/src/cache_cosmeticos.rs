//! Cache em disco da tela de Cosméticos (`<dados>/salvos/`): o que já foi baixado aparece na hora e
//! é conferido depois, em segundo plano. Modelos e texturas guardam a ETag e o hash do conteúdo; as
//! miniaturas desenhadas pelo webview valem enquanto o modelo e a textura delas forem os mesmos.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::cosmeticos::{id_valido, Catalogo, Cosmeticos, Item, DOWNLOADS};
use crate::{salvos, Erro, Resultado};

/// Um arquivo guardado só volta a ser conferido com o servidor depois deste tempo (segundos).
const CONFERIR_APOS: i64 = 60 * 60;

/// Aumente quando o desenho das miniaturas mudar (`miniatura` em `app/lib/boneco.ts`).
const DESENHO: u32 = 1;

const MAX_MINIATURA: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Arquivo {
    etag: Option<String>,
    sha256: String,
    /// Quando o servidor confirmou este conteúdo (segundos Unix).
    conferido: i64,
    valor: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Miniatura {
    /// Do que ela foi desenhada (ver `origem_da_miniatura`).
    origem: String,
    sha256: String,
    valor: String,
}

fn hash(texto: &str) -> String {
    hex::encode(Sha256::digest(texto.as_bytes()))
}

fn chave_miniatura(id: &str) -> String {
    format!("miniatura-{id}")
}

/// O arquivo guardado; ausente, estragado ou com o conteúdo trocado vale como nada.
fn ler_arquivo(raiz: &Path, url: &str) -> Option<Arquivo> {
    salvos::ler::<Arquivo>(raiz, &salvos::chave_de_url(url)).filter(|a| hash(&a.valor) == a.sha256)
}

fn guardar(raiz: &Path, chave: &str, valor: &impl Serialize) {
    // Disco cheio ou sem permissão não derruba o que já chegou.
    if let Err(e) = salvos::gravar(raiz, chave, valor) {
        eprintln!("[cosméticos] não gravou {chave}: {e}");
    }
}

fn guardar_arquivo(raiz: &Path, url: &str, etag: Option<String>, valor: String) -> Arquivo {
    let a = Arquivo { etag, sha256: hash(&valor), conferido: chrono::Utc::now().timestamp(), valor };
    guardar(raiz, &salvos::chave_de_url(url), &a);
    a
}

/// Modelo ou textura: do disco, sem rede; só o que falta é baixado.
pub async fn arquivo(raiz: &Path, api: &Cosmeticos, url: &str) -> Resultado<String> {
    if let Some(a) = ler_arquivo(raiz, url) {
        return Ok(a.valor);
    }
    let novo = api.arquivo(url, None).await?.ok_or_else(|| Erro::Api("Arquivo de cosmético inválido.".into()))?;
    Ok(guardar_arquivo(raiz, url, novo.etag, novo.valor).valor)
}

/// Confere com o servidor os arquivos guardados há mais de uma hora, apaga os de itens que saíram do
/// catálogo e devolve as URLs que mudaram. Uma falha deixa o arquivo como está, para a próxima vez.
pub async fn conferir(raiz: &Path, api: &Cosmeticos, catalogo: &Catalogo) -> Vec<String> {
    conferir_ate(raiz, api, catalogo, chrono::Utc::now().timestamp() - CONFERIR_APOS).await
}

async fn conferir_ate(raiz: &Path, api: &Cosmeticos, catalogo: &Catalogo, limite: i64) -> Vec<String> {
    let urls: HashSet<String> = catalogo.itens.iter().flat_map(|i| i.modelo.iter().chain(&i.textura)).cloned().collect();
    salvos::manter_so(raiz, "arquivo-", &urls.iter().map(|u| salvos::chave_de_url(u)).collect());
    salvos::manter_so(raiz, "miniatura-", &catalogo.itens.iter().map(|i| chave_miniatura(&i.id)).collect());

    futures::stream::iter(urls)
        .map(|url| async move {
            let velho = ler_arquivo(raiz, &url).filter(|a| a.conferido <= limite)?;
            let (novo, mudou) = match api.arquivo(&url, velho.etag.as_deref()).await.ok()? {
                Some(n) => {
                    let mudou = n.valor != velho.valor;
                    (n, mudou)
                }
                None => (crate::cosmeticos::Baixado { etag: velho.etag, valor: velho.valor }, false),
            };
            guardar_arquivo(raiz, &url, novo.etag, novo.valor);
            mudou.then_some(url)
        })
        .buffer_unordered(DOWNLOADS)
        .filter_map(|u| async move { u })
        .collect()
        .await
}

/// Identifica o desenho de um item: muda com o tipo, o modelo ou a textura. `None` se falta um arquivo.
fn origem_da_miniatura(raiz: &Path, item: &Item) -> Option<String> {
    let mut partes = vec![DESENHO.to_string(), item.tipo.chave().to_string()];
    for url in item.modelo.iter().chain(&item.textura) {
        partes.push(ler_arquivo(raiz, url)?.sha256);
    }
    Some(hash(&partes.join("|")))
}

/// Miniaturas prontas (data URL) por id. A da insígnia é a própria textura.
pub fn miniaturas(raiz: &Path, catalogo: &Catalogo) -> HashMap<String, String> {
    let pronta = |i: &Item| {
        if i.modelo.is_none() {
            return ler_arquivo(raiz, i.textura.as_ref()?).map(|a| a.valor);
        }
        let m: Miniatura = salvos::ler(raiz, &chave_miniatura(&i.id))?;
        (hash(&m.valor) == m.sha256 && m.origem == origem_da_miniatura(raiz, i)?).then_some(m.valor)
    };
    catalogo.itens.iter().filter_map(|i| Some((i.id.clone(), pronta(i)?))).collect()
}

/// Guarda a miniatura que o webview desenhou para um item do catálogo.
pub fn guardar_miniatura(raiz: &Path, catalogo: &Catalogo, id: &str, valor: String) -> Resultado<()> {
    if !id_valido(id) || valor.len() > MAX_MINIATURA || !valor.starts_with("data:image/png;base64,") {
        return Err(Erro::Validacao("Miniatura inválida.".into()));
    }
    let origem = catalogo.itens.iter().find(|i| i.id == id).and_then(|i| origem_da_miniatura(raiz, i));
    match origem {
        Some(origem) => salvos::gravar(raiz, &chave_miniatura(id), &Miniatura { origem, sha256: hash(&valor), valor }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const PNG: &str = "data:image/png;base64,AAAA";

    /// Servidor de arquivos com ETag (o corpo é a própria ETag) e 304; guarda os status que respondeu.
    struct Servidor {
        base: String,
        versao: Arc<Mutex<String>>,
        respostas: Arc<Mutex<Vec<u16>>>,
    }

    impl Servidor {
        async fn novo(atraso: Duration) -> Self {
            let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let base = format!("http://{}", l.local_addr().unwrap());
            let versao = Arc::new(Mutex::new("v1".to_string()));
            let respostas = Arc::new(Mutex::new(Vec::new()));
            let (v, r) = (versao.clone(), respostas.clone());
            tokio::spawn(async move {
                while let Ok((mut s, _)) = l.accept().await {
                    let (v, r) = (v.clone(), r.clone());
                    tokio::spawn(async move {
                        let mut req = Vec::new();
                        while !req.windows(4).any(|j| j == b"\r\n\r\n") {
                            if s.read_buf(&mut req).await.unwrap_or(0) == 0 {
                                return;
                            }
                        }
                        tokio::time::sleep(atraso).await;
                        let etag = format!("\"{}\"", v.lock().unwrap());
                        let igual = String::from_utf8_lossy(&req).contains(&format!("if-none-match: {etag}"));
                        let (status, corpo) = if igual { (304, "") } else { (200, etag.as_str()) };
                        r.lock().unwrap().push(status);
                        let resposta = format!("HTTP/1.1 {status} X\r\nETag: {etag}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}", corpo.len());
                        let _ = s.write_all(resposta.as_bytes()).await;
                    });
                }
            });
            Self { base, versao, respostas }
        }

        fn api(&self) -> Cosmeticos {
            Cosmeticos::new(&self.base, reqwest::Client::new())
        }

        fn catalogo(&self, ids: &[&str]) -> Catalogo {
            let itens = ids
                .iter()
                .map(|id| {
                    let url = |p: &str| Some(format!("{}/v1/arquivos/{p}/{id}", self.base));
                    Item { id: id.to_string(), tipo: crate::cosmeticos::Tipo::Capa, nome: id.to_string(), modelo: url("m"), textura: url("t"), regras: Default::default() }
                })
                .collect();
            Catalogo { versao: 1, itens }
        }

        fn respostas(&self) -> Vec<u16> {
            std::mem::take(&mut self.respostas.lock().unwrap())
        }
    }

    async fn baixar(raiz: &Path, api: &Cosmeticos, c: &Catalogo) {
        for url in c.itens.iter().flat_map(|i| i.modelo.iter().chain(&i.textura)) {
            arquivo(raiz, api, url).await.unwrap();
        }
    }

    #[tokio::test]
    async fn acerto_nao_usa_a_rede_e_item_novo_baixa_so_o_dele() {
        let d = tempfile::tempdir().unwrap();
        let s = Servidor::novo(Duration::ZERO).await;
        let api = s.api();
        baixar(d.path(), &api, &s.catalogo(&["capa-a"])).await;
        assert_eq!(s.respostas(), [200, 200]);
        baixar(d.path(), &api, &s.catalogo(&["capa-a"])).await;
        assert!(s.respostas().is_empty());

        let c = s.catalogo(&["capa-a", "capa-b"]);
        guardar_miniatura(d.path(), &c, "capa-a", PNG.into()).unwrap();
        baixar(d.path(), &api, &c).await;
        assert_eq!(s.respostas(), [200, 200]);
        assert_eq!(miniaturas(d.path(), &c), HashMap::from([("capa-a".into(), PNG.into())]));
    }

    #[tokio::test]
    async fn conferir_usa_a_etag_e_so_troca_o_que_mudou() {
        let d = tempfile::tempdir().unwrap();
        let s = Servidor::novo(Duration::ZERO).await;
        let (api, c) = (s.api(), s.catalogo(&["capa-a"]));
        baixar(d.path(), &api, &c).await;
        guardar_miniatura(d.path(), &c, "capa-a", PNG.into()).unwrap();
        s.respostas();

        // Recém-baixado: nem pergunta.
        assert!(conferir(d.path(), &api, &c).await.is_empty());
        assert!(s.respostas().is_empty());
        // Vencido e igual: 304, e a miniatura continua valendo.
        assert!(conferir_ate(d.path(), &api, &c, i64::MAX).await.is_empty());
        assert_eq!(s.respostas(), [304, 304]);
        assert_eq!(miniaturas(d.path(), &c).len(), 1);
        // Mudou no servidor: baixa, avisa e a miniatura antiga deixa de valer.
        *s.versao.lock().unwrap() = "v2".into();
        assert_eq!(conferir_ate(d.path(), &api, &c, i64::MAX).await.len(), 2);
        assert_eq!(arquivo(d.path(), &api, c.itens[0].modelo.as_ref().unwrap()).await.unwrap(), "\"v2\"");
        assert!(miniaturas(d.path(), &c).is_empty());
    }

    #[tokio::test]
    async fn item_removido_sai_do_disco() {
        let d = tempfile::tempdir().unwrap();
        let s = Servidor::novo(Duration::ZERO).await;
        let (api, c) = (s.api(), s.catalogo(&["capa-a", "capa-b"]));
        baixar(d.path(), &api, &c).await;
        for id in ["capa-a", "capa-b"] {
            guardar_miniatura(d.path(), &c, id, PNG.into()).unwrap();
        }
        salvos::gravar(d.path(), "catalogo", &c).unwrap();
        conferir(d.path(), &api, &s.catalogo(&["capa-a"])).await;
        // Dois arquivos e a miniatura do que ficou, mais o catálogo.
        assert_eq!(std::fs::read_dir(d.path().join("salvos")).unwrap().count(), 4);
        assert_eq!(miniaturas(d.path(), &c).into_keys().collect::<Vec<_>>(), ["capa-a"]);
    }

    #[tokio::test]
    async fn arquivo_corrompido_e_baixado_de_novo() {
        let d = tempfile::tempdir().unwrap();
        let s = Servidor::novo(Duration::ZERO).await;
        let (api, c) = (s.api(), s.catalogo(&["capa-a"]));
        let url = c.itens[0].modelo.clone().unwrap();
        baixar(d.path(), &api, &c).await;
        guardar_miniatura(d.path(), &c, "capa-a", PNG.into()).unwrap();
        s.respostas();

        let no_disco = d.path().join("salvos").join(format!("{}.json", salvos::chave_de_url(&url)));
        let bom = std::fs::read_to_string(&no_disco).unwrap();
        // Cortado no meio, conteúdo trocado e o formato da versão anterior (só o texto).
        for ruim in ["{meio".to_string(), bom.replace("v1", "xx"), "\"texto\"".to_string()] {
            std::fs::write(&no_disco, ruim).unwrap();
            assert!(miniaturas(d.path(), &c).is_empty());
            assert_eq!(arquivo(d.path(), &api, &url).await.unwrap(), "\"v1\"");
            assert_eq!(s.respostas(), [200]);
        }
        std::fs::write(d.path().join("salvos/miniatura-capa-a.json"), "{meio").unwrap();
        assert!(miniaturas(d.path(), &c).is_empty());
    }

    #[test]
    fn miniatura_so_aceita_png_de_id_valido() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogo { versao: 1, itens: vec![] };
        assert!(guardar_miniatura(d.path(), &c, "../x", PNG.into()).is_err());
        assert!(guardar_miniatura(d.path(), &c, "capa-a", "data:text/html,x".into()).is_err());
    }

    /// Tempos de abrir a tela com 34 itens (68 arquivos) e 150 ms por resposta:
    /// `cargo test -p ligeirinho-core -- --ignored --nocapture tempos_de_abertura`.
    #[tokio::test]
    #[ignore]
    async fn tempos_de_abertura() {
        let d = tempfile::tempdir().unwrap();
        let s = Servidor::novo(Duration::from_millis(150)).await;
        let api = s.api();
        let ids: Vec<String> = (0..34).map(|n| format!("capa-{n}")).collect();
        let c = s.catalogo(&ids.iter().map(String::as_str).collect::<Vec<_>>());

        let t = Instant::now();
        for i in &c.itens {
            let (m, x) = tokio::join!(api.arquivo(i.modelo.as_ref().unwrap(), None), api.arquivo(i.textura.as_ref().unwrap(), None));
            m.and(x).unwrap();
        }
        println!("antes, toda abertura do launcher (item por item): {:?}", t.elapsed());

        let t = Instant::now();
        let urls = c.itens.iter().flat_map(|i| i.modelo.iter().chain(&i.textura));
        futures::future::join_all(urls.map(|u| arquivo(d.path(), &api, u))).await;
        println!("depois, primeira vez, todas as abas (em paralelo): {:?}", t.elapsed());

        for id in &ids {
            guardar_miniatura(d.path(), &c, id, format!("data:image/png;base64,{}", "A".repeat(8000))).unwrap();
        }
        salvos::gravar(d.path(), "catalogo", &c).unwrap();
        let t = Instant::now();
        let salvo: Catalogo = salvos::ler(d.path(), "catalogo").unwrap();
        assert_eq!(miniaturas(d.path(), &salvo).len(), 34);
        println!("depois, segunda vez (catálogo e miniaturas do disco): {:?}", t.elapsed());

        s.respostas();
        let t = Instant::now();
        conferir_ate(d.path(), &api, &c, i64::MAX).await;
        println!("conferência em segundo plano: {:?}, respostas 200: {}", t.elapsed(), s.respostas().iter().filter(|r| **r == 200).count());
    }
}
