//! Assets do jogo (sons, idiomas, ícones): índice + objetos endereçados por hash.

use std::collections::HashMap;

use serde::Deserialize;

use crate::download::{self, AoProgredir, Tarefa};
use crate::meta::versao::AssetIndexRef;
use crate::paths::Pastas;
use crate::{Erro, Resultado};

const URL_OBJETOS: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize)]
struct Indice {
    objects: HashMap<String, Objeto>,
    /// Versões muito antigas leem os assets de uma pasta "virtual" com os nomes reais.
    #[serde(default, rename = "virtual")]
    virtual_: bool,
    #[serde(default)]
    map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
struct Objeto {
    hash: String,
    size: u64,
}

/// Baixa o índice e todos os objetos. Devolve a pasta a passar em `${game_assets}` nas versões virtuais.
pub async fn instalar(http: &reqwest::Client, pastas: &Pastas, indice: &AssetIndexRef, ao_progredir: Option<AoProgredir>) -> Resultado<Option<std::path::PathBuf>> {
    let assets = pastas.assets();
    let caminho_indice = assets.join("indexes").join(format!("{}.json", indice.id));
    download::baixar_todos(
        http,
        vec![Tarefa { url: indice.url.clone(), caminho: caminho_indice.clone(), sha1: Some(indice.sha1.clone()), tamanho: Some(indice.size) }],
        None,
    )
    .await?;
    let bytes = std::fs::read(&caminho_indice).map_err(|e| Erro::io(&caminho_indice, e))?;
    let idx: Indice = serde_json::from_slice(&bytes).map_err(|fonte| Erro::Json { url: indice.url.clone(), fonte })?;

    let tarefas = idx
        .objects
        .values()
        .filter(|o| o.hash.len() == 40 && o.hash.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|o| {
            let pre = &o.hash[..2];
            Tarefa {
                url: format!("{URL_OBJETOS}/{pre}/{}", o.hash),
                caminho: assets.join("objects").join(pre).join(&o.hash),
                sha1: None, // o nome já é o hash; conferir tudo a cada início seria lento
                tamanho: Some(o.size),
            }
        })
        .collect();
    download::baixar_todos(http, tarefas, ao_progredir).await?;

    if !(idx.virtual_ || idx.map_to_resources) {
        return Ok(None);
    }
    let destino = assets.join("virtual").join(&indice.id);
    for (nome, o) in &idx.objects {
        if nome.split('/').any(|s| s.is_empty() || s == "..") {
            continue;
        }
        let alvo = destino.join(nome);
        if alvo.exists() {
            continue;
        }
        if let Some(p) = alvo.parent() {
            std::fs::create_dir_all(p).map_err(|e| Erro::io(p, e))?;
        }
        let origem = assets.join("objects").join(&o.hash[..2]).join(&o.hash);
        std::fs::copy(&origem, &alvo).map_err(|e| Erro::io(&alvo, e))?;
    }
    Ok(Some(destino))
}

/// Confere o SHA-1 de todos os objetos do índice e apaga os estragados, para o próximo
/// `instalar` baixar de novo. Devolve quantos foram apagados. Lento: só no "reparar".
pub fn conferir(pastas: &Pastas, indice_id: &str) -> Resultado<usize> {
    let assets = pastas.assets();
    let caminho_indice = assets.join("indexes").join(format!("{indice_id}.json"));
    let Ok(bytes) = std::fs::read(&caminho_indice) else { return Ok(0) };
    let Ok(idx) = serde_json::from_slice::<Indice>(&bytes) else {
        // Índice estragado: apaga, e o próximo preparo baixa de novo.
        let _ = std::fs::remove_file(&caminho_indice);
        return Ok(1);
    };
    let mut ruins = 0;
    for o in idx.objects.values().filter(|o| o.hash.len() == 40 && o.hash.chars().all(|c| c.is_ascii_hexdigit())) {
        let arq = assets.join("objects").join(&o.hash[..2]).join(&o.hash);
        if !arq.is_file() {
            continue;
        }
        let bom = download::sha1_arquivo(&arq).is_ok_and(|h| h.eq_ignore_ascii_case(&o.hash));
        if !bom {
            let _ = std::fs::remove_file(&arq);
            ruins += 1;
        }
    }
    Ok(ruins)
}
