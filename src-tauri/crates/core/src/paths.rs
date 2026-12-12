//! Pastas de dados do Ligeirinho (docs/fase-1.md).
//!
//! ```text
//! <dados>/
//!   versions/<id>/<id>.json, <id>.jar   jogo base e perfis de loader
//!   libraries/                          bibliotecas no layout Maven
//!   assets/indexes, objects, log_configs
//!   runtimes/<componente>/              Java da Mojang
//!   natives/<id>/                       natives extraídos (versões antigas)
//!   instancias/<id>/                    pasta do jogo de cada instância
//! ```

use std::path::PathBuf;

use crate::{Erro, Resultado};

#[cfg(target_os = "linux")]
const NOME_PASTA: &str = "ligeirinho";
#[cfg(not(target_os = "linux"))]
const NOME_PASTA: &str = "Ligeirinho";

/// Linux: ~/.local/share/ligeirinho · Windows: %APPDATA%\Ligeirinho ·
/// macOS: ~/Library/Application Support/Ligeirinho. Cria a pasta se não existir.
pub fn pasta_dados() -> Resultado<PathBuf> {
    let base = dirs::data_dir().ok_or(Erro::SemPastaDados)?;
    let pasta = base.join(NOME_PASTA);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    Ok(pasta)
}

#[derive(Debug, Clone)]
pub struct Pastas {
    pub raiz: PathBuf,
}

impl Pastas {
    pub fn padrao() -> Resultado<Self> {
        Ok(Self { raiz: pasta_dados()? })
    }
    pub fn em(raiz: impl Into<PathBuf>) -> Self {
        Self { raiz: raiz.into() }
    }
    /// Pastas numa pasta temporária, para os testes: a pasta some quando o `TempDir` sai de escopo.
    #[cfg(test)]
    pub(crate) fn temporarias() -> (tempfile::TempDir, Self) {
        let d = tempfile::tempdir().unwrap();
        let p = Self::em(d.path());
        (d, p)
    }
    pub fn versao(&self, id: &str) -> PathBuf {
        self.raiz.join("versions").join(id)
    }
    pub fn versao_json(&self, id: &str) -> PathBuf {
        self.versao(id).join(format!("{id}.json"))
    }
    pub fn versao_jar(&self, id: &str) -> PathBuf {
        self.versao(id).join(format!("{id}.jar"))
    }
    pub fn libraries(&self) -> PathBuf {
        self.raiz.join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.raiz.join("assets")
    }
    pub fn runtimes(&self) -> PathBuf {
        self.raiz.join("runtimes")
    }
    pub fn natives(&self, id: &str) -> PathBuf {
        self.raiz.join("natives").join(id)
    }
    pub fn instancia(&self, id: &str) -> PathBuf {
        self.raiz.join("instancias").join(id)
    }
    /// Contas Microsoft; os tokens ficam cifrados (veja `contas::cofre`).
    pub fn contas(&self) -> PathBuf {
        self.raiz.join("contas.json")
    }
    /// Chave do cofre quando o chaveiro do sistema não está disponível.
    pub fn chave_local(&self) -> PathBuf {
        self.raiz.join(".chave-contas")
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn cria_pasta_de_dados() {
        let p = super::pasta_dados().unwrap();
        assert!(p.is_dir());
        assert!(p.ends_with(super::NOME_PASTA));
    }
}
