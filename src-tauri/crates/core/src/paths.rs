//! Pastas de dados do Ligeirinho (docs/fase-1.md).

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
    std::fs::create_dir_all(&pasta)?;
    Ok(pasta)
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
