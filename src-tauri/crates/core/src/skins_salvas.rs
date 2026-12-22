//! Skins guardadas no computador: a da conta é baixada e fica no histórico, para aparecer no launcher
//! e no jogo mesmo sem internet.
//!
//! ```text
//! <dados>/skins/
//!   <uuid>.json            histórico da conta e qual está ativa
//!   imagens/<hash>.png     cada imagem uma vez só, mesmo usada por várias contas
//! ```
//!
//! O hash é dos pixels, não do arquivo: a Mojang recomprime o PNG enviado, e a mesma skin voltaria
//! com outros bytes.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Erro, Resultado};

/// Depois de uma troca feita aqui, o perfil público da Mojang ainda pode mostrar a skin antiga.
const ESPERA_APOS_TROCA_MS: i64 = 15 * 60 * 1000;

/// Uma leitura-alteração-gravação por vez.
static TRAVA: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub hash: String,
    /// Braços de 3 px.
    pub slim: bool,
    /// Endereço na Mojang, quando a imagem já veio de lá.
    #[serde(default)]
    pub url: Option<String>,
    /// Quando entrou no histórico (ms).
    pub quando: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DaConta {
    /// Hash da skin em uso; `None` é a padrão da Mojang.
    pub ativa: Option<String>,
    /// Última skin vista na conta oficial.
    pub url: Option<String>,
    /// Trocada sem internet: falta mandar para a conta.
    pub pendente: bool,
    /// Última troca feita por este launcher (ms).
    pub trocada_em: i64,
    /// Da mais nova para a mais antiga.
    pub itens: Vec<Item>,
}

impl DaConta {
    pub fn item(&self, hash: &str) -> Option<&Item> {
        self.itens.iter().find(|i| i.hash == hash)
    }

    fn item_ativo(&self) -> Option<&Item> {
        self.item(self.ativa.as_deref()?)
    }

    /// Põe a imagem no histórico (uma vez só) e marca como ativa.
    fn usar(&mut self, hash: &str, slim: bool, url: Option<String>, agora: i64) {
        match self.itens.iter_mut().find(|i| i.hash == hash) {
            Some(i) => {
                i.slim = slim;
                i.url = url.or(i.url.take());
            }
            None => self.itens.insert(0, Item { hash: hash.into(), slim, url, quando: agora }),
        }
        self.ativa = Some(hash.into());
    }
}

fn pasta(raiz: &Path) -> PathBuf {
    raiz.join("skins")
}

fn arquivo_da_conta(raiz: &Path, uuid: &str) -> Resultado<PathBuf> {
    let uuid = crate::skins::uuid_limpo(uuid).ok_or_else(|| Erro::Validacao("Jogador inválido.".into()))?;
    Ok(pasta(raiz).join(format!("{uuid}.json")))
}

/// PNG guardado. O hash vem da tela, então só vale hexadecimal de SHA-256.
fn ler_png(raiz: &Path, hash: &str) -> Option<Vec<u8>> {
    let valido = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    valido.then(|| std::fs::read(pasta(raiz).join("imagens").join(format!("{hash}.png"))).ok())?
}

/// Histórico da conta; `None` enquanto nenhuma skin dela foi vista.
pub fn ler(raiz: &Path, uuid: &str) -> Option<DaConta> {
    crate::arquivos::ler_json(&arquivo_da_conta(raiz, uuid).ok()?)
}

/// Lê, altera e grava o histórico sem outra alteração no meio.
fn alterar<T>(raiz: &Path, uuid: &str, f: impl FnOnce(&mut DaConta) -> T) -> Resultado<T> {
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let arquivo = arquivo_da_conta(raiz, uuid)?;
    let mut d: DaConta = crate::arquivos::ler_json_ou_padrao(&arquivo);
    let r = f(&mut d);
    crate::arquivos::criar_pai(&arquivo)?;
    crate::arquivos::gravar_json(&arquivo, &d)?;
    Ok(r)
}

/// SHA-256 do tamanho e dos pixels em RGBA. A cor de um pixel invisível não conta.
fn hash_da_imagem(png: &[u8]) -> Resultado<String> {
    let ruim = |_| Erro::Validacao("A imagem da skin está estragada.".into());
    let mut leitor = png::Decoder::new(Cursor::new(png));
    leitor.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut leitor = leitor.read_info().map_err(ruim)?;
    let (largura, altura) = (leitor.info().width, leitor.info().height);
    if largura != 64 || !(altura == 64 || altura == 32) {
        return Err(Erro::Validacao("A skin precisa ter 64×64 pixels (ou 64×32, formato antigo).".into()));
    }
    let mut pixels = vec![0; leitor.output_buffer_size().unwrap_or(64 * 64 * 4)];
    let saida = leitor.next_frame(&mut pixels).map_err(ruim)?;
    pixels.truncate(saida.buffer_size());
    let cinza = saida.color_type == png::ColorType::GrayscaleAlpha;
    let mut h = Sha256::new();
    h.update(altura.to_be_bytes());
    for p in pixels.chunks_exact(if cinza { 2 } else { 4 }) {
        let [r, g, b, a] = if cinza { [p[0], p[0], p[0], p[1]] } else { [p[0], p[1], p[2], p[3]] };
        h.update(if a == 0 { [0; 4] } else { [r, g, b, a] });
    }
    Ok(hex::encode(h.finalize()))
}

fn gravar_imagem(raiz: &Path, png: &[u8]) -> Resultado<String> {
    let hash = hash_da_imagem(png)?;
    if ler_png(raiz, &hash).is_none() {
        crate::arquivos::gravar_na_pasta(&pasta(raiz).join("imagens"), &format!("{hash}.png"), png.to_vec())?;
    }
    Ok(hash)
}

/// Troca feita no launcher: vale já neste computador e fica pendente até a conta aceitar.
pub fn usar_nova(raiz: &Path, uuid: &str, png: &[u8], slim: bool, agora: i64) -> Resultado<String> {
    let hash = gravar_imagem(raiz, png)?;
    alterar(raiz, uuid, |d| {
        d.usar(&hash, slim, None, agora);
        (d.pendente, d.trocada_em) = (true, agora);
    })?;
    Ok(hash)
}

/// Guarda no histórico sem usar (skin importada de outro jogador). Já guardada, fica como está.
pub fn guardar(raiz: &Path, uuid: &str, png: &[u8], slim: bool, agora: i64) -> Resultado<String> {
    let hash = gravar_imagem(raiz, png)?;
    alterar(raiz, uuid, |d| {
        if d.item(&hash).is_none() {
            d.itens.insert(0, Item { hash: hash.clone(), slim, url: None, quando: agora });
        }
    })?;
    Ok(hash)
}

/// Ativa uma do histórico (pendente até a conta aceitar). Devolve a imagem e o modelo dela.
pub fn usar_do_historico(raiz: &Path, uuid: &str, hash: &str, agora: i64) -> Resultado<(Vec<u8>, bool)> {
    let sumiu = || Erro::Validacao("Essa skin não está mais guardada neste computador.".into());
    let png = ler_png(raiz, hash).ok_or_else(sumiu)?;
    let slim = alterar(raiz, uuid, |d| {
        let slim = d.item(hash)?.slim;
        d.usar(hash, slim, None, agora);
        (d.pendente, d.trocada_em) = (true, agora);
        Some(slim)
    })?;
    Ok((png, slim.ok_or_else(sumiu)?))
}

/// A conta aceitou a troca. Se a pessoa já escolheu outra enquanto isso, a outra continua pendente.
pub fn confirmar(raiz: &Path, uuid: &str, hash: &str, url: Option<String>, agora: i64) -> Resultado<()> {
    alterar(raiz, uuid, |d| {
        if d.ativa.as_deref() == Some(hash) {
            (d.pendente, d.trocada_em) = (false, agora);
        }
        if let Some(u) = url {
            if let Some(i) = d.itens.iter_mut().find(|i| i.hash == hash) {
                i.url = Some(u.clone());
            }
            d.url = Some(u);
        }
    })
}

/// A Mojang recusou a imagem: volta para a que estava antes.
pub fn desfazer(raiz: &Path, uuid: &str, recusada: &str, antes: &DaConta) -> Resultado<()> {
    alterar(raiz, uuid, |d| {
        if d.ativa.as_deref() == Some(recusada) {
            d.ativa = antes.ativa.clone();
            d.pendente = antes.pendente && antes.ativa.as_deref() != Some(recusada);
        }
    })
}

/// Voltou para a skin padrão; o histórico fica.
pub fn usar_padrao(raiz: &Path, uuid: &str, agora: i64) -> Resultado<()> {
    alterar(raiz, uuid, |d| (d.ativa, d.pendente, d.trocada_em) = (None, false, agora))
}

/// Skin ativa e se o modelo é slim.
pub fn ativa(raiz: &Path, uuid: &str) -> Option<(Vec<u8>, bool)> {
    let d = ler(raiz, uuid)?;
    let i = d.item_ativo()?;
    Some((ler_png(raiz, &i.hash)?, i.slim))
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// Imagem guardada como data URL, para as miniaturas.
pub fn imagem(raiz: &Path, hash: &str) -> Option<String> {
    ler_png(raiz, hash).map(|p| data_url(&p))
}

/// O que a tela mostra para a conta: a guardada, sem rede. Antes da primeira busca (ou se o arquivo
/// sumiu), o endereço que veio no login.
pub fn para_a_tela(raiz: &Path, uuid: &str, do_login: Option<String>) -> Option<String> {
    let Some(d) = ler(raiz, uuid) else { return do_login };
    let Some(hash) = &d.ativa else { return None };
    imagem(raiz, hash).or(do_login)
}

/// Vê se a skin da conta mudou fora daqui e guarda a nova. `true` quando a ativa mudou.
pub async fn sincronizar(http: &reqwest::Client, raiz: &Path, uuid: &str) -> Resultado<bool> {
    let antes = ler(raiz, uuid);
    let agora = chrono::Utc::now().timestamp_millis();
    if antes.as_ref().is_some_and(|d| !pode_receber(d, agora)) {
        return Ok(false);
    }
    let da_mojang = crate::skins::do_perfil(http, uuid).await?;
    let url = da_mojang.as_ref().map(|s| s.url.clone());
    if antes.as_ref().is_some_and(|d| !falta_receber(raiz, d, url.as_deref())) {
        return Ok(false);
    }
    let nova = match da_mojang {
        None => None,
        Some(s) => {
            let guardado = antes.as_ref().and_then(|d| d.itens.iter().find(|i| i.url.as_deref() == Some(&s.url)));
            let png = match guardado.and_then(|i| ler_png(raiz, &i.hash)) {
                Some(p) => p,
                None => crate::skins::baixar(http, &s.url).await.ok_or_else(|| Erro::ForaDoAr("Não deu para baixar a skin.".into()))?,
            };
            Some((png, s))
        }
    };
    receber(raiz, uuid, nova, antes.map_or(0, |d| d.trocada_em), agora)
}

/// Com troca pendente ou recente, o que vale é o que a pessoa escolheu aqui.
fn pode_receber(d: &DaConta, agora: i64) -> bool {
    !d.pendente && agora - d.trocada_em >= ESPERA_APOS_TROCA_MS
}

/// A conta tem outra skin, ou a imagem da ativa não está no disco.
fn falta_receber(raiz: &Path, d: &DaConta, url: Option<&str>) -> bool {
    d.url.as_deref() != url
        || match &d.ativa {
            Some(h) => ler_png(raiz, h).is_none(),
            None => url.is_some(),
        }
}

/// Guarda o que veio da conta, a não ser que a pessoa tenha trocado a skin durante a busca.
fn receber(raiz: &Path, uuid: &str, nova: Option<(Vec<u8>, crate::skins::DaMojang)>, trocada_em: i64, agora: i64) -> Resultado<bool> {
    let nova = match nova {
        Some((png, s)) => Some((gravar_imagem(raiz, &png)?, s)),
        None => None,
    };
    alterar(raiz, uuid, |d| {
        if d.pendente || d.trocada_em != trocada_em {
            return false;
        }
        let anterior = d.ativa.take();
        d.url = nova.as_ref().map(|(_, s)| s.url.clone());
        if let Some((hash, s)) = nova {
            d.usar(&hash, s.slim, Some(s.url), agora);
        }
        d.ativa != anterior
    })
}

/// Deixa a skin ativa onde o mod lê (`<instância>/ligeirinho/skin/<uuid>-<modelo>.png`): o jogo mostra
/// sem esperar a Mojang e sem internet.
pub fn para_o_jogo(raiz: &Path, uuid: &str, instancia: &Path) -> Resultado<()> {
    let uuid_ok = crate::skins::uuid_limpo(uuid).ok_or_else(|| Erro::Validacao("Jogador inválido.".into()))?;
    let destino = instancia.join("ligeirinho").join("skin");
    let nome = |slim: bool| format!("{uuid_ok}-{}.png", if slim { "slim" } else { "classica" });
    let skin = ativa(raiz, uuid);
    let modelo = skin.as_ref().map(|(_, slim)| *slim);
    if let Some((png, slim)) = skin {
        crate::arquivos::gravar_na_pasta(&destino, &nome(slim), png)?;
    }
    for slim in [true, false].into_iter().filter(|s| modelo != Some(*s)) {
        let _ = std::fs::remove_file(destino.join(nome(slim)));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::skins::DaMojang;

    const ANA: &str = "069a79f444e94726a5befca90e38aaf5";
    const DEPOIS: i64 = ESPERA_APOS_TROCA_MS + 1_000_000;

    /// PNG 64×64 de uma cor só.
    fn skin(cor: [u8; 4], compressao: png::Compression) -> Vec<u8> {
        let mut saida = Vec::new();
        let mut e = png::Encoder::new(&mut saida, 64, 64);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(compressao);
        e.write_header().unwrap().write_image_data(&cor.repeat(64 * 64)).unwrap();
        saida
    }

    fn cor(n: u8) -> Vec<u8> {
        skin([n, 0, 0, 255], png::Compression::Balanced)
    }

    fn da_mojang(png: Vec<u8>, id: &str) -> Option<(Vec<u8>, DaMojang)> {
        Some((png, DaMojang { url: format!("https://textures.minecraft.net/texture/{id}"), slim: false }))
    }

    fn sem_rede() -> reqwest::Client {
        reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap()).build().unwrap()
    }

    #[test]
    fn hash_e_da_imagem_e_nao_do_arquivo() {
        let (a, b) = (cor(1), skin([1, 0, 0, 255], png::Compression::NoCompression));
        assert_ne!(a, b);
        assert_eq!(hash_da_imagem(&a).unwrap(), hash_da_imagem(&b).unwrap());
        assert_ne!(hash_da_imagem(&a).unwrap(), hash_da_imagem(&cor(2)).unwrap());
        // Pixel invisível: a cor por baixo não importa.
        let invisivel = |n| hash_da_imagem(&skin([n, n, n, 0], png::Compression::Balanced)).unwrap();
        assert_eq!(invisivel(0), invisivel(9));
        assert!(hash_da_imagem(b"GIF89a").is_err());
    }

    #[test]
    fn skin_nova_da_conta_entra_no_historico_e_vira_ativa() {
        let d = tempfile::tempdir().unwrap();
        assert!(receber(d.path(), ANA, da_mojang(cor(1), "a"), 0, 1).unwrap());
        assert!(receber(d.path(), ANA, da_mojang(cor(2), "b"), 0, 2).unwrap());
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.itens.len(), h.ativa.as_deref()), (2, Some(h.itens[0].hash.as_str())));
        // A primeira de novo, com outro endereço: sem duplicar, e volta a ser a ativa.
        assert!(receber(d.path(), ANA, da_mojang(cor(1), "c"), 0, 3).unwrap());
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.itens.len(), h.ativa.as_deref()), (2, Some(h.itens[1].hash.as_str())));
        // Conta sem skin própria: volta à padrão e o histórico fica.
        assert!(receber(d.path(), ANA, None, 0, 4).unwrap());
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.ativa, h.itens.len()), (None, 2));
    }

    #[test]
    fn troca_do_historico_fica_pendente_ate_a_conta_aceitar() {
        let d = tempfile::tempdir().unwrap();
        receber(d.path(), ANA, da_mojang(cor(1), "a"), 0, 1).unwrap();
        receber(d.path(), ANA, da_mojang(cor(2), "b"), 0, 2).unwrap();
        let primeira = ler(d.path(), ANA).unwrap().itens[1].hash.clone();

        assert_eq!(usar_do_historico(d.path(), ANA, &primeira, 10).unwrap(), (cor(1), false));
        let h = ler(d.path(), ANA).unwrap();
        assert!(h.pendente && h.ativa.as_deref() == Some(&primeira));
        assert!(!pode_receber(&h, DEPOIS), "a conta não passa por cima da escolha");

        confirmar(d.path(), ANA, &primeira, Some("https://textures.minecraft.net/texture/z".into()), 20).unwrap();
        let h = ler(d.path(), ANA).unwrap();
        assert!(!h.pendente && !pode_receber(&h, 30) && pode_receber(&h, DEPOIS));
        assert!(!falta_receber(d.path(), &h, Some("https://textures.minecraft.net/texture/z")));
        assert!(falta_receber(d.path(), &h, Some("https://textures.minecraft.net/texture/outra")));

        assert!(usar_do_historico(d.path(), ANA, "../../contas", 40).is_err());
        assert!(usar_do_historico(d.path(), ANA, &"0".repeat(64), 40).is_err());
    }

    #[test]
    fn troca_durante_a_busca_vence_e_recusa_volta_a_anterior() {
        let d = tempfile::tempdir().unwrap();
        receber(d.path(), ANA, da_mojang(cor(1), "a"), 0, 1).unwrap();
        let antes = ler(d.path(), ANA).unwrap();
        let nova = usar_nova(d.path(), ANA, &cor(2), true, 10).unwrap();
        assert!(!receber(d.path(), ANA, da_mojang(cor(3), "c"), 0, 11).unwrap());
        assert_eq!(ler(d.path(), ANA).unwrap().ativa, Some(nova.clone()));

        desfazer(d.path(), ANA, &nova, &antes).unwrap();
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.ativa, h.pendente), (antes.ativa, false));
    }

    #[test]
    fn importada_entra_no_historico_sem_virar_ativa() {
        let d = tempfile::tempdir().unwrap();
        receber(d.path(), ANA, da_mojang(cor(1), "a"), 0, 1).unwrap();
        let ativa = ler(d.path(), ANA).unwrap().ativa;
        let hash = guardar(d.path(), ANA, &cor(2), true, 5).unwrap();
        guardar(d.path(), ANA, &cor(2), false, 6).unwrap();
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.ativa, h.pendente, h.itens.len()), (ativa, false, 2));
        assert_eq!((h.itens[0].hash.as_str(), h.itens[0].slim), (hash.as_str(), true));
        // Usar depois com o modelo escolhido: a mesma entrada, com o modelo novo.
        usar_nova(d.path(), ANA, &cor(2), false, 7).unwrap();
        let h = ler(d.path(), ANA).unwrap();
        assert_eq!((h.ativa.as_deref(), h.itens.len(), h.itens[0].slim), (Some(hash.as_str()), 2, false));
    }

    #[tokio::test]
    async fn sem_internet_a_tela_e_o_jogo_usam_a_guardada() {
        let d = tempfile::tempdir().unwrap();
        let login = Some("https://textures.minecraft.net/texture/login".to_string());
        assert_eq!(para_a_tela(d.path(), ANA, login.clone()), login);
        receber(d.path(), ANA, da_mojang(cor(1), "a"), 0, 1).unwrap();

        assert!(sincronizar(&sem_rede(), d.path(), ANA).await.is_err());
        assert_eq!(para_a_tela(d.path(), ANA, login.clone()), Some(data_url(&cor(1))));

        let inst = d.path().join("inst");
        let no_jogo = |modelo: &str| inst.join("ligeirinho").join("skin").join(format!("{ANA}-{modelo}.png"));
        para_o_jogo(d.path(), ANA, &inst).unwrap();
        assert_eq!(std::fs::read(no_jogo("classica")).unwrap(), cor(1));
        usar_nova(d.path(), ANA, &cor(2), true, 5).unwrap();
        para_o_jogo(d.path(), ANA, &inst).unwrap();
        assert!(!no_jogo("classica").exists() && no_jogo("slim").exists());

        usar_padrao(d.path(), ANA, 6).unwrap();
        para_o_jogo(d.path(), ANA, &inst).unwrap();
        assert!(!no_jogo("slim").exists());
        assert_eq!(para_a_tela(d.path(), ANA, login), None);
    }
}
