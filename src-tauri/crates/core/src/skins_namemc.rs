//! Importar a skin de outro jogador: pelo nick, pelo UUID, por link do NameMC ou da Mojang.
//!
//! O NameMC tem Cloudflare na frente do site, então a página nunca é lida: o link de perfil só serve
//! para tirar o nick (a skin vem da Mojang), e o de skin vira o PNG direto em `s.namemc.com`.
//! Só fala com os hosts de [`HOSTS`], sem seguir redirecionamento para fora deles.

use std::io::Cursor;
use std::time::Duration;

use serde::Serialize;

use crate::{Erro, Resultado};

/// Os únicos hosts com que a importação fala.
const HOSTS: [&str; 5] = ["s.namemc.com", "textures.minecraft.net", "api.minecraftservices.com", "api.mojang.com", "sessionserver.mojang.com"];
/// Teto de qualquer resposta (skin de verdade tem poucos KB; o perfil, menos ainda).
const MAX_RESPOSTA: usize = 64 * 1024;
const PERFIL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";
const BUSCA_NICK: [&str; 2] = ["https://api.minecraftservices.com/minecraft/profile/lookup/name", "https://api.mojang.com/users/profiles/minecraft"];

/// De onde vem a skin, já conferido.
#[derive(Debug, Clone, PartialEq)]
pub enum Origem {
    Nick(String),
    /// 32 hex minúsculos.
    Uuid(String),
    /// Id da skin no NameMC (`namemc.com/skin/<id>`).
    NameMc(String),
    /// Hash da textura em `textures.minecraft.net`.
    Textura(String),
}

/// Skin baixada e validada, ainda não aplicada.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Importada {
    pub png: Vec<u8>,
    pub slim: bool,
    /// O modelo veio da Mojang; senão é palpite pelos braços e a pessoa confere.
    pub modelo_conhecido: bool,
    /// Nick do dono, quando se sabe.
    pub nome: Option<String>,
}

fn invalida() -> Erro {
    Erro::Validacao("Digite um nick do Minecraft ou cole um link do NameMC (perfil ou skin) ou de textures.minecraft.net.".into())
}

fn nick_valido(s: &str) -> bool {
    (1..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn nick_ou_uuid(s: &str) -> Option<Origem> {
    if nick_valido(s) {
        return Some(Origem::Nick(s.into()));
    }
    // UUID só com hífens no lugar certo ou sem nenhum.
    let formato_ok = s.len() == 32 || (s.len() == 36 && [8, 13, 18, 23].iter().all(|&i| s.as_bytes()[i] == b'-'));
    formato_ok.then(|| crate::skins::uuid_limpo(s)).flatten().map(Origem::Uuid)
}

fn hex(s: &str, tamanho: std::ops::RangeInclusive<usize>) -> bool {
    tamanho.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Entende o que a pessoa digitou: nick, UUID ou link. Não acessa a rede.
pub fn entender(entrada: &str) -> Resultado<Origem> {
    let e = entrada.trim();
    if e.is_empty() || e.len() > 300 {
        return Err(invalida());
    }
    if !e.contains(['/', ':', '.']) {
        return nick_ou_uuid(e).ok_or_else(invalida);
    }
    let com_esquema = if e.contains("://") { e.to_string() } else { format!("https://{e}") };
    let url = url::Url::parse(&com_esquema).map_err(|_| invalida())?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err(Erro::Validacao("Esse link não é aceito. Use um link do NameMC ou de textures.minecraft.net.".into()));
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let partes: Vec<&str> = url.path_segments().map(|p| p.filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    // NameMC em outro idioma (pt.namemc.com): o link só é lido, nunca aberto.
    let namemc = host == "namemc.com" || host.strip_suffix(".namemc.com").is_some_and(|l| l.len() == 2 && l.bytes().all(|b| b.is_ascii_lowercase()));
    let origem = match (host, partes.as_slice()) {
        (_, ["profile", perfil]) if namemc => {
            // `<nick>.<n>`: o número só separa nicks repetidos no NameMC.
            let perfil = match perfil.rsplit_once('.') {
                Some((nick, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => nick,
                _ => perfil,
            };
            nick_ou_uuid(perfil)
        }
        (_, ["skin", id]) if namemc => hex(id, 8..=64).then(|| Origem::NameMc(id.to_ascii_lowercase())),
        ("s.namemc.com", ["i", arquivo]) => arquivo.strip_suffix(".png").filter(|id| hex(id, 8..=64)).map(|id| Origem::NameMc(id.to_ascii_lowercase())),
        ("textures.minecraft.net", ["texture", h]) => hex(h, 16..=128).then(|| Origem::Textura(h.to_ascii_lowercase())),
        _ if namemc || host == "textures.minecraft.net" => None,
        _ => return Err(Erro::Validacao("Esse link não é do NameMC nem da Mojang. Cole o link do perfil ou da skin no NameMC.".into())),
    };
    origem.ok_or_else(|| Erro::Validacao("Esse link do NameMC não é de um perfil nem de uma skin.".into()))
}

/// Redirecionamento só dentro dos hosts permitidos, por HTTPS.
fn pode_ir(url: &url::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|h| HOSTS.contains(&h)) && url.port().is_none()
}

/// Cliente próprio da importação: não segue redirecionamento para outros hosts.
pub fn cliente() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("LigeirinhoLauncher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(|t| if t.previous().len() < 3 && pode_ir(t.url()) { t.follow() } else { t.stop() }))
        .build()
        .expect("cliente HTTP")
}

/// GET com teto de tamanho. Devolve o status e o corpo; sem resposta é `ForaDoAr`.
async fn buscar(http: &reqwest::Client, url: &str, servico: &str) -> Resultado<(u16, Vec<u8>)> {
    let fora = || Erro::ForaDoAr(format!("Não deu para falar com {servico}. Verifique a internet e tente de novo."));
    if !url::Url::parse(url).is_ok_and(|u| pode_ir(&u)) {
        return Err(invalida());
    }
    let mut r = http.get(url).send().await.map_err(|_| fora())?;
    let status = r.status().as_u16();
    let grande = || Erro::Validacao("O arquivo é grande demais para ser uma skin.".into());
    if r.content_length().is_some_and(|n| n as usize > MAX_RESPOSTA) {
        return Err(grande());
    }
    let mut corpo = Vec::new();
    while let Some(pedaco) = r.chunk().await.map_err(|_| fora())? {
        corpo.extend_from_slice(&pedaco);
        if corpo.len() > MAX_RESPOSTA {
            return Err(grande());
        }
    }
    Ok((status, corpo))
}

fn muitas_buscas() -> Erro {
    Erro::Api("A Mojang pediu um tempo: muitas buscas seguidas. Espere um minuto e tente de novo.".into())
}

/// UUID e nick (com as maiúsculas certas) pelo nick.
async fn uuid_do_nick(http: &reqwest::Client, nick: &str) -> Resultado<(String, String)> {
    let mut ultimo = None;
    for base in BUSCA_NICK {
        let (status, corpo) = match buscar(http, &format!("{base}/{nick}"), "a Mojang").await {
            Ok(r) => r,
            Err(e) => {
                ultimo = Some(e);
                continue;
            }
        };
        match status {
            200 => {
                let v: serde_json::Value = serde_json::from_slice(&corpo).unwrap_or_default();
                let id = v.get("id").and_then(|i| i.as_str()).and_then(crate::skins::uuid_limpo);
                let nome = v.get("name").and_then(|n| n.as_str()).filter(|n| nick_valido(n)).unwrap_or(nick);
                if let Some(id) = id {
                    return Ok((id, nome.into()));
                }
            }
            204 | 404 => return Err(Erro::Validacao(format!("Não existe jogador do Minecraft (original) com o nick {nick}."))),
            429 => ultimo = Some(muitas_buscas()),
            _ => {}
        }
    }
    Err(ultimo.unwrap_or_else(|| Erro::ForaDoAr("A Mojang não respondeu direito agora. Tente de novo daqui a pouco.".into())))
}

/// Skin atual do jogador na Mojang, com o modelo certo.
async fn do_jogador(http: &reqwest::Client, uuid: &str, nick: Option<String>) -> Resultado<Importada> {
    let (status, corpo) = buscar(http, &format!("{PERFIL}/{uuid}"), "a Mojang").await?;
    let perfil: serde_json::Value = match status {
        200 => serde_json::from_slice(&corpo).map_err(|_| Erro::ForaDoAr("A Mojang mandou um perfil que não deu para ler.".into()))?,
        204 | 404 => return Err(Erro::Validacao("Não existe jogador do Minecraft (original) com esse UUID.".into())),
        429 => return Err(muitas_buscas()),
        s => return Err(Erro::ForaDoAr(format!("A Mojang respondeu com erro {s}. Tente de novo daqui a pouco."))),
    };
    let nome = nick.or_else(|| perfil.get("name").and_then(|n| n.as_str()).filter(|n| nick_valido(n)).map(String::from));
    let Some(skin) = crate::skins::ler_do_perfil(&perfil)? else {
        let quem = nome.as_deref().unwrap_or("Esse jogador");
        return Err(Erro::Validacao(format!("{quem} usa a skin padrão do Minecraft: não tem skin para importar.")));
    };
    let png = crate::skins::baixar(http, &skin.url).await.ok_or_else(|| Erro::ForaDoAr("Não deu para baixar a imagem da skin na Mojang. Tente de novo.".into()))?;
    Ok(Importada { png, slim: skin.slim, modelo_conhecido: true, nome })
}

/// PNG solto (NameMC ou textura da Mojang): o modelo não vem junto, vai o palpite.
async fn png_solto(http: &reqwest::Client, url: &str, servico: &str, nao_existe: &str) -> Resultado<Importada> {
    let (status, png) = buscar(http, url, servico).await?;
    let e_png = png.starts_with(b"\x89PNG\r\n\x1a\n");
    match status {
        200 if e_png => Ok(Importada { slim: palpite_slim(&png), png, modelo_conhecido: false, nome: None }),
        404 | 410 => Err(Erro::Validacao(nao_existe.into())),
        // Bloqueio do Cloudflare (403/503) ou página de desafio no lugar da imagem.
        _ if servico == "o NameMC" => Err(Erro::Api(
            "O NameMC bloqueou o download dessa skin agora. Tente pelo nick do jogador, ou baixe o PNG no site e use “Escolher arquivo”.".into(),
        )),
        s => Err(Erro::ForaDoAr(format!("A Mojang respondeu com erro {s}. Tente de novo daqui a pouco."))),
    }
}

/// Baixa a skin de `entrada` (nick, UUID ou link) e confere que serve como skin.
pub async fn importar(http: &reqwest::Client, entrada: &str) -> Resultado<Importada> {
    let importada = match entender(entrada)? {
        Origem::Nick(nick) => {
            let (uuid, nome) = uuid_do_nick(http, &nick).await?;
            do_jogador(http, &uuid, Some(nome)).await?
        }
        Origem::Uuid(uuid) => do_jogador(http, &uuid, None).await?,
        Origem::NameMc(id) => png_solto(http, &format!("https://s.namemc.com/i/{id}.png"), "o NameMC", "Essa skin não existe no NameMC.").await?,
        Origem::Textura(h) => {
            png_solto(http, &format!("https://textures.minecraft.net/texture/{h}"), "a Mojang", "Essa textura não existe na Mojang.").await?
        }
    };
    crate::skins::validar_png(&importada.png).map_err(|e| Erro::Validacao(e.into()))?;
    Ok(importada)
}

/// Palpite do modelo pela imagem: no slim, a ponta de baixo do braço direito tem 3 px e sobra
/// uma faixa transparente (x 50–51, y 16–19). Formato antigo (64×32) é sempre clássico.
pub fn palpite_slim(png: &[u8]) -> bool {
    let mut leitor = png::Decoder::new(Cursor::new(png));
    leitor.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let Ok(mut leitor) = leitor.read_info() else { return false };
    if (leitor.info().width, leitor.info().height) != (64, 64) {
        return false;
    }
    let mut pixels = vec![0; leitor.output_buffer_size().unwrap_or(64 * 64 * 4)];
    let Ok(saida) = leitor.next_frame(&mut pixels) else { return false };
    let bpp = if saida.color_type == png::ColorType::GrayscaleAlpha { 2 } else { 4 };
    (16..20).all(|y| (50..52).all(|x| pixels.get((y * 64 + x) * bpp + bpp - 1) == Some(&0)))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ok(e: &str) -> Origem {
        entender(e).unwrap_or_else(|err| panic!("{e}: {err}"))
    }

    #[test]
    fn entende_nick_e_uuid() {
        assert_eq!(ok("Notch"), Origem::Nick("Notch".into()));
        assert_eq!(ok("  jeb_ \n"), Origem::Nick("jeb_".into()));
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        assert_eq!(ok("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"), Origem::Uuid(uuid.into()));
        assert_eq!(ok(uuid), Origem::Uuid(uuid.into()));
        for ruim in ["", "um nick", "nick_grande_demais_x", "çã", "Notch!", "../x", "069a79f4-44e9-4726-a5be-fca90e38aaf5-"] {
            assert!(entender(ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn entende_links_do_namemc() {
        let notch = Origem::Nick("Notch".into());
        for link in [
            "https://namemc.com/profile/Notch",
            "https://namemc.com/profile/Notch.1",
            "http://www.namemc.com/profile/Notch.23/",
            "namemc.com/profile/Notch?q=1#x",
            "https://pt.namemc.com/profile/Notch",
            "https://NameMC.com/profile/Notch",
        ] {
            assert_eq!(ok(link), notch, "{link}");
        }
        assert_eq!(ok("https://namemc.com/profile/069a79f4-44e9-4726-a5be-fca90e38aaf5"), Origem::Uuid("069a79f444e94726a5befca90e38aaf5".into()));
        assert_eq!(ok("https://namemc.com/skin/12b92a9206470fe2"), Origem::NameMc("12b92a9206470fe2".into()));
        assert_eq!(ok("https://s.namemc.com/i/12B92A9206470FE2.png"), Origem::NameMc("12b92a9206470fe2".into()));
        let h = "292009a4925b58f02c77dadc3ecef07ea4c7472f64e0fdc32ce5522489362680";
        assert_eq!(ok(&format!("http://textures.minecraft.net/texture/{h}")), Origem::Textura(h.into()));
    }

    #[test]
    fn recusa_links_ruins_e_outros_hosts() {
        for ruim in [
            "https://evil.com/profile/Notch",
            "https://namemc.com.evil.com/profile/Notch",
            "https://evilnamemc.com/profile/Notch",
            "https://namemc.com@evil.com/profile/Notch",
            "https://user@namemc.com/profile/Notch",
            "https://namemc.com:8443/profile/Notch",
            "ftp://namemc.com/profile/Notch",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://namemc.com/search?q=Notch",
            "https://namemc.com/profile/Not ch",
            "https://namemc.com/profile/a/b",
            "https://namemc.com/skin/../../x",
            "https://namemc.com/skin/nao-e-hex",
            "https://s.namemc.com/i/12b92a9206470fe2.gif",
            "https://s.namemc.com/3d/skin/body.png?id=12b92a9206470fe2",
            "https://textures.minecraft.net/texture/zz",
            "https://abc.def.namemc.com/profile/Notch",
            "https://minecraft.net/texture/abc",
            "http://127.0.0.1/skin.png",
        ] {
            assert!(entender(ruim).is_err(), "{ruim}");
        }
    }

    #[test]
    fn so_redireciona_para_hosts_permitidos() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert!(pode_ir(&u("https://s.namemc.com/i/abc.png")));
        assert!(pode_ir(&u("https://textures.minecraft.net/texture/abc")));
        assert!(!pode_ir(&u("http://textures.minecraft.net/texture/abc")));
        assert!(!pode_ir(&u("https://namemc.com/skin/abc")), "a página do NameMC nunca é aberta");
        assert!(!pode_ir(&u("https://evil.com/x.png")));
        assert!(!pode_ir(&u("https://s.namemc.com:444/i/abc.png")));
    }

    /// PNG 64×`altura`, com `braco` pintando a faixa x 50–51 / y 16–19.
    fn skin(altura: u32, cor: png::ColorType, braco: bool) -> Vec<u8> {
        let bpp = if cor == png::ColorType::Rgba { 4 } else { 3 };
        let mut pixels = vec![0u8; 64 * altura as usize * bpp];
        // Corpo opaco em algum lugar, para não ser uma imagem vazia.
        pixels[..bpp].fill(255);
        if braco {
            for y in 16..20 {
                for x in 50..52 {
                    pixels[(y * 64 + x) * bpp..][..bpp].fill(255);
                }
            }
        }
        let mut saida = Vec::new();
        let mut e = png::Encoder::new(&mut saida, 64, altura);
        e.set_color(cor);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&pixels).unwrap();
        saida
    }

    #[test]
    fn palpite_do_modelo_pelos_bracos() {
        assert!(palpite_slim(&skin(64, png::ColorType::Rgba, false)));
        assert!(!palpite_slim(&skin(64, png::ColorType::Rgba, true)));
        // Sem transparência nenhuma, os braços são cheios: clássico.
        assert!(!palpite_slim(&skin(64, png::ColorType::Rgb, false)));
        assert!(!palpite_slim(&skin(32, png::ColorType::Rgba, false)), "formato antigo é sempre clássico");
        assert!(!palpite_slim(b"\x89PNG\r\n\x1a\nlixo"));
        assert!(crate::skins::validar_png(&skin(64, png::ColorType::Rgba, false)).is_ok());
    }

    #[tokio::test]
    async fn sem_internet_da_erro_claro() {
        let http = reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap()).build().unwrap();
        let e = importar(&http, "https://namemc.com/skin/12b92a9206470fe2").await.unwrap_err();
        assert!(matches!(e, Erro::ForaDoAr(_)), "{e}");
        assert!(importar(&http, "https://evil.com/x.png").await.is_err());
    }

    /// Com rede: `cargo test -p ligeirinho-core skins_namemc -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn importa_de_verdade() {
        let http = cliente();
        let i = importar(&http, "https://namemc.com/profile/Notch.1").await.unwrap();
        assert_eq!((i.nome.as_deref(), i.modelo_conhecido, i.slim), (Some("Notch"), true, false));
        let jeb = importar(&http, "jeb_").await.unwrap();
        assert!(jeb.png.starts_with(b"\x89PNG"));
        let h = "292009a4925b58f02c77dadc3ecef07ea4c7472f64e0fdc32ce5522489362680";
        let t = importar(&http, &format!("https://textures.minecraft.net/texture/{h}")).await.unwrap();
        assert!(!t.modelo_conhecido);
        assert!(importar(&http, "nick_que_nao_existe_").await.is_err());
        // O Cloudflare do NameMC pode bloquear: aí o erro é o claro, não um genérico.
        match importar(&http, "https://namemc.com/skin/12b92a9206470fe2").await {
            Ok(i) => assert!(!i.modelo_conhecido),
            Err(e) => assert!(matches!(e, Erro::Api(_) | Erro::Validacao(_)), "{e}"),
        }
    }
}
