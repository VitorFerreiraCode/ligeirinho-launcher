//! Modo offline: a última resposta boa da API fica em `<dados>/salvos/<chave>.json` e vale quando o
//! servidor do Ligeirinho não responde. Só falha de conexão ou 5xx usa o que está salvo: uma recusa
//! da API (401, 403, 404…) continua sendo erro. Nenhum token passa por aqui.

use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::{Erro, Resultado};

const PASTA: &str = "salvos";

/// O último pedido à API não teve resposta (a tela mostra o aviso).
static SEM_CONEXAO: AtomicBool = AtomicBool::new(false);

pub fn sem_conexao() -> bool {
    SEM_CONEXAO.load(Ordering::Relaxed)
}

pub(crate) fn marcar(sem: bool) {
    SEM_CONEXAO.store(sem, Ordering::Relaxed);
}

/// O servidor não respondeu (diferente de responder recusando).
fn fora_do_ar(e: &Erro) -> bool {
    matches!(e, Erro::ForaDoAr(_) | Erro::Conexao(_) | Erro::ServicoFora(_))
}

fn caminho(raiz: &Path, chave: &str) -> PathBuf {
    let nome: String = chave.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    raiz.join(PASTA).join(format!("{nome}.json"))
}

/// Chave de tamanho fixo para um endereço (modelos e texturas dos cosméticos).
pub fn chave_de_url(url: &str) -> String {
    format!("arquivo-{}", hex::encode(Sha256::digest(url.as_bytes())))
}

pub fn ler<T: DeserializeOwned>(raiz: &Path, chave: &str) -> Option<T> {
    crate::arquivos::ler_json(&caminho(raiz, chave))
}

pub fn gravar(raiz: &Path, chave: &str, valor: &impl Serialize) -> Resultado<()> {
    let destino = caminho(raiz, chave);
    crate::arquivos::criar_pai(&destino)?;
    crate::arquivos::gravar_json(&destino, valor)
}

/// Faz o pedido e guarda a resposta boa. Sem resposta do servidor, devolve a guardada, com `true`
/// para dizer que ela é a salva; sem nada guardado, o erro do pedido.
pub async fn com_salvo<T: Serialize + DeserializeOwned>(raiz: &Path, chave: &str, pedido: impl Future<Output = Resultado<T>>) -> Resultado<(T, bool)> {
    match pedido.await {
        Ok(v) => {
            marcar(false);
            // Disco cheio ou sem permissão não derruba uma resposta que chegou.
            if let Err(e) = gravar(raiz, chave, &v) {
                eprintln!("[salvos] não gravou {chave}: {e}");
            }
            Ok((v, false))
        }
        Err(e) if fora_do_ar(&e) => {
            marcar(true);
            ler(raiz, chave).map(|v| (v, true)).ok_or(e)
        }
        Err(e) => Err(e),
    }
}

/// Esquece o que foi salvo de uma conta (as chaves terminam com o id dela).
pub fn esquecer_conta(raiz: &Path, id: &str) {
    let fim = format!("-{id}.json");
    for (_, arquivo, nome) in crate::arquivos::entradas_com_nome(&raiz.join(PASTA)) {
        if nome.ends_with(&fim) {
            let _ = std::fs::remove_file(arquivo);
        }
    }
}

/// Apaga o que começa com `prefixo` e não está entre as chaves de `manter`.
pub(crate) fn manter_so(raiz: &Path, prefixo: &str, manter: &HashSet<String>) {
    for (_, arquivo, nome) in crate::arquivos::entradas_com_nome(&raiz.join(PASTA)) {
        let chave = nome.strip_suffix(".json").filter(|c| c.starts_with(prefixo));
        if chave.is_some_and(|c| !manter.contains(c)) {
            let _ = std::fs::remove_file(arquivo);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    async fn pedir(raiz: &Path, chave: &str, r: Resultado<Vec<String>>) -> Resultado<(Vec<String>, bool)> {
        com_salvo(raiz, chave, async { r }).await
    }

    fn caiu() -> Resultado<Vec<String>> {
        Err(Erro::ForaDoAr("fora do ar".into()))
    }

    #[tokio::test]
    async fn guarda_a_boa_e_usa_quando_o_servidor_cai() {
        let d = tempfile::tempdir().unwrap();
        // Nada salvo ainda: o erro aparece.
        assert_eq!(pedir(d.path(), "itens-a", caiu()).await.unwrap_err().to_string(), "fora do ar");

        let capa = vec!["capa".to_string()];
        assert_eq!(pedir(d.path(), "itens-a", Ok(capa.clone())).await.unwrap(), (capa.clone(), false));
        assert_eq!(pedir(d.path(), "itens-a", caiu()).await.unwrap(), (capa, true));

        // A resposta boa seguinte substitui a anterior.
        pedir(d.path(), "itens-a", Ok(vec![])).await.unwrap();
        assert_eq!(pedir(d.path(), "itens-a", caiu()).await.unwrap(), (vec![], true));
    }

    #[tokio::test]
    async fn recusa_da_api_nao_usa_o_salvo() {
        let d = tempfile::tempdir().unwrap();
        pedir(d.path(), "itens-a", Ok(vec!["capa".into()])).await.unwrap();
        assert!(pedir(d.path(), "itens-a", Err(Erro::Api("não autorizado".into()))).await.is_err());
    }

    #[tokio::test]
    async fn cada_conta_tem_o_seu_e_esquecer_apaga_so_o_dela() {
        let d = tempfile::tempdir().unwrap();
        pedir(d.path(), "itens-a", Ok(vec!["de a".into()])).await.unwrap();
        pedir(d.path(), "itens-b", Ok(vec!["de b".into()])).await.unwrap();
        esquecer_conta(d.path(), "a");
        assert!(pedir(d.path(), "itens-a", caiu()).await.is_err());
        assert_eq!(pedir(d.path(), "itens-b", caiu()).await.unwrap().0, ["de b"]);
    }

    #[tokio::test]
    async fn arquivo_estragado_vale_como_nada_salvo() {
        let d = tempfile::tempdir().unwrap();
        pedir(d.path(), "itens-a", Ok(vec!["capa".into()])).await.unwrap();
        std::fs::write(caminho(d.path(), "itens-a"), b"{meio").unwrap();
        assert!(pedir(d.path(), "itens-a", caiu()).await.is_err());
    }

    #[test]
    fn chave_nao_sai_da_pasta() {
        let raiz = Path::new("/dados");
        assert_eq!(caminho(raiz, "../../x"), raiz.join(PASTA).join("x.json"));
        assert_eq!(chave_de_url("https://a/b.png").len(), "arquivo-".len() + 64);
    }

    #[tokio::test]
    async fn catalogo_salvo_aparece_com_a_api_fora() {
        use crate::conta::testes::servidor;
        use crate::cosmeticos::Cosmeticos;
        let d = tempfile::tempdir().unwrap();
        let (api, _h) = servidor("200 OK", r#"{"versao":3,"itens":[]}"#).await;
        com_salvo(d.path(), "catalogo", Cosmeticos::new(&api, reqwest::Client::new()).catalogo()).await.unwrap();
        for (status, salvo) in [("503 Service Unavailable", true), ("404 Not Found", false)] {
            let (api, _h) = servidor(status, "{}").await;
            let r = com_salvo(d.path(), "catalogo", Cosmeticos::new(&api, reqwest::Client::new()).catalogo()).await;
            assert_eq!(r.ok().map(|(c, s)| (c.versao, s)), salvo.then_some((3, true)), "{status}");
        }
        let fora = Cosmeticos::new("http://127.0.0.1:9", reqwest::Client::new());
        assert!(com_salvo(d.path(), "catalogo", fora.catalogo()).await.unwrap().1);
    }
}
