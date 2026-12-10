//! Skin de qualquer jogador pelo UUID (para a cabeça dos amigos), pelo sessionserver da Mojang.
//! A Mojang limita as consultas, então cada UUID fica em cache por 6 horas (memória).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;

const PERFIL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";
const VALIDADE: Duration = Duration::from_secs(6 * 3600);

static CACHE: Mutex<Option<HashMap<String, (Instant, Option<String>)>>> = Mutex::new(None);

/// UUID com ou sem hífens → 32 hex minúsculos.
fn uuid_limpo(uuid: &str) -> Option<String> {
    let u: String = uuid.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    (u.len() == 32 && u.chars().all(|c| c.is_ascii_hexdigit())).then_some(u)
}

/// URL da textura da skin dentro do `textures` (base64 de um JSON) do perfil.
fn url_da_skin(perfil: &serde_json::Value) -> Option<String> {
    let valor = perfil.get("properties")?.as_array()?.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))?.get("value")?.as_str()?;
    let json: serde_json::Value = serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(valor).ok()?).ok()?;
    crate::contas::microsoft::skin_segura(json.pointer("/textures/SKIN/url")?.as_str()?)
}

/// Skin do jogador (`https://textures.minecraft.net/...`), ou `None` (sem skin própria, UUID que
/// não existe, ou sem internet). Erros não são guardados no cache por muito tempo.
pub async fn de(http: &reqwest::Client, uuid: &str) -> Option<String> {
    let u = uuid_limpo(uuid)?;
    if let Some((quando, url)) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(&u).cloned())
        && quando.elapsed() < VALIDADE
    {
        return url;
    }
    let r = http.get(format!("{PERFIL}/{u}")).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let url = r.json::<serde_json::Value>().await.ok().as_ref().and_then(url_da_skin);
    CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(u, (Instant::now(), url.clone()));
    url
}

#[cfg(test)]
mod testes {
    use super::*;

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
