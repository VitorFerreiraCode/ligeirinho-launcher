//! Skin de qualquer jogador pelo UUID (para a cabeça dos amigos), pelo sessionserver da Mojang.
//! A Mojang limita as consultas, então cada UUID fica em cache por 6 horas (memória).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;

const PERFIL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";
const VALIDADE: Duration = Duration::from_secs(6 * 3600);

/// Cache em memória: chave → (quando guardou, valor).
type Cache<V> = Mutex<Option<HashMap<String, (Instant, V)>>>;

static CACHE: Cache<Option<String>> = Mutex::new(None);

/// O valor guardado para `chave`, se ainda está dentro da validade.
fn do_cache<V: Clone>(cache: &Cache<V>, chave: &str) -> Option<V> {
    let (quando, valor) = cache.lock().unwrap().as_ref().and_then(|c| c.get(chave).cloned())?;
    (quando.elapsed() < VALIDADE).then_some(valor)
}

fn guardar<V>(cache: &Cache<V>, chave: String, valor: V) {
    cache.lock().unwrap().get_or_insert_with(HashMap::new).insert(chave, (Instant::now(), valor));
}

/// UUID com ou sem hífens → 32 hex minúsculos.
pub(crate) fn uuid_limpo(uuid: &str) -> Option<String> {
    let u: String = uuid.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    (u.len() == 32 && u.chars().all(|c| c.is_ascii_hexdigit())).then_some(u)
}

/// `textures` (base64 de um JSON) do perfil.
fn texturas(perfil: &serde_json::Value) -> Option<serde_json::Value> {
    let valor = perfil.get("properties")?.as_array()?.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))?.get("value")?.as_str()?;
    serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(valor).ok()?).ok()
}

/// URL da textura da skin do perfil.
fn url_da_skin(perfil: &serde_json::Value) -> Option<String> {
    crate::contas::microsoft::skin_segura(texturas(perfil)?.pointer("/textures/SKIN/url")?.as_str()?)
}

/// Skin da conta como está na Mojang.
#[derive(Debug, Clone, PartialEq)]
pub struct DaMojang {
    pub url: String,
    pub slim: bool,
}

/// Skin do perfil: `Ok(None)` é a padrão; perfil que não dá para entender é erro, para não ser
/// confundido com "sem skin".
pub(crate) fn ler_do_perfil(perfil: &serde_json::Value) -> crate::Resultado<Option<DaMojang>> {
    let ruim = || crate::Erro::ForaDoAr("A Mojang mandou um perfil que não deu para ler.".into());
    let t = texturas(perfil).ok_or_else(ruim)?;
    if t.pointer("/textures/SKIN").is_none() {
        return Ok(None);
    }
    let slim = t.pointer("/textures/SKIN/metadata/model").and_then(|m| m.as_str()) == Some("slim");
    Ok(Some(DaMojang { url: url_da_skin(perfil).ok_or_else(ruim)?, slim }))
}

/// Skin atual da conta no perfil público da Mojang, sem cache e sem precisar do token.
pub async fn do_perfil(http: &reqwest::Client, uuid: &str) -> crate::Resultado<Option<DaMojang>> {
    let u = uuid_limpo(uuid).ok_or_else(|| crate::Erro::Validacao("Jogador inválido.".into()))?;
    ler_do_perfil(&crate::net::json(http, &format!("{PERFIL}/{u}")).await?)
}

/// Skin do jogador (`https://textures.minecraft.net/...`), ou `None` (sem skin própria, UUID que
/// não existe, ou sem internet). Erros não são guardados no cache por muito tempo.
pub async fn de(http: &reqwest::Client, uuid: &str) -> Option<String> {
    let u = uuid_limpo(uuid)?;
    if let Some(url) = do_cache(&CACHE, &u) {
        return url;
    }
    let r = http.get(format!("{PERFIL}/{u}")).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let url = r.json::<serde_json::Value>().await.ok().as_ref().and_then(url_da_skin);
    guardar(&CACHE, u, url.clone());
    url
}

/// PNG da textura, só do servidor da Mojang e até 64 KB.
pub(crate) async fn baixar(http: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let r = http.get(crate::contas::microsoft::skin_segura(url)?).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let bytes = r.bytes().await.ok()?;
    (bytes.len() <= 64 * 1024 && bytes.starts_with(b"\x89PNG")).then(|| bytes.to_vec())
}

/// PNG da skin como data URL, para o boneco 3D do launcher. Buscar pelo núcleo evita o cache do
/// webview, que pode servir a mesma imagem sem CORS (já usada pela cabeça) e estragar a textura.
/// Só aceita `https://textures.minecraft.net/texture/...`; guarda em memória por 6 horas.
pub async fn imagem(http: &reqwest::Client, url: &str) -> Option<String> {
    static IMAGENS: Cache<String> = Mutex::new(None);
    let url = crate::contas::microsoft::skin_segura(url)?;
    if let Some(dados) = do_cache(&IMAGENS, &url) {
        return Some(dados);
    }
    let bytes = baixar(http, &url).await?;
    let dados = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
    guardar(&IMAGENS, url, dados.clone());
    Some(dados)
}

// --- Trocar a skin da conta oficial --------------------------------------------------------
// Vai direto na API de perfil da Mojang com o token do Minecraft da conta Microsoft: a skin muda
// na conta oficial (site do Minecraft, qualquer launcher, qualquer servidor), não só no Ligeirinho.

const TROCAR: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
/// A Mojang recusa arquivos grandes; skins de verdade têm poucos KB.
const MAX_BYTES: usize = 24 * 1024;

/// Confere que é um PNG 64×64 (ou 64×32, formato antigo) antes de mandar.
pub fn validar_png(png: &[u8]) -> Result<(), &'static str> {
    if png.len() > MAX_BYTES {
        return Err("A skin precisa ter no máximo 24 KB.");
    }
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" {
        return Err("O arquivo precisa ser uma imagem PNG.");
    }
    let largura = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let altura = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    if largura != 64 || !(altura == 64 || altura == 32) {
        return Err("A skin precisa ter 64×64 pixels (ou 64×32, formato antigo).");
    }
    Ok(())
}

/// Endereço da skin ativa na resposta da troca (o perfil já atualizado).
fn url_ativa(perfil: &serde_json::Value) -> Option<String> {
    let ativa = perfil.get("skins")?.as_array()?.iter().find(|s| s.get("state").and_then(|e| e.as_str()) == Some("ACTIVE"))?;
    crate::contas::microsoft::skin_segura(ativa.get("url")?.as_str()?)
}

/// Troca a skin. `slim` = braços finos (3 px, modelo "Alex"); senão, clássico (4 px, "Steve").
/// Devolve o endereço novo, se a Mojang disser. `Erro::Validacao` é recusa da imagem: não adianta
/// tentar de novo.
pub async fn trocar(http: &reqwest::Client, token_minecraft: &str, png: Vec<u8>, slim: bool) -> crate::Resultado<Option<String>> {
    validar_png(&png).map_err(|e| crate::Erro::Validacao(e.into()))?;
    let arquivo = reqwest::multipart::Part::bytes(png)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(|e| crate::Erro::Validacao(e.to_string()))?;
    let form = reqwest::multipart::Form::new().text("variant", if slim { "slim" } else { "classic" }).part("file", arquivo);
    let r = http
        .post(TROCAR)
        .bearer_auth(token_minecraft)
        .multipart(form)
        .send()
        .await
        .map_err(|_| crate::Erro::Api("Não deu para falar com a Mojang. Verifique a internet.".into()))?;
    match r.status().as_u16() {
        200..=299 => {
            limpar_cache();
            Ok(r.json::<serde_json::Value>().await.ok().as_ref().and_then(url_ativa))
        }
        401 => Err(crate::Erro::Api("A Mojang não aceitou a sessão da conta. Entre de novo na tela Contas.".into())),
        400 => Err(crate::Erro::Validacao("A Mojang recusou essa imagem. Confira se é uma skin de 64×64.".into())),
        429 => Err(crate::Erro::Api("Muitas trocas em pouco tempo. Espere um minuto e tente de novo.".into())),
        s => Err(crate::Erro::Api(format!("A Mojang respondeu com erro {s}. Tente de novo daqui a pouco."))),
    }
}

/// Volta para a skin padrão da Mojang.
pub async fn resetar(http: &reqwest::Client, token_minecraft: &str) -> crate::Resultado<()> {
    let r = http
        .delete(format!("{TROCAR}/active"))
        .bearer_auth(token_minecraft)
        .send()
        .await
        .map_err(|_| crate::Erro::Api("Não deu para falar com a Mojang. Verifique a internet.".into()))?;
    if r.status().is_success() {
        limpar_cache();
        Ok(())
    } else {
        Err(crate::Erro::Api(format!("A Mojang respondeu com erro {}. Tente de novo daqui a pouco.", r.status().as_u16())))
    }
}

fn limpar_cache() {
    if let Ok(mut c) = CACHE.lock() {
        *c = None;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn valida_o_png_da_skin() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(64u32.to_be_bytes());
        png.extend(64u32.to_be_bytes());
        assert!(validar_png(&png).is_ok());
        let mut grande = png.clone();
        grande[20..24].copy_from_slice(&128u32.to_be_bytes());
        assert!(validar_png(&grande).is_err());
        assert!(validar_png(b"GIF89a................").is_err());
    }

    #[test]
    fn skin_padrao_nao_se_confunde_com_perfil_ruim() {
        let perfil = |t: serde_json::Value| {
            let valor = base64::engine::general_purpose::STANDARD.encode(t.to_string());
            serde_json::json!({ "properties": [{ "name": "textures", "value": valor }] })
        };
        let url = "http://textures.minecraft.net/texture/abc";
        let slim = perfil(serde_json::json!({ "textures": { "SKIN": { "url": url, "metadata": { "model": "slim" } } } }));
        assert_eq!(ler_do_perfil(&slim).unwrap(), Some(DaMojang { url: "https://textures.minecraft.net/texture/abc".into(), slim: true }));
        assert_eq!(ler_do_perfil(&perfil(serde_json::json!({ "textures": {} }))).unwrap(), None);
        assert!(ler_do_perfil(&serde_json::json!({ "id": "x" })).is_err());

        let troca = serde_json::json!({ "skins": [{ "state": "INACTIVE", "url": "http://x/y" }, { "state": "ACTIVE", "url": url }] });
        assert_eq!(url_ativa(&troca).as_deref(), Some("https://textures.minecraft.net/texture/abc"));
    }

    #[test]
    fn le_a_skin_do_perfil() {
        let tex = serde_json::json!({ "textures": { "SKIN": { "url": "http://textures.minecraft.net/texture/abc123" } } });
        let valor = base64::engine::general_purpose::STANDARD.encode(tex.to_string());
        let perfil = serde_json::json!({ "id": "x", "properties": [{ "name": "textures", "value": valor }] });
        assert_eq!(url_da_skin(&perfil).as_deref(), Some("https://textures.minecraft.net/texture/abc123"));
        let ruim = serde_json::json!({ "textures": { "SKIN": { "url": "http://evil.example/x" } } });
        let perfil = serde_json::json!({ "properties": [{ "name": "textures", "value": base64::engine::general_purpose::STANDARD.encode(ruim.to_string()) }] });
        assert_eq!(url_da_skin(&perfil), None);
        assert_eq!(uuid_limpo("069A79F4-44E9-4726-A5BE-FCA90E38AAF5").as_deref(), Some("069a79f444e94726a5befca90e38aaf5"));
        assert!(uuid_limpo("../x").is_none());
    }
}
