//! Cifra os tokens guardados em `contas.json`.
//!
//! Ideia portada de `auth/crypto.rs` e `platform/secret` do Cubiq Launcher (GPL-3.0-only,
//! © PwiePixel). Uma chave aleatória de 32 bytes fica no chaveiro do sistema (Credential
//! Manager no Windows, Keychain no macOS, Secret Service no Linux) e cifra os tokens com
//! ChaCha20-Poly1305. Assim o arquivo não guarda nada em texto puro e não esbarramos no
//! limite de tamanho do cofre do Windows. Sem chaveiro, a chave vai para um arquivo só
//! legível pelo usuário (0600).

use std::path::Path;
use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

use crate::paths::Pastas;
use crate::{Erro, Resultado};

const SERVICO: &str = "io.github.vitorferreiracode.ligeirinho";
const USUARIO: &str = "chave-contas";

struct Chave {
    bytes: [u8; 32],
    protecao: &'static str,
}

static CHAVE: OnceLock<Chave> = OnceLock::new();

/// Carrega ou cria a chave. Bloqueia (D-Bus, Keychain): chame fora do runtime async.
pub fn iniciar(raiz: &Path) {
    CHAVE.get_or_init(|| carregar(raiz));
}

/// Onde a chave está: `chaveiro`, `arquivo` ou `memoria` (nem chaveiro nem arquivo funcionaram).
pub fn protecao() -> Option<&'static str> {
    CHAVE.get().map(|c| c.protecao)
}

fn carregar(raiz: &Path) -> Chave {
    match do_chaveiro() {
        Ok(bytes) => return Chave { bytes, protecao: "chaveiro" },
        Err(e) => eprintln!("[contas] chaveiro do sistema indisponível ({e}); usando arquivo local"),
    }
    match do_arquivo(&Pastas::em(raiz).chave_local()) {
        Ok(bytes) => Chave { bytes, protecao: "arquivo" },
        Err(e) => {
            eprintln!("[contas] não deu para gravar a chave ({e}); o login vale só até fechar o app");
            Chave { bytes: aleatorio(), protecao: "memoria" }
        }
    }
}

fn aleatorio<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("gerador aleatório do sistema");
    b
}

fn do_chaveiro() -> Result<[u8; 32], String> {
    let entrada = keyring::Entry::new(SERVICO, USUARIO).map_err(|e| e.to_string())?;
    match entrada.get_secret() {
        Ok(b) if b.len() == 32 => return Ok(b.try_into().unwrap()),
        Ok(_) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(e.to_string()),
    }
    let nova = aleatorio::<32>();
    entrada.set_secret(&nova).map_err(|e| e.to_string())?;
    // Alguns chaveiros aceitam a gravação e não devolvem nada depois: confere antes de confiar.
    match entrada.get_secret() {
        Ok(b) if b == nova => Ok(nova),
        _ => Err("o chaveiro não devolveu a chave gravada".into()),
    }
}

fn do_arquivo(caminho: &Path) -> std::io::Result<[u8; 32]> {
    if let Ok(b) = std::fs::read(caminho)
        && b.len() == 32
    {
        return Ok(b.try_into().unwrap());
    }
    let nova = aleatorio::<32>();
    if let Some(pai) = caminho.parent() {
        std::fs::create_dir_all(pai)?;
    }
    let mut opcoes = std::fs::OpenOptions::new();
    opcoes.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opcoes.mode(0o600);
    }
    use std::io::Write;
    opcoes.open(caminho)?.write_all(&nova)?;
    Ok(nova)
}

fn cifra() -> Resultado<ChaCha20Poly1305> {
    let chave = CHAVE.get().ok_or_else(|| Erro::login("O cofre de contas não foi iniciado."))?;
    Ok(ChaCha20Poly1305::new(Key::from_slice(&chave.bytes)))
}

/// Cifra e devolve `base64(nonce || texto cifrado)`.
pub fn proteger(texto: &str) -> Resultado<String> {
    let nonce = aleatorio::<12>();
    let cifrado = cifra()?
        .encrypt(Nonce::from_slice(&nonce), texto.as_bytes())
        .map_err(|_| Erro::login("Não foi possível cifrar o token."))?;
    let mut saida = nonce.to_vec();
    saida.extend(cifrado);
    Ok(STANDARD.encode(saida))
}

pub fn abrir(guardado: &str) -> Resultado<String> {
    let corrompido = || Erro::login("Os dados salvos desta conta não puderam ser lidos. Entre de novo.");
    let bytes = STANDARD.decode(guardado).map_err(|_| corrompido())?;
    if bytes.len() < 12 + 16 {
        return Err(corrompido());
    }
    let (nonce, cifrado) = bytes.split_at(12);
    let texto = cifra()?.decrypt(Nonce::from_slice(nonce), cifrado).map_err(|_| corrompido())?;
    String::from_utf8(texto).map_err(|_| corrompido())
}

/// Nos testes a chave vem da memória, sem tocar no chaveiro de quem roda.
#[cfg(test)]
pub(crate) fn chave_de_teste() {
    CHAVE.get_or_init(|| Chave { bytes: [7; 32], protecao: "memoria" });
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta() {
        chave_de_teste();
        let token = "M.C123_refresh-token.çãé";
        let a = proteger(token).unwrap();
        assert!(!a.contains("refresh"));
        assert_ne!(a, proteger(token).unwrap(), "cada cifra usa um nonce novo");
        assert_eq!(abrir(&a).unwrap(), token);
    }

    #[test]
    fn recusa_lixo() {
        chave_de_teste();
        assert!(abrir("não é base64 !!!").is_err());
        assert!(abrir(&STANDARD.encode([0u8; 40])).is_err());
        assert!(abrir(&STANDARD.encode(b"x")).is_err());
    }

    #[test]
    fn arquivo_de_chave_e_privado() {
        let dir = tempfile::tempdir().unwrap();
        let caminho = dir.path().join(".chave-contas");
        let a = do_arquivo(&caminho).unwrap();
        assert_eq!(a, do_arquivo(&caminho).unwrap(), "relê a mesma chave");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&caminho).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}
