use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Erro {
    #[error("não foi possível encontrar a pasta de dados do sistema")]
    SemPastaDados,
    #[error("erro de arquivo em {caminho}: {fonte}")]
    Io { caminho: PathBuf, fonte: std::io::Error },
    #[error("erro de rede ao acessar {url}: {fonte}")]
    Rede { url: String, fonte: reqwest::Error },
    #[error("resposta inválida de {url}: {fonte}")]
    Json { url: String, fonte: serde_json::Error },
    #[error("o arquivo {caminho} veio corrompido (hash não confere)")]
    HashDiferente { caminho: PathBuf },
    #[error("{0}")]
    Validacao(String),
    #[error("não foi possível iniciar o jogo: {0}")]
    Inicio(String),
}

impl Erro {
    pub fn io(caminho: impl Into<PathBuf>, fonte: std::io::Error) -> Self {
        Self::Io { caminho: caminho.into(), fonte }
    }
}

pub type Resultado<T> = Result<T, Erro>;
