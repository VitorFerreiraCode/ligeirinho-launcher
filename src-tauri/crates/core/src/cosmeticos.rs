//! Cosméticos: cliente da API do backend do Ligeirinho (catálogo, itens do jogador e equipar).
//!
//! O login no backend é o mesmo de um servidor de Minecraft: o backend dá um desafio, o
//! launcher avisa a Mojang (`session/minecraft/join`) com o token da conta ativa e o backend
//! confirma com a Mojang. O token da Microsoft/Minecraft vai só para a Mojang; o token do
//! backend fica só na memória.
//!
//! Os modelos e as texturas não passam por aqui: o webview busca as URLs do catálogo direto
//! (a origem da API está liberada no CSP do `tauri.conf.json`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Semaphore};

use std::sync::Arc;

use crate::contas::Contas;
use crate::dispositivo::{Bloqueio, RemotoResumo, SessaoApi, MSG_OUTRO_COMPUTADOR};
use crate::paths::Pastas;
use crate::sessao::Sessao;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

/// Endereço da API: o mesmo do client (`client_mod::API`), com a de produção como padrão no release.
pub const API_URL: &str = crate::client_mod::API;

const MOJANG_JOIN: &str = "https://sessionserver.mojang.com/session/minecraft/join";

/// Nome da conta de desenvolvimento (`/v1/login/dev`), igual à sessão offline do jogo.
#[cfg(debug_assertions)]
const NOME_DEV: &str = "LigeirinhoDev";

/// Renova o token do backend com esta folga antes de vencer.
const FOLGA_TOKEN: i64 = 60 * 60;

/// Modelos e texturas baixados ao mesmo tempo, no máximo.
pub(crate) const DOWNLOADS: usize = 6;

const FORA_DO_AR: &str = "Não foi possível falar com o servidor de cosméticos. Ele pode estar fora do ar ou você pode estar sem internet. Tente de novo em alguns minutos.";

// --- Tipos da API -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Capa,
    Asas,
    Cabeca,
    Aura,
    /// Do catálogo (modelo + textura) ou um dos quatro feitos em código no mod (`pet-gato`…).
    Pet,
    /// Ao lado do nick; só tem imagem, sem modelo.
    Insignia,
}

const TIPOS: [(&str, Tipo); 6] = [
    ("capa", Tipo::Capa),
    ("asas", Tipo::Asas),
    ("cabeca", Tipo::Cabeca),
    ("aura", Tipo::Aura),
    ("pet", Tipo::Pet),
    ("insignia", Tipo::Insignia),
];

impl Tipo {
    pub fn chave(self) -> &'static str {
        crate::texto::chave_de(&TIPOS, &self)
    }

    pub fn de_texto(texto: &str) -> Option<Self> {
        crate::texto::por_chave(&TIPOS, texto)
    }
}

/// Quem pode usar o item e quando. A API é quem decide; aqui é só para a tela mostrar.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Regras {
    /// `premium`, `tester`, `selo:<id>`…; `None` = todo jogador.
    pub requer: Option<String>,
    pub evento: Option<String>,
    /// Período em ISO 8601 com fuso; `None` = sem limite.
    pub disponivel_de: Option<String>,
    pub disponivel_ate: Option<String>,
}

/// Item do catálogo, com `modelo` e `textura` já resolvidos para URLs da API.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub tipo: Tipo,
    pub nome: String,
    /// `None` só nas insígnias.
    pub modelo: Option<String>,
    pub textura: Option<String>,
    #[serde(flatten)]
    pub regras: Regras,
}

/// O catálogo do mod inteiro: os `extras` (pets e insígnias desenhados em código) e os `itens`, numa lista só.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Catalogo {
    pub versao: u32,
    pub itens: Vec<Item>,
}

/// Formato cru do catálogo: um item com tipo desconhecido (de uma versão futura) não pode
/// derrubar o catálogo inteiro, então o tipo chega como texto e é filtrado depois.
#[derive(Deserialize)]
struct CatalogoCru {
    versao: u32,
    itens: Vec<ItemCru>,
    #[serde(default)]
    extras: Vec<ItemCru>,
}

#[derive(Deserialize)]
struct ItemCru {
    id: String,
    tipo: String,
    nome: String,
    modelo: Option<String>,
    textura: Option<String>,
    #[serde(flatten)]
    regras: Regras,
}

/// Item equipado em cada slot; slot ausente no JSON vira `None`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Equipados {
    pub capa: Option<String>,
    pub asas: Option<String>,
    pub cabeca: Option<String>,
    pub aura: Option<String>,
    pub pet: Option<String>,
    pub insignia: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Eu {
    pub uuid: String,
    pub nome: String,
    pub itens: Vec<String>,
    pub equipados: Equipados,
}

#[derive(Deserialize)]
struct Desafio {
    #[serde(rename = "serverId")]
    server_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaLogin {
    token: String,
    uuid: String,
    expira_em: DateTime<Utc>,
}

#[derive(Deserialize)]
struct ErroApi {
    #[serde(default)]
    erro: String,
    #[serde(default)]
    mensagem: String,
}

/// Token do backend guardado em memória, preso ao jogador que fez o login.
#[derive(Debug, Clone)]
struct TokenApi {
    token: String,
    uuid: String,
    expira_em: DateTime<Utc>,
}

// --- Funções puras ----------------------------------------------------------------------------

/// Junta a base da API com um caminho (`/v1/...`), sem barra dobrada.
pub fn url_api(base: &str, caminho: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), caminho.trim_start_matches('/'))
}

/// Origem (`esquema://host[:porta]`) de uma URL http(s).
pub fn origem(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    Some(u.origin().ascii_serialization())
}

/// Resolve o `modelo`/`textura` de um item. O backend manda URLs absolutas; um caminho relativo
/// (como no `catalogo.json` de origem) vira `<base>/v1/arquivos/<caminho>`. Só vale uma URL na
/// mesma origem da API: é só ela que o CSP do webview libera.
pub fn resolver_arquivo(base: &str, valor: &str) -> Option<String> {
    let base_url = url::Url::parse(&url_api(base, "/v1/arquivos/")).ok()?;
    let resolvida = base_url.join(valor).ok()?;
    (origem(resolvida.as_str())? == origem(base)?).then(|| resolvida.to_string())
}

/// `kebab-case` só com letras minúsculas, dígitos e hífens simples.
pub fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Lê o catálogo do backend, descartando itens inválidos (tipo desconhecido, id fora do padrão,
/// arquivo fora da origem da API, aura sem modelo) em vez de falhar tudo.
pub fn ler_catalogo(base: &str, json: &[u8]) -> Resultado<Catalogo> {
    let cru: CatalogoCru = serde_json::from_slice(json)
        .map_err(|e| Erro::Api(format!("O servidor de cosméticos mandou um catálogo inválido ({e}).")))?;
    let itens = cru
        .extras
        .into_iter()
        .chain(cru.itens)
        .filter_map(|i| {
            let tipo = Tipo::de_texto(&i.tipo)?;
            if !id_valido(&i.id) {
                return None;
            }
            let modelo = match i.modelo.as_deref() {
                Some(m) => Some(resolver_arquivo(base, m)?),
                None if tipo == Tipo::Insignia => None,
                None => return None,
            };
            let textura = match i.textura.as_deref() {
                Some(t) => Some(resolver_arquivo(base, t)?),
                None => None,
            };
            Some(Item { id: i.id, tipo, nome: i.nome, modelo, textura, regras: i.regras })
        })
        .collect();
    Ok(Catalogo { versao: cru.versao, itens })
}

/// Corpo do `PUT /v1/eu/equipados`: só o slot que muda (`null` remove).
pub fn corpo_equipar(tipo: Tipo, id: Option<&str>) -> serde_json::Value {
    let mut mapa = serde_json::Map::new();
    mapa.insert(tipo.chave().into(), id.map_or(serde_json::Value::Null, |i| i.into()));
    serde_json::Value::Object(mapa)
}

/// UUID como a API espera: sem hífens e em minúsculas.
pub fn uuid_api(uuid: &str) -> String {
    uuid.chars().filter(|c| *c != '-').flat_map(|c| c.to_lowercase()).collect()
}

/// Pasta do mod (`ligeirinho`) em cada instância: a `principal` sempre; as outras, só onde o mod já
/// abriu (ele cria a pasta).
fn pastas_do_mod(pastas: &Pastas, principal: &str) -> Vec<std::path::PathBuf> {
    let outras = crate::instancias::listar(pastas).into_iter().map(|i| i.id).filter(|i| i != principal);
    let outras = outras.map(|id| pastas.instancia(&id).join("ligeirinho")).filter(|p| p.is_dir());
    std::iter::once(pastas.instancia(principal).join("ligeirinho")).chain(outras).collect()
}

/// Deixa os equipados no cache do mod (`cache/cosmeticos/meus-<uuid>.json`) de cada instância: com a
/// API fora do ar, o jogo abre com eles. Os campos que só o mod conhece ficam como estão. Uma
/// instância que falha não impede as outras; o erro devolvido é o último.
pub fn guardar_para_o_jogo(pastas: &Pastas, principal: &str, uuid: &str, equipados: &Equipados) -> Resultado<()> {
    let uuid = uuid_api(uuid);
    if uuid.is_empty() || !uuid.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Erro::Validacao("Jogador inválido.".into()));
    }
    let mut resultado = Ok(());
    for pasta in pastas_do_mod(pastas, principal) {
        let arquivo = pasta.join("cache").join("cosmeticos").join(format!("meus-{uuid}.json"));
        let mut dados: serde_json::Map<String, serde_json::Value> = crate::arquivos::ler_json_ou_padrao(&arquivo);
        if let Ok(serde_json::Value::Object(novos)) = serde_json::to_value(equipados) {
            dados.extend(novos);
        }
        if let Err(e) = crate::arquivos::criar_pai(&arquivo).and_then(|_| crate::arquivos::gravar_json(&arquivo, &dados)) {
            resultado = Err(e);
        }
    }
    resultado
}

/// O equipado mudou no launcher: guarda no cache do mod (se houver conta) e deixa o sinal com a hora,
/// para o jogo aberto reler da API na hora em vez de em 30 s.
pub fn avisar_jogo(pastas: &Pastas, principal: &str, uuid: Option<&str>, equipados: &Equipados) {
    if let Some(Err(e)) = uuid.map(|u| guardar_para_o_jogo(pastas, principal, u, equipados)) {
        eprintln!("[cosméticos] não deixou os equipados para o jogo: {e}");
    }
    for pasta in pastas_do_mod(pastas, principal) {
        if std::fs::create_dir_all(&pasta).is_ok() {
            let _ = std::fs::write(pasta.join("cosmeticos-sinal"), Utc::now().timestamp_millis().to_string());
        }
    }
}

/// Mensagem para a tela a partir de uma resposta de erro do backend.
/// O campo `erro` da resposta de erro da API.
fn codigo_erro(corpo: &[u8]) -> Option<String> {
    serde_json::from_slice::<ErroApi>(corpo).ok().map(|e| e.erro).filter(|e| !e.is_empty())
}

pub fn mensagem_erro(status: u16, corpo: &[u8]) -> String {
    if let Ok(e) = serde_json::from_slice::<ErroApi>(corpo) {
        if !e.mensagem.trim().is_empty() {
            return e.mensagem;
        }
        if !e.erro.is_empty() {
            return format!("O servidor de cosméticos recusou o pedido ({}).", e.erro);
        }
    }
    match status {
        401 => "Sua sessão nos cosméticos expirou. Tente de novo.".into(),
        403 => "Esse item não é seu.".into(),
        404 => "O servidor de cosméticos não reconheceu o pedido. Atualize o launcher.".into(),
        429 => "Muitos pedidos em pouco tempo. Espere um pouco e tente de novo.".into(),
        500..=599 => "O servidor de cosméticos teve um problema. Tente de novo em alguns minutos.".into(),
        _ => format!("O servidor de cosméticos respondeu com erro {status}."),
    }
}

/// Resposta 2xx passa; as outras viram erro com a mensagem do backend.
fn checar_status(status: u16, corpo: &[u8]) -> Resultado<()> {
    match status {
        200..=299 => Ok(()),
        500..=599 => Err(Erro::ForaDoAr(mensagem_erro(status, corpo))),
        _ => Err(Erro::Api(mensagem_erro(status, corpo))),
    }
}

/// Lê o JSON da resposta; `servidor` entra na mensagem de erro.
fn ler_resposta<T: serde::de::DeserializeOwned>(corpo: &[u8], servidor: &str) -> Resultado<T> {
    serde_json::from_slice(corpo).map_err(|e| Erro::Api(format!("Resposta inválida do {servidor} ({e}).")))
}

/// 401 de "sessão em outro computador": outro PC entrou com a mesma conta.
fn em_outro_computador(status: u16, corpo: &[u8]) -> bool {
    status == 401 && codigo_erro(corpo).as_deref() == Some("sessao_em_outro_computador")
}

fn token_serve(t: &TokenApi, uuid: &str, agora: DateTime<Utc>) -> bool {
    t.uuid == uuid && t.expira_em - agora > chrono::Duration::seconds(FOLGA_TOKEN)
}

// --- Cliente ----------------------------------------------------------------------------------

/// Quem faz o login no backend.
enum Quem {
    Conta(Sessao),
    #[cfg(debug_assertions)]
    Dev,
}

pub struct Cosmeticos {
    base: String,
    http: reqwest::Client,
    token: Mutex<Option<TokenApi>>,
    /// Computador e bloqueio (2 computadores, um ativo), compartilhado com o outro cliente.
    sessao: Arc<SessaoApi>,
    downloads: Semaphore,
}

/// Modelo ou textura que veio do servidor.
pub struct Baixado {
    pub etag: Option<String>,
    pub valor: String,
}

impl Cosmeticos {
    pub fn new(base: impl Into<String>, http: reqwest::Client) -> Self {
        Self { base: base.into(), http, token: Mutex::new(None), sessao: Arc::new(SessaoApi::default()), downloads: Semaphore::new(DOWNLOADS) }
    }

    /// Usa o estado de login compartilhado (com o computador deste launcher).
    pub fn com_sessao(mut self, sessao: Arc<SessaoApi>) -> Self {
        self.sessao = sessao;
        self
    }

    pub fn sessao(&self) -> &SessaoApi {
        &self.sessao
    }

    /// "Usar neste computador": entra de novo, desconectando `substituir` se o limite estiver cheio.
    pub async fn usar_aqui(&self, contas: &Contas, substituir: Option<String>) -> Resultado<()> {
        self.sessao.liberar(substituir);
        let quem = self.quem(contas).await?;
        self.token_para(&quem, true).await.map(|_| ())
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn url(&self, caminho: &str) -> Resultado<String> {
        if self.base.is_empty() {
            return Err(Erro::Api("Este build do launcher não tem o endereço do servidor de cosméticos.".into()));
        }
        Ok(url_api(&self.base, caminho))
    }

    /// Envia e devolve o corpo, transformando falhas em mensagens para a tela.
    async fn enviar(&self, pedido: reqwest::RequestBuilder) -> Resultado<(u16, Vec<u8>)> {
        let resposta = pedido.enviar_api().await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?;
        let status = resposta.status().as_u16();
        let corpo = resposta.bytes().await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?.to_vec();
        Ok((status, corpo))
    }

    async fn json<T: serde::de::DeserializeOwned>(&self, pedido: reqwest::RequestBuilder) -> Resultado<T> {
        let (status, corpo) = self.enviar(pedido).await?;
        checar_status(status, &corpo)?;
        ler_resposta(&corpo, "servidor de cosméticos")
    }

    /// `GET` sem login; devolve o corpo de uma resposta 2xx.
    async fn obter(&self, url: &str) -> Resultado<Vec<u8>> {
        let (status, corpo) = self.enviar(self.http.get(url)).await?;
        checar_status(status, &corpo)?;
        Ok(corpo)
    }

    /// Baixa um arquivo de cosmético (`{API}/v1/arquivos/...`) pelo núcleo, sem CORS: PNG vira data URL,
    /// JSON volta como texto. Recusa URL fora desse prefixo e arquivos acima de 4 MiB. Com a `etag` do
    /// que já está guardado, `None` diz que não mudou (304). No máximo `DOWNLOADS` de cada vez.
    pub async fn arquivo(&self, url: &str, etag: Option<&str>) -> Resultado<Option<Baixado>> {
        const MAX: usize = 4 * 1024 * 1024;
        let prefixo = self.url("/v1/arquivos/")?;
        let valida = url::Url::parse(url).ok().map(|u| u.to_string()).filter(|u| u.starts_with(&prefixo) && !u.contains("/../"));
        let Some(url) = valida else {
            return Err(Erro::Validacao("Arquivo de cosmético fora do servidor de cosméticos.".into()));
        };
        let _vaga = self.downloads.acquire().await;
        let mut pedido = self.http.get(&url);
        if let Some(e) = etag {
            pedido = pedido.header(reqwest::header::IF_NONE_MATCH, e);
        }
        let resposta = pedido.enviar_api().await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?;
        let status = resposta.status().as_u16();
        if status == 304 && etag.is_some() {
            return Ok(None);
        }
        let etag = resposta.headers().get(reqwest::header::ETAG).and_then(|v| v.to_str().ok()).map(str::to_string);
        let corpo = resposta.bytes().await.map_err(|_| Erro::ForaDoAr(FORA_DO_AR.into()))?.to_vec();
        checar_status(status, &corpo)?;
        if corpo.len() > MAX {
            return Err(Erro::Api("Arquivo de cosmético grande demais.".into()));
        }
        let valor = if corpo.starts_with(b"\x89PNG") {
            use base64::Engine;
            format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&corpo))
        } else {
            String::from_utf8(corpo).map_err(|_| Erro::Api("Arquivo de cosmético inválido.".into()))?
        };
        Ok(Some(Baixado { etag, valor }))
    }

    /// Catálogo público.
    pub async fn catalogo(&self) -> Resultado<Catalogo> {
        let corpo = self.obter(&self.url("/v1/catalogo")?).await?;
        ler_catalogo(&self.base, &corpo)
    }

    pub async fn eu(&self, contas: &Contas) -> Resultado<Eu> {
        let url = self.url("/v1/eu")?;
        self.autenticado(contas, |token| self.http.get(&url).bearer_auth(token)).await
    }

    pub async fn equipar(&self, contas: &Contas, tipo: Tipo, id: Option<&str>) -> Resultado<Equipados> {
        if let Some(i) = id {
            if !id_valido(i) {
                return Err(Erro::Api("Item inválido.".into()));
            }
        }
        let url = self.url("/v1/eu/equipados")?;
        let corpo = corpo_equipar(tipo, id);
        self.autenticado(contas, |token| self.http.put(&url).bearer_auth(token).json(&corpo)).await
    }

    /// Faz o pedido com o token do backend; num 401 (token revogado ou chave trocada), entra de
    /// novo uma vez.
    async fn autenticado<T, F>(&self, contas: &Contas, pedido: F) -> Resultado<T>
    where
        T: serde::de::DeserializeOwned,
        F: Fn(&str) -> reqwest::RequestBuilder,
    {
        if self.sessao.bloqueio().is_some() {
            return Err(Erro::Api(MSG_OUTRO_COMPUTADOR.into()));
        }
        let quem = self.quem(contas).await?;
        let token = self.token_para(&quem, false).await?;
        let (status, corpo) = self.enviar(pedido(&token)).await?;
        // Outro computador entrou: não entra de novo sozinho (os dois ficariam se derrubando).
        if em_outro_computador(status, &corpo) {
            let erro = self.bloquear_outro();
            *self.token.lock().await = None;
            return Err(erro);
        }
        let (status, corpo) = self.de_novo_se_401(&quem, status, corpo, &pedido).await?;
        if em_outro_computador(status, &corpo) {
            return Err(self.bloquear_outro());
        }
        checar_status(status, &corpo)?;
        // 204 sem corpo vira `null` (serve para T = () ou Option).
        let corpo: &[u8] = if corpo.is_empty() { b"null" } else { &corpo };
        ler_resposta(corpo, "servidor do Ligeirinho")
    }

    /// Marca o bloqueio de "em uso em outro computador" e devolve o erro para a tela.
    fn bloquear_outro(&self) -> Erro {
        self.sessao.bloquear(Bloqueio::OutroComputador);
        Erro::Api(MSG_OUTRO_COMPUTADOR.into())
    }

    /// Num 401, entra de novo (token novo) e repete o pedido uma vez.
    async fn de_novo_se_401<F>(&self, quem: &Quem, status: u16, corpo: Vec<u8>, pedido: &F) -> Resultado<(u16, Vec<u8>)>
    where
        F: Fn(&str) -> reqwest::RequestBuilder,
    {
        if status != 401 {
            return Ok((status, corpo));
        }
        let token = self.token_para(quem, true).await?;
        self.enviar(pedido(&token)).await
    }

    /// Pedido autenticado genérico (amigos, presença), com o mesmo login dos cosméticos.
    pub async fn chamar<T: serde::de::DeserializeOwned>(
        &self,
        contas: &Contas,
        metodo: reqwest::Method,
        caminho: &str,
        corpo: Option<serde_json::Value>,
    ) -> Resultado<T> {
        let url = self.url(caminho)?;
        self.autenticado(contas, |token| {
            let p = self.http.request(metodo.clone(), &url).bearer_auth(token);
            match &corpo {
                Some(c) => p.json(c),
                None => p,
            }
        })
        .await
    }

    /// Token da sessão para quem fala com a API fora do `reqwest` (WebSocket das salas). `forcar`
    /// entra de novo (o guardado foi recusado).
    pub async fn token(&self, contas: &Contas, forcar: bool) -> Resultado<String> {
        if self.sessao.bloqueio().is_some() {
            return Err(Erro::Api(MSG_OUTRO_COMPUTADOR.into()));
        }
        let quem = self.quem(contas).await?;
        self.token_para(&quem, forcar).await
    }

    async fn quem(&self, contas: &Contas) -> Resultado<Quem> {
        if let Some(s) = contas.sessao_para_jogar().await? {
            return Ok(Quem::Conta(s));
        }
        #[cfg(debug_assertions)]
        {
            Ok(Quem::Dev)
        }
        #[cfg(not(debug_assertions))]
        {
            Err(Erro::Api("Entre com a sua conta Microsoft para usar os cosméticos.".into()))
        }
    }

    async fn token_para(&self, quem: &Quem, forcar: bool) -> Resultado<String> {
        // Chave do token guardado: o UUID da conta, ou um nome fixo no login de desenvolvimento.
        let chave = match quem {
            Quem::Conta(s) => uuid_api(&s.uuid),
            #[cfg(debug_assertions)]
            Quem::Dev => format!("dev:{NOME_DEV}"),
        };
        let mut guardado = self.token.lock().await;
        if !forcar {
            if let Some(t) = guardado.as_ref().filter(|t| token_serve(t, &chave, Utc::now())) {
                return Ok(t.token.clone());
            }
        }
        *guardado = None;
        let resposta = match quem {
            Quem::Conta(s) => {
                let r = self.login_mojang(s).await?;
                if uuid_api(&r.uuid) != chave {
                    return Err(Erro::Api("O servidor de cosméticos confirmou outra conta. Tente de novo.".into()));
                }
                r
            }
            #[cfg(debug_assertions)]
            Quem::Dev => self.login_dev(NOME_DEV).await?,
        };
        *guardado = Some(TokenApi { token: resposta.token.clone(), uuid: chave, expira_em: resposta.expira_em });
        Ok(resposta.token)
    }

    async fn login_mojang(&self, sessao: &Sessao) -> Resultado<RespostaLogin> {
        let desafio: Desafio = self.json(self.http.post(self.url("/v1/login/desafio")?)).await?;
        let corpo = serde_json::json!({
            "accessToken": sessao.token,
            "selectedProfile": uuid_api(&sessao.uuid),
            "serverId": desafio.server_id,
        });
        let resposta = self
            .http
            .post(MOJANG_JOIN)
            .json(&corpo)
            .send()
            .await
            .map_err(|_| Erro::ForaDoAr("Não foi possível falar com a Mojang para confirmar sua conta. Verifique a internet.".into()))?;
        if !resposta.status().is_success() {
            return Err(Erro::Api(format!(
                "A Mojang recusou a sessão da sua conta ({}). Entre de novo na tela Contas.",
                resposta.status().as_u16()
            )));
        }
        let mut corpo = self.sessao.corpo_login();
        corpo["nome"] = sessao.nome.clone().into();
        corpo["serverId"] = desafio.server_id.clone().into();
        self.login(self.http.post(self.url("/v1/login/confirmar")?).json(&corpo)).await
    }

    #[cfg(debug_assertions)]
    async fn login_dev(&self, nome: &str) -> Resultado<RespostaLogin> {
        let mut corpo = self.sessao.corpo_login();
        corpo["nome"] = nome.into();
        self.login(self.http.post(self.url("/v1/login/dev")?).json(&corpo)).await
    }

    /// Resposta do login: 409 de limite de computadores vira bloqueio com a lista.
    async fn login(&self, pedido: reqwest::RequestBuilder) -> Resultado<RespostaLogin> {
        let (status, corpo) = self.enviar(pedido).await?;
        if status == 409 && codigo_erro(&corpo).as_deref() == Some("limite_dispositivos") {
            #[derive(Deserialize)]
            struct Limite {
                #[serde(default)]
                dispositivos: Vec<RemotoResumo>,
            }
            let lista = serde_json::from_slice::<Limite>(&corpo).map(|l| l.dispositivos).unwrap_or_default();
            self.sessao.bloquear(Bloqueio::Limite { dispositivos: lista });
        }
        checar_status(status, &corpo)?;
        ler_resposta(&corpo, "servidor do Ligeirinho")
    }

    /// Esquece o token do backend (ao trocar ou remover conta).
    pub async fn sair(&self) {
        *self.token.lock().await = None;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const BASE: &str = "http://127.0.0.1:8787";

    #[test]
    fn junta_url_sem_barra_dobrada() {
        assert_eq!(url_api("http://a:1/", "/v1/eu"), "http://a:1/v1/eu");
        assert_eq!(url_api("http://a:1", "v1/eu"), "http://a:1/v1/eu");
    }

    #[test]
    fn origem_de_url() {
        assert_eq!(origem("http://127.0.0.1:8787/v1/x").as_deref(), Some("http://127.0.0.1:8787"));
        assert_eq!(origem("https://api.exemplo.com/a").as_deref(), Some("https://api.exemplo.com"));
        assert_eq!(origem("file:///etc/passwd"), None);
        assert_eq!(origem("lixo"), None);
    }

    #[test]
    fn resolve_arquivo_relativo_e_absoluto() {
        assert_eq!(
            resolver_arquivo(BASE, "modelos/capa.json").as_deref(),
            Some("http://127.0.0.1:8787/v1/arquivos/modelos/capa.json")
        );
        assert_eq!(
            resolver_arquivo(BASE, "http://127.0.0.1:8787/v1/arquivos/texturas/a.png").as_deref(),
            Some("http://127.0.0.1:8787/v1/arquivos/texturas/a.png")
        );
        // Outra origem não passa: o CSP do webview não a libera.
        assert_eq!(resolver_arquivo(BASE, "https://malicioso.example/a.png"), None);
        assert_eq!(resolver_arquivo(BASE, "//malicioso.example/a.png"), None);
        assert_eq!(resolver_arquivo(BASE, "http://127.0.0.1:9999/a.png"), None);
    }

    #[test]
    fn valida_ids() {
        assert!(id_valido("capa-gato-preto"));
        assert!(id_valido("asas2"));
        assert!(!id_valido(""));
        assert!(!id_valido("Capa"));
        assert!(!id_valido("capa--dupla"));
        assert!(!id_valido("-capa"));
        assert!(!id_valido("capa_preta"));
        assert!(!id_valido("../x"));
    }

    #[test]
    fn le_catalogo_e_descarta_invalidos() {
        let json = r#"{
            "versao": 1,
            "itens": [
                { "id": "capa-gato-preto", "tipo": "capa", "nome": "Gato Preto", "modelo": "modelos/capa-gato-preto.json", "textura": "texturas/capa-gato-preto.png" },
                { "id": "aura-faiscas", "tipo": "aura", "nome": "Faíscas", "modelo": "http://127.0.0.1:8787/v1/arquivos/modelos/aura-faiscas.json", "textura": null },
                { "id": "emote-futuro", "tipo": "emote", "nome": "Emote", "modelo": "modelos/emote.json" },
                { "id": "pet-boneco-de-neve", "tipo": "pet", "nome": "Boneco de Neve", "modelo": "modelos/pet-boneco-de-neve.json", "textura": "texturas/pet-boneco-de-neve.png" },
                { "id": "Ruim", "tipo": "capa", "nome": "x", "modelo": "modelos/x.json" },
                { "id": "fora", "tipo": "asas", "nome": "x", "modelo": "https://outro.example/x.json" },
                { "id": "textura-fora", "tipo": "asas", "nome": "x", "modelo": "modelos/x.json", "textura": "https://outro.example/x.png" }
            ]
        }"#;
        let c = ler_catalogo(BASE, json.as_bytes()).unwrap();
        assert_eq!(c.versao, 1);
        assert_eq!(c.itens.len(), 3);
        assert_eq!(c.itens[0].tipo, Tipo::Capa);
        assert_eq!(c.itens[0].textura.as_deref(), Some("http://127.0.0.1:8787/v1/arquivos/texturas/capa-gato-preto.png"));
        assert_eq!(c.itens[1].tipo, Tipo::Aura);
        assert_eq!(c.itens[1].textura, None);
        assert_eq!(c.itens[2].tipo, Tipo::Pet);
    }

    #[test]
    fn extras_entram_no_catalogo_e_so_insignia_fica_sem_modelo() {
        let json = r#"{
            "versao": 2,
            "itens": [{ "id": "capa-x", "tipo": "capa", "nome": "X", "modelo": "modelos/capa-x.json", "textura": null }],
            "extras": [
                { "id": "pet-gato", "tipo": "pet", "nome": "Gato", "modelo": "modelos/pet-gato.json", "textura": "texturas/pet-gato.png" },
                { "id": "insignia-beta", "tipo": "insignia", "nome": "Beta", "modelo": null, "textura": "texturas/insignia-beta.png", "requer": "participante" },
                { "id": "pet-sem-modelo", "tipo": "pet", "nome": "x", "modelo": null, "textura": null }
            ]
        }"#;
        let c = ler_catalogo(BASE, json.as_bytes()).unwrap();
        let ids: Vec<&str> = c.itens.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["pet-gato", "insignia-beta", "capa-x"]);
        assert_eq!(c.itens[1].tipo, Tipo::Insignia);
        assert_eq!(c.itens[1].modelo, None);
        assert_eq!(c.itens[1].textura.as_deref(), Some("http://127.0.0.1:8787/v1/arquivos/texturas/insignia-beta.png"));
    }

    #[test]
    fn regras_do_catalogo_chegam_na_tela_e_voltam_do_cache() {
        let json = r#"{
            "versao": 1,
            "itens": [
                { "id": "capa-livre", "tipo": "capa", "nome": "Livre", "modelo": "modelos/x.json" },
                { "id": "capa-natal", "tipo": "capa", "nome": "Natal", "modelo": "modelos/x.json", "requer": "tester", "evento": "natal-2026",
                  "disponivelDe": "2026-12-01T00:00:00-03:00", "disponivelAte": "2027-01-06T23:59:59-03:00" }
            ],
            "extras": [
                { "id": "insignia-gato", "tipo": "insignia", "nome": "Gato", "modelo": null, "requer": null },
                { "id": "insignia-cacador", "tipo": "insignia", "nome": "Caçador", "modelo": null, "requer": "selo:cacador" }
            ]
        }"#;
        let c = ler_catalogo(BASE, json.as_bytes()).unwrap();
        let regras = |id: &str| c.itens.iter().find(|i| i.id == id).unwrap().regras.clone();
        assert_eq!(regras("capa-livre"), Regras::default());
        assert_eq!(regras("insignia-gato"), Regras::default());
        assert_eq!(regras("insignia-cacador").requer.as_deref(), Some("selo:cacador"));
        assert_eq!(regras("capa-natal").evento.as_deref(), Some("natal-2026"));

        // A tela lê os campos no próprio item, com os nomes da API.
        let natal = serde_json::to_value(c.itens.iter().find(|i| i.id == "capa-natal").unwrap()).unwrap();
        assert_eq!(natal["requer"], "tester");
        assert_eq!(natal["disponivelDe"], "2026-12-01T00:00:00-03:00");
        assert_eq!(natal["disponivelAte"], "2027-01-06T23:59:59-03:00");
        let relido: Catalogo = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(relido, c);

        // O catálogo salvo por um launcher antigo não tem esses campos.
        let antigo: Item = serde_json::from_str(r#"{"id":"capa-x","tipo":"capa","nome":"X","modelo":null,"textura":null}"#).unwrap();
        assert_eq!(antigo.regras, Regras::default());
    }

    #[test]
    fn equipado_vai_para_o_cache_do_mod_de_cada_instancia() {
        let (_dir, p) = Pastas::temporarias();
        let com_mod = crate::instancias::criar(&p, "Com mod", "1.21", "fabric", None).unwrap().id;
        let sem_mod = crate::instancias::criar(&p, "Sem mod", "1.21", "fabric", None).unwrap().id;
        let cache = |id: &str| p.instancia(id).join("ligeirinho/cache/cosmeticos");
        std::fs::create_dir_all(cache(&com_mod)).unwrap();
        std::fs::write(cache(&com_mod).join("meus-abc.json"), r#"{"capa":"capa-velha"}"#).unwrap();

        let eq = Equipados { capa: Some("capa-x".into()), insignia: Some("insignia-beta".into()), ..Default::default() };
        avisar_jogo(&p, "pvp-classico", Some("abc"), &eq);
        // A principal recebe mesmo sem nunca ter aberto.
        for id in ["pvp-classico", com_mod.as_str()] {
            let lido: Equipados = serde_json::from_slice(&std::fs::read(cache(id).join("meus-abc.json")).unwrap()).unwrap();
            assert_eq!(lido, eq, "{id}");
            let sinal = std::fs::read_to_string(p.instancia(id).join("ligeirinho/cosmeticos-sinal")).unwrap();
            assert!(sinal.parse::<i64>().unwrap() > 0, "{id}");
        }
        assert!(!p.instancia(&sem_mod).join("ligeirinho").exists());
        assert!(!p.instancia("mais-recente").join("ligeirinho").exists());

        // Sem conta: só o sinal, sem inventar um cache de ninguém.
        avisar_jogo(&p, "pvp-classico", None, &Equipados::default());
        let lido: Equipados = serde_json::from_slice(&std::fs::read(cache("pvp-classico").join("meus-abc.json")).unwrap()).unwrap();
        assert_eq!(lido, eq);
        assert_eq!(std::fs::read_dir(cache("pvp-classico")).unwrap().count(), 1);
    }

    #[test]
    fn catalogo_quebrado_vira_erro() {
        assert!(ler_catalogo(BASE, b"<html>").is_err());
    }

    #[test]
    fn corpo_de_equipar() {
        assert_eq!(corpo_equipar(Tipo::Capa, Some("capa-x")), serde_json::json!({ "capa": "capa-x" }));
        assert_eq!(corpo_equipar(Tipo::Cabeca, None), serde_json::json!({ "cabeca": null }));
    }

    #[test]
    fn tipo_em_json_e_texto() {
        assert_eq!(serde_json::to_string(&Tipo::Cabeca).unwrap(), "\"cabeca\"");
        assert_eq!(Tipo::de_texto("asas"), Some(Tipo::Asas));
        assert_eq!(Tipo::de_texto("pet"), Some(Tipo::Pet));
        assert_eq!(Tipo::de_texto("emote"), None);
    }

    #[test]
    fn uuid_sem_hifens_e_minusculo() {
        assert_eq!(uuid_api("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"), "069a79f444e94726a5befca90e38aaf5");
    }

    #[test]
    fn mensagens_de_erro() {
        assert_eq!(mensagem_erro(403, r#"{"erro":"nao_e_seu","mensagem":"Você não tem esse item."}"#.as_bytes()), "Você não tem esse item.");
        assert!(mensagem_erro(400, br#"{"erro":"tipo_errado"}"#).contains("tipo_errado"));
        assert!(mensagem_erro(429, b"").contains("Muitos pedidos"));
        assert!(mensagem_erro(502, b"Bad gateway").contains("problema"));
    }

    #[test]
    fn token_vale_so_para_o_mesmo_jogador_e_com_folga() {
        let agora = Utc::now();
        let t = TokenApi { token: "x".into(), uuid: "a".into(), expira_em: agora + chrono::Duration::days(30) };
        assert!(token_serve(&t, "a", agora));
        assert!(!token_serve(&t, "b", agora));
        let quase = TokenApi { expira_em: agora + chrono::Duration::minutes(5), ..t };
        assert!(!token_serve(&quase, "a", agora));
    }

    #[test]
    fn eu_e_equipados_do_backend() {
        let eu: Eu = serde_json::from_slice(
            br#"{"uuid":"abc","nome":"Vitor","itens":["capa-x"],"equipados":{"capa":"capa-x","asas":null,"cabeca":null,"aura":null}}"#,
        )
        .unwrap();
        assert_eq!(eu.equipados.capa.as_deref(), Some("capa-x"));
        let parcial: Equipados = serde_json::from_slice(br#"{"capa":null}"#).unwrap();
        assert_eq!(parcial, Equipados::default());
    }

    /// Mensagem do erro ao pedir o catálogo numa API em `base`.
    async fn erro_do_catalogo(base: &str) -> String {
        Cosmeticos::new(base, reqwest::Client::new()).catalogo().await.unwrap_err().to_string()
    }

    #[tokio::test]
    async fn sem_endereco_explica() {
        assert!(erro_do_catalogo("").await.contains("endereço do servidor"));
    }

    #[tokio::test]
    async fn backend_fora_do_ar_tem_mensagem_clara() {
        // Porta 9 (discard) quase nunca escuta: a conexão é recusada na hora.
        assert_eq!(erro_do_catalogo("http://127.0.0.1:9").await, FORA_DO_AR);
    }

    /// Contra o backend local (`client/backend`, `pnpm dev` com DEV_LOGIN=1):
    /// `cargo test -p ligeirinho-core -- --ignored contra_backend_local`.
    #[tokio::test]
    #[ignore]
    async fn contra_backend_local() {
        let (_dir, pastas) = crate::paths::Pastas::temporarias();
        let contas = Contas::new(pastas, reqwest::Client::new());
        let c = Cosmeticos::new(API_URL, reqwest::Client::new());
        let catalogo = c.catalogo().await.unwrap();
        let capa = catalogo.itens.iter().find(|i| i.tipo == Tipo::Capa).expect("uma capa no catálogo");
        let eu = c.eu(&contas).await.unwrap();
        assert_eq!(eu.nome, NOME_DEV);
        let eq = c.equipar(&contas, Tipo::Capa, Some(&capa.id)).await.unwrap();
        assert_eq!(eq.capa.as_deref(), Some(capa.id.as_str()));
        // Item de outro tipo é recusado com a mensagem do backend.
        assert!(c.equipar(&contas, Tipo::Asas, Some(&capa.id)).await.is_err());
        let eq = c.equipar(&contas, Tipo::Capa, None).await.unwrap();
        assert_eq!(eq.capa, None);
    }
}
