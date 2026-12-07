use thiserror::Error;

#[derive(Debug, Error)]
pub enum Erro {
    #[error("não foi possível encontrar a pasta de dados do sistema")]
    SemPastaDados,
    #[error("erro de arquivo: {0}")]
    Io(#[from] std::io::Error),
}

pub type Resultado<T> = Result<T, Erro>;
