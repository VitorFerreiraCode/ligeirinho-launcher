//! Lista de versões da Mojang (`version_manifest_v2.json`).

use serde::Deserialize;

use crate::download::{self, Tarefa};
use crate::paths::Pastas;
use crate::{Erro, Resultado};

pub const URL_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Deserialize)]
pub struct Ultimas {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersaoManifest {
    pub id: String,
    #[serde(rename = "type")]
    pub tipo: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub latest: Ultimas,
    pub versions: Vec<VersaoManifest>,
}

impl Manifest {
    pub fn achar(&self, id: &str) -> Option<&VersaoManifest> {
        self.versions.iter().find(|v| v.id == id)
    }
}

pub async fn buscar(http: &reqwest::Client) -> Resultado<Manifest> {
    crate::net::json(http, URL_MANIFEST).await
}

/// Baixa (ou reaproveita) o JSON de uma versão vanilla, conferido pelo SHA-1 do manifest.
pub async fn json_da_versao(http: &reqwest::Client, pastas: &Pastas, v: &VersaoManifest) -> Resultado<super::VersionInfo> {
    let caminho = pastas.versao_json(&v.id);
    download::baixar_todos(http, vec![Tarefa { url: v.url.clone(), caminho: caminho.clone(), sha1: Some(v.sha1.clone()), tamanho: None }], None).await?;
    let bytes = std::fs::read(&caminho).map_err(|e| Erro::io(&caminho, e))?;
    serde_json::from_slice(&bytes).map_err(|fonte| Erro::Json { url: v.url.clone(), fonte })
}
