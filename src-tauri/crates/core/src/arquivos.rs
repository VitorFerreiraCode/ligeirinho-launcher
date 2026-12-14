//! Arquivos no disco: JSON, gravação atômica, pastas, zips e hashes.

use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Erro, Resultado};

/// Lê um JSON do disco; arquivo ausente ou estragado vira `None`.
pub(crate) fn ler_json<T: DeserializeOwned>(caminho: &Path) -> Option<T> {
    std::fs::read(caminho).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Lê um JSON do disco; sem o arquivo ou com ele estragado, o valor padrão.
pub(crate) fn ler_json_ou_padrao<T: DeserializeOwned + Default>(caminho: &Path) -> T {
    ler_json(caminho).unwrap_or_default()
}

/// Lê o JSON que acabou de ser baixado de `url` para `caminho`; erro de leitura ou de formato vira erro.
pub(crate) fn ler_json_baixado<T: DeserializeOwned>(caminho: &Path, url: &str) -> Resultado<T> {
    let bytes = std::fs::read(caminho).map_err(|e| Erro::io(caminho, e))?;
    serde_json::from_slice(&bytes).map_err(|fonte| Erro::Json { url: url.to_string(), fonte })
}

/// Escreve em `temp` e troca pelo `destino` (o destino nunca fica pela metade).
pub(crate) fn gravar_atomico(temp: &Path, destino: &Path, escrever: impl FnOnce(&Path) -> std::io::Result<()>) -> Resultado<()> {
    escrever(temp).map_err(|e| Erro::io(temp, e))?;
    std::fs::rename(temp, destino).map_err(|e| Erro::io(destino, e))
}

/// Grava `<pasta>/<nome>` passando por `<nome>.tmp`, criando a pasta antes.
pub(crate) fn gravar_na_pasta(pasta: &Path, nome: &str, bytes: Vec<u8>) -> Resultado<()> {
    std::fs::create_dir_all(pasta).map_err(|e| Erro::io(pasta, e))?;
    gravar_atomico(&pasta.join(format!("{nome}.tmp")), &pasta.join(nome), |t| std::fs::write(t, bytes))
}

/// JSON identado gravado de forma atômica (temporário `<destino>.tmp`).
pub(crate) fn gravar_json(destino: &Path, valor: &impl Serialize) -> Resultado<()> {
    let temp = destino.with_extension("tmp");
    gravar_atomico(&temp, destino, |t| std::fs::write(t, serde_json::to_vec_pretty(valor).unwrap_or_default()))
}

/// Cria a pasta onde `caminho` vai ficar.
pub(crate) fn criar_pai(caminho: &Path) -> Resultado<()> {
    match caminho.parent() {
        Some(p) => std::fs::create_dir_all(p).map_err(|e| Erro::io(p, e)),
        None => Ok(()),
    }
}

/// `pasta/nome` pronto para receber um arquivo novo, ou `None` se ele já existe.
pub(crate) fn novo_destino(pasta: &Path, nome: impl AsRef<Path>) -> Resultado<Option<PathBuf>> {
    let alvo = pasta.join(nome);
    if alvo.exists() {
        return Ok(None);
    }
    criar_pai(&alvo)?;
    Ok(Some(alvo))
}

/// Grava o que vier de `origem` em `destino`, criando a pasta antes.
pub(crate) fn copiar_para_arquivo(origem: &mut impl Read, destino: &Path) -> Resultado<()> {
    criar_pai(destino)?;
    let mut saida = File::create(destino).map_err(|e| Erro::io(destino, e))?;
    std::io::copy(origem, &mut saida).map_err(|e| Erro::io(destino, e))?;
    Ok(())
}

/// Entradas de uma pasta com caminho e nome em UTF-8 (as outras ficam de fora). Sem a pasta, nada.
pub(crate) fn entradas_com_nome(pasta: &Path) -> Vec<(std::fs::DirEntry, PathBuf, String)> {
    let Ok(entradas) = std::fs::read_dir(pasta) else { return Vec::new() };
    entradas
        .flatten()
        .filter_map(|e| {
            let caminho = e.path();
            let nome = caminho.file_name()?.to_str()?.to_string();
            Some((e, caminho, nome))
        })
        .collect()
}

/// Hash do arquivo inteiro em hexadecimal (SHA-1, SHA-256...).
pub(crate) fn hash_arquivo<H: sha2::Digest + std::io::Write>(caminho: &Path) -> std::io::Result<String> {
    let mut f = File::open(caminho)?;
    let mut h = H::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// Abre o zip em `caminho`; um zip que não abre vira `Erro::Validacao` com a mensagem de `explicar`.
pub(crate) fn abrir_zip(caminho: &Path, explicar: impl FnOnce(zip::result::ZipError) -> String) -> Resultado<zip::ZipArchive<File>> {
    let f = File::open(caminho).map_err(|e| Erro::io(caminho, e))?;
    zip::ZipArchive::new(f).map_err(|e| Erro::Validacao(explicar(e)))
}

/// JSON da entrada `nome` do zip que veio de `origem`. Sem a entrada, `Erro::Validacao(faltando)`.
pub(crate) fn json_no_zip<R: Read + Seek, T: DeserializeOwned>(zip: &mut zip::ZipArchive<R>, nome: &str, origem: &Path, faltando: &str) -> Resultado<T> {
    let mut texto = String::new();
    zip.by_name(nome)
        .map_err(|_| Erro::Validacao(faltando.into()))?
        .read_to_string(&mut texto)
        .map_err(|e| Erro::io(origem, e))?;
    serde_json::from_str(&texto).map_err(|fonte| Erro::Json { url: nome.into(), fonte })
}

/// Escreve cada `(caminho relativo, conteúdo)` dentro de `base`, criando as pastas.
#[cfg(test)]
pub(crate) fn escrever(base: &Path, arquivos: &[(&str, &[u8])]) {
    for (rel, conteudo) in arquivos {
        let caminho = base.join(rel);
        criar_pai(&caminho).unwrap();
        std::fs::write(caminho, conteudo).unwrap();
    }
}

/// Instância de teste com `logs/` e `crash-reports/` criadas.
#[cfg(test)]
pub(crate) fn instancia_de_teste(nome: &str) -> (tempfile::TempDir, crate::paths::Pastas, PathBuf) {
    let (dir, p) = crate::paths::Pastas::temporarias();
    let inst = p.instancia(nome);
    for sub in ["logs", "crash-reports"] {
        std::fs::create_dir_all(inst.join(sub)).unwrap();
    }
    (dir, p, inst)
}
