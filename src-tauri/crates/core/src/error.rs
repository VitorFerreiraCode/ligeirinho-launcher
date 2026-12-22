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
    /// Falha de login com uma mensagem pronta para mostrar.
    #[error("{0}")]
    Login(String),
    /// `login_with_xbox` respondeu 403: a Mojang ainda não liberou o client ID.
    #[error("A Mojang ainda não liberou o login da Microsoft para o Ligeirinho. Assim que o pedido for aprovado, ele passa a funcionar.")]
    LoginNaoAprovado,
    #[error("Login cancelado.")]
    Cancelado,
    /// Erro do backend do Ligeirinho (cosméticos), com uma mensagem pronta para mostrar.
    #[error("{0}")]
    Api(String),
    /// O backend do Ligeirinho não respondeu (sem conexão ou 5xx): vale o que estiver salvo.
    #[error("{0}")]
    ForaDoAr(String),
    /// 5xx ou 429 da Microsoft, do Xbox ou da Mojang.
    #[error("O serviço de login ({0}) está fora do ar. Tente de novo daqui a pouco.")]
    ServicoFora(String),
    /// Salas LAN P2P (Jogar junto), com uma mensagem pronta para mostrar.
    #[error("{0}")]
    Sala(String),
    #[error("sem conexão com o serviço: {0}")]
    Conexao(#[from] reqwest::Error),
}

impl Erro {
    pub fn io(caminho: impl Into<PathBuf>, fonte: std::io::Error) -> Self {
        Self::Io { caminho: caminho.into(), fonte }
    }
}

impl Erro {
    pub fn login(msg: impl Into<String>) -> Self {
        Self::Login(msg.into())
    }
}

pub type Resultado<T> = Result<T, Erro>;
