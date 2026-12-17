//! Painel de admin: a sessão sai da conta Minecraft logada (ou do vínculo do Discord) e fica cifrada
//! pelo mesmo cofre das contas (`<dados>/admin.json`, nunca em texto puro).
//!
//! Liga em [`entrar`] (grava o arquivo) e desliga em [`sair`] (apaga o arquivo), também quando a API
//! não aceita mais a sessão: 401 em qualquer rota ou 403 em `/v1/admin/eu`. Um 403 nas outras rotas
//! pode ser só falta de nível (dev numa rota de admin), então a sessão é conferida antes de cair.

use std::path::PathBuf;
use std::time::Duration;

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::config::VinculoDiscord;
use crate::contas::cofre;
use crate::paths::Pastas;
use crate::versao::EnviarApi;
use crate::{Erro, Resultado};

const AVISO_MAX: usize = 1800;
const NOTA_MAX: usize = 200;
const MOTIVO_MAX: usize = 1000;
const MENSAGEM_MINIMA_MAX: usize = 300;
const KEYS_MAX: u32 = 50;
const TIPOS_KEY: [&str; 6] = ["tester", "dev", "admin", "owner", "premium_beta", "premium_vitalicio"];
const TEMPO_MAX: Duration = Duration::from_secs(30);

/// O que fica no disco: a sessão só cifrada.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guardado {
    sessao: String,
    nome: String,
    #[serde(default)]
    expira_em: Option<String>,
    #[serde(default)]
    nivel: String,
}

/// O que a tela vê: nunca a sessão.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Acesso {
    pub nome: String,
    pub expira_em: Option<String>,
    /// `owner`, `admin` ou `dev`. Enquanto a API não disser, vale o menor.
    pub nivel: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespostaSessao {
    sessao: String,
    #[serde(default, deserialize_with = "data")]
    expira_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    nome: String,
}

#[derive(Deserialize)]
struct RespostaEu {
    #[serde(default, deserialize_with = "nulo")]
    nome: String,
    #[serde(default, deserialize_with = "nulo")]
    nivel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Membro {
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default)]
    pub apelido: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub tester: bool,
    #[serde(default, deserialize_with = "nulo")]
    pub tem_key_ativa: bool,
}

/// Números do painel no período pedido.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metricas {
    #[serde(default, deserialize_with = "nulo")]
    pub jogadores_por_dia: Vec<TotalDia>,
    #[serde(default, deserialize_with = "nulo")]
    pub versoes: Vec<ContasVersao>,
    #[serde(default, deserialize_with = "nulo")]
    pub crashes_por_versao: Vec<CrashesVersao>,
    #[serde(default, deserialize_with = "nulo")]
    pub keys_ativadas: Vec<KeysDia>,
    #[serde(default, deserialize_with = "nulo")]
    pub bugs: TotaisBugs,
    #[serde(default, deserialize_with = "nulo")]
    pub relatos: TotaisRelatos,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotalDia {
    pub dia: String,
    #[serde(default, deserialize_with = "nulo")]
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContasVersao {
    #[serde(default, deserialize_with = "nulo")]
    pub versao: String,
    #[serde(default, deserialize_with = "nulo")]
    pub contas: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashesVersao {
    #[serde(default, deserialize_with = "nulo")]
    pub versao: String,
    #[serde(default, deserialize_with = "nulo")]
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeysDia {
    pub dia: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TotaisBugs {
    pub novos: u64,
    pub confirmados: u64,
    pub resolvidos: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TotaisRelatos {
    pub total: u64,
    pub uteis: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pessoa {
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub discord_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nota: String,
    #[serde(default, deserialize_with = "data")]
    pub criada_em: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub expira_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub revogada: bool,
    #[serde(default)]
    pub convidado: Option<Pessoa>,
    #[serde(default, deserialize_with = "data")]
    pub resgatada_em: Option<String>,
    #[serde(default)]
    pub resgatada_por: Option<Pessoa>,
    #[serde(default, deserialize_with = "data")]
    pub ultimo_acesso: Option<String>,
}

#[derive(Deserialize)]
struct KeysNovas {
    keys: Vec<KeyNova>,
}

/// Key recém-criada: é a única vez em que ela aparece em claro.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyNova {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    pub key: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
}

/// Pedido de criação de keys, como a tela manda.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoKeys {
    pub tipo: String,
    pub quantidade: u32,
    #[serde(default)]
    pub nota: String,
    #[serde(default)]
    pub expira_em: Option<String>,
}

/// Cargo do servidor do Discord.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CargoDiscord {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    /// Número ou `#rrggbb`: a tela aceita os dois.
    #[serde(default)]
    pub cor: Option<Value>,
    /// O bot consegue dar este cargo. A API antiga não diz: vale sim, para não avisar à toa.
    #[serde(default = "sim")]
    pub gerenciavel: bool,
}

fn sim() -> bool {
    true
}

/// Cargo do Discord que cada tipo de key entrega. Sem valor = nenhum cargo.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CargosDiscord {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dev: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub premium: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tester: Option<String>,
}

/// Versão mínima do launcher e o que aparece para quem está abaixo dela.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersaoMinima {
    #[serde(default, deserialize_with = "nulo")]
    pub minima: String,
    #[serde(default, deserialize_with = "nulo")]
    pub mensagem: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PremiumConta {
    #[serde(default, deserialize_with = "nulo")]
    pub ativo: bool,
    #[serde(default, deserialize_with = "nulo")]
    pub vitalicio: bool,
    #[serde(default, deserialize_with = "data")]
    pub ate: Option<String>,
}

/// Conta Minecraft que já entrou no launcher.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContaAdmin {
    pub uuid: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub cargos: Vec<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub premium: PremiumConta,
    #[serde(default, deserialize_with = "nulo")]
    pub selos: Vec<String>,
    #[serde(default, deserialize_with = "data")]
    pub primeiro_login_em: Option<String>,
    #[serde(default)]
    pub discord_id: Option<String>,
}

/// Tudo o que o painel mostra de um jogador.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FichaConta {
    pub uuid: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nivel: String,
    #[serde(default, deserialize_with = "nulo")]
    pub selos: Vec<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub premium: PremiumConta,
    #[serde(default)]
    pub discord_id: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub primeiro_login_em: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub ultimo_acesso: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub keys: Vec<KeyConta>,
    #[serde(default, deserialize_with = "nulo")]
    pub dispositivos: Vec<Dispositivo>,
    #[serde(default)]
    pub suspensa: Option<Suspensao>,
    #[serde(default, deserialize_with = "quantos")]
    pub bugs: u64,
    #[serde(default, deserialize_with = "quantos")]
    pub relatos_uteis: u64,
}

/// Key resgatada pela conta: só o que a ficha mostra.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyConta {
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
    #[serde(default, deserialize_with = "data")]
    pub resgatada_em: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub expira_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub revogada: bool,
}

/// Computador em que a conta entrou.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dispositivo {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub so: String,
    #[serde(default, deserialize_with = "data")]
    pub ultimo_uso: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub ativo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suspensao {
    #[serde(default, deserialize_with = "nulo")]
    pub motivo: String,
    /// `None` = sem prazo.
    #[serde(default, deserialize_with = "data")]
    pub ate: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Online {
    #[serde(default, deserialize_with = "nulo")]
    pub launcher_aberto: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub jogando: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub usuarios: Vec<Usuario>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usuario {
    #[serde(default, deserialize_with = "nulo")]
    pub nome: String,
    #[serde(default, deserialize_with = "nulo")]
    pub uuid: String,
    #[serde(default, deserialize_with = "nulo")]
    pub estado: String,
    #[serde(default)]
    pub versao_minecraft: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    /// Versão do client ou só sim/não: a tela mostra os dois.
    #[serde(default)]
    pub ligeirinho: Option<Value>,
    #[serde(default)]
    pub servidor: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Teste {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub produto: String,
    pub versao: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "data")]
    pub criado_em: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub aprovadas: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub bugadas: u32,
    /// Quando o aviso foi mandado no canal de testes. `None` = ainda não avisado.
    #[serde(default, deserialize_with = "data")]
    pub avisado_em: Option<String>,
    /// Só no detalhe, e só em testes antigos (antes dos itens).
    #[serde(default, deserialize_with = "nulo")]
    pub vereditos: Vec<Veredito>,
    #[serde(default, deserialize_with = "nulo")]
    pub itens: Vec<Item>,
}

/// Uma mudança do teste, com o PR dela e o que os testers relataram.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub descricao: String,
    #[serde(default)]
    pub pr: Option<PullRequest>,
    /// `em_teste`, `aprovado` ou `reprovado`.
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub resumo: Resumo,
    #[serde(default, deserialize_with = "nulo")]
    pub relatos: Vec<Relato>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequest {
    #[serde(default, deserialize_with = "nulo")]
    pub repo: String,
    #[serde(default)]
    pub numero: Option<u64>,
    #[serde(default, deserialize_with = "nulo")]
    pub url: String,
    #[serde(default, deserialize_with = "nulo")]
    pub branch: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    #[serde(default, deserialize_with = "nulo")]
    pub funcionando: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub com_bug: u32,
    #[serde(default, deserialize_with = "nulo")]
    pub nao_funciona: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Relato {
    /// `None` numa API antiga: sem id não dá para marcar como útil.
    #[serde(default, deserialize_with = "texto_ou_nada")]
    pub id: Option<String>,
    #[serde(default, deserialize_with = "nulo")]
    pub util: bool,
    #[serde(deserialize_with = "texto")]
    pub tester: String,
    /// `funcionando`, `com_bug` ou `nao_funciona`.
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub mensagem: String,
    #[serde(default)]
    pub print_url: Option<String>,
    #[serde(default)]
    pub log_url: Option<String>,
    /// `{so, versaoLauncher, versaoMinecraft?, loader?}` ou texto: a tela mostra os dois.
    #[serde(default)]
    pub sistema: Option<Value>,
    #[serde(default, deserialize_with = "data")]
    pub em: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Veredito {
    #[serde(deserialize_with = "texto")]
    pub tester: String,
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub mensagem: String,
    #[serde(default, deserialize_with = "data")]
    pub em: Option<String>,
}

/// Bug relatado por um jogador, pelo launcher ou pelo jogo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bug {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub titulo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub descricao: String,
    /// `launcher` ou `jogo`.
    #[serde(default, deserialize_with = "nulo")]
    pub onde: String,
    #[serde(default)]
    pub conta: Option<Pessoa>,
    /// Texto ou objeto `{launcher, minecraft…}`: a tela mostra os dois.
    #[serde(default)]
    pub versoes: Option<Value>,
    #[serde(default)]
    pub sistema: Option<Value>,
    #[serde(default)]
    pub print_url: Option<String>,
    #[serde(default)]
    pub log_url: Option<String>,
    /// `novo`, `confirmado` ou `resolvido`.
    #[serde(default, deserialize_with = "nulo")]
    pub status: String,
    #[serde(default, deserialize_with = "nulo")]
    pub util: bool,
    #[serde(default, deserialize_with = "data")]
    pub em: Option<String>,
}

/// Item da fila do Discord. A API manda em snake_case; a tela recebe em camelCase.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ItemFila {
    #[serde(deserialize_with = "texto")]
    pub id: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tipo: String,
    #[serde(default, deserialize_with = "nulo")]
    pub tentativas: u32,
    #[serde(default)]
    pub ultimo_erro: Option<String>,
    #[serde(default, deserialize_with = "data")]
    pub criado_em: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publicacao {
    #[serde(default)]
    pub acompanhar_url: Option<String>,
}

/// Resultado de mandar o aviso no canal.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AvisoTeste {
    /// Mensagem da API quando o teste já tinha sido avisado (409): nada foi mandado.
    pub ja_avisado: Option<String>,
}

#[derive(Deserialize)]
struct ErroApi {
    erro: Option<String>,
    /// Motivo técnico curto; a tela mostra na linha de baixo.
    detalhe: Option<String>,
}

/// `null` vira o valor padrão.
fn nulo<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Como [`texto`], mas pode faltar.
fn texto_ou_nada<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(v) => Some(texto(v).map_err(serde::de::Error::custom)?),
        None => None,
    })
}

fn conferir_status_bug(status: &str) -> Resultado<&str> {
    if !matches!(status, "novo" | "confirmado" | "resolvido") {
        return Err(Erro::Validacao("Status do bug inválido.".into()));
    }
    Ok(status)
}

/// Texto que pode vir como número (ids do banco) ou como `{nome}`.
fn texto<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        Value::Object(o) if o.get("nome").is_some_and(Value::is_string) => Ok(o["nome"].as_str().unwrap_or_default().to_string()),
        _ => Err(serde::de::Error::custom("esperava um texto")),
    }
}

/// Quantidade, ou a lista inteira: a ficha só mostra quantos são.
fn quantos<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(lista) => lista.len() as u64,
        v => v.as_u64().unwrap_or_default(),
    })
}

/// Data em texto (ISO) ou em milissegundos; a tela recebe sempre texto.
fn data<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::String(s)) if !s.is_empty() => Some(s),
        Some(Value::Number(n)) => n.as_i64().and_then(chrono::DateTime::from_timestamp_millis).map(|t| t.to_rfc3339()),
        _ => None,
    })
}

fn caminho(pastas: &Pastas) -> PathBuf {
    pastas.raiz.join(crate::client_mod::arquivo_de_acesso("admin"))
}

fn ler(pastas: &Pastas) -> Option<Guardado> {
    crate::arquivos::ler_json::<Guardado>(&caminho(pastas)).filter(|g| !g.sessao.is_empty())
}

/// Nível que a tela entende; o que não for conhecido vale o menor.
fn nivel(n: &str) -> String {
    if matches!(n, "owner" | "admin") { n } else { "dev" }.to_string()
}

/// Nome, nível e validade da sessão guardada, sem tocar na rede. `None` = painel desligado.
pub fn acesso(pastas: &Pastas) -> Option<Acesso> {
    ler(pastas).map(|g| Acesso { nivel: nivel(&g.nivel), nome: g.nome, expira_em: g.expira_em })
}

fn guardar(pastas: &Pastas, sessao: &str, acesso: &Acesso) -> Resultado<()> {
    let g = Guardado {
        sessao: cofre::proteger(sessao)?,
        nome: acesso.nome.clone(),
        expira_em: acesso.expira_em.clone(),
        nivel: acesso.nivel.clone(),
    };
    crate::arquivos::gravar_json(&caminho(pastas), &g)
}

fn apagar(pastas: &Pastas) {
    let _ = std::fs::remove_file(caminho(pastas));
}

/// Garante a chave do cofre (o chaveiro bloqueia, então roda fora do runtime).
async fn garantir_cofre(pastas: &Pastas) {
    if cofre::protecao().is_none() {
        let raiz = pastas.raiz.clone();
        let _ = tokio::task::spawn_blocking(move || cofre::iniciar(&raiz)).await;
    }
}

/// Sessão em claro, só para o cabeçalho Authorization.
async fn sessao(pastas: &Pastas) -> Option<String> {
    let g = ler(pastas)?;
    garantir_cofre(pastas).await;
    cofre::abrir(&g.sessao).ok()
}

fn url(api: &str, caminho: &str) -> String {
    format!("{}{caminho}", api.trim_end_matches('/'))
}

fn sem_conexao(e: reqwest::Error) -> Erro {
    Erro::Api(format!("Não consegui falar com o servidor do Ligeirinho: {e}"))
}

async fn erro_da_api(resp: reqwest::Response) -> Option<String> {
    let e = resp.json::<ErroApi>().await.ok()?;
    let erro = e.erro.filter(|t| !t.is_empty())?;
    Some(match e.detalhe.filter(|t| !t.is_empty()) {
        Some(detalhe) => format!("{erro}\n{detalhe}"),
        None => erro,
    })
}

async fn corpo<T: DeserializeOwned>(resp: reqwest::Response) -> Resultado<T> {
    resp.json().await.map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
}

/// Guarda a sessão que a API abriu. O nível vem depois, em [`Painel::eu`].
async fn abrir_sessao(pastas: &Pastas, resp: reqwest::Response, nome_padrao: &str) -> Resultado<Acesso> {
    let r: RespostaSessao = corpo(resp).await?;
    if r.sessao.is_empty() {
        return Err(Erro::Api("Resposta inválida do servidor: veio sem sessão.".into()));
    }
    let nome = if r.nome.is_empty() { nome_padrao.to_string() } else { r.nome };
    let acesso = Acesso { nome, expira_em: r.expira_em, nivel: nivel("") };
    guardar(pastas, &r.sessao, &acesso)?;
    Ok(acesso)
}

/// Abre a sessão de admin com a conta Minecraft logada (`conta` é o token dela na API). Se a API não
/// aceitar a conta, tenta o vínculo do Discord guardado no launcher.
pub async fn entrar(http: &reqwest::Client, api: &str, pastas: &Pastas, conta: Option<&str>, vinculo: Option<&VinculoDiscord>) -> Resultado<Acesso> {
    garantir_cofre(pastas).await;
    if let Some(token) = conta {
        let resp = http.post(url(api, "/v1/admin/sessao/conta")).timeout(TEMPO_MAX).bearer_auth(token).enviar_api().await.map_err(sem_conexao)?;
        // Sem cargo (403), token da conta vencido (401) ou API antiga (404): segue pelo Discord.
        if !matches!(resp.status().as_u16(), 401 | 403 | 404) {
            return abrir_sessao(pastas, aceitar(resp).await?, "").await;
        }
    }
    let vinculo = vinculo.ok_or_else(|| {
        Erro::Validacao(match conta {
            Some(_) => "Esta conta Minecraft não tem acesso ao painel. Para entrar pelo Discord, vincule o seu primeiro.".into(),
            None => "Vincule o seu Discord primeiro".into(),
        })
    })?;
    let token = vinculo
        .token_vinculo
        .as_deref()
        .and_then(|c| cofre::abrir(c).ok())
        .ok_or_else(|| Erro::Validacao("O seu vínculo do Discord precisa ser refeito: desvincule e vincule de novo.".into()))?;
    let resp = http
        .post(url(api, "/v1/admin/sessao"))
        .timeout(TEMPO_MAX)
        .json(&json!({ "discordId": vinculo.id, "tokenVinculo": token }))
        .enviar_api()
        .await
        .map_err(sem_conexao)?;
    match resp.status().as_u16() {
        401 => return Err(Erro::Api("O seu vínculo do Discord não vale mais: desvincule e vincule de novo.".into())),
        403 => return Err(Erro::Api("Sua conta do Discord não tem permissão de administrador no servidor.".into())),
        _ => {}
    }
    abrir_sessao(pastas, aceitar(resp).await?, &vinculo.nome_exibicao).await
}

/// Sai do painel: apaga a sessão daqui e avisa a API (se ela não responder, tudo bem).
pub async fn sair(http: &reqwest::Client, api: &str, pastas: &Pastas) {
    let sessao = sessao(pastas).await;
    apagar(pastas);
    if let Some(s) = sessao {
        let _ = http.delete(url(api, "/v1/admin/sessao")).bearer_auth(s).timeout(Duration::from_secs(10)).enviar_api().await;
    }
}

/// Pedido autenticado, com a resposta ainda sem conferir (ver [`Painel::conferir`]).
async fn enviar(http: &reqwest::Client, api: &str, pastas: &Pastas, metodo: Method, caminho: &str, dados: Option<Value>) -> Resultado<reqwest::Response> {
    let Some(s) = sessao(pastas).await else {
        apagar(pastas);
        return Err(Erro::Api("Entre no painel de admin de novo.".into()));
    };
    let mut req = http.request(metodo, url(api, caminho)).bearer_auth(s).timeout(TEMPO_MAX);
    if let Some(d) = dados {
        req = req.json(&d);
    }
    req.enviar_api().await.map_err(sem_conexao)
}

/// Deixa passar só o sucesso; nos outros casos devolve o erro e o detalhe da API.
async fn aceitar(resp: reqwest::Response) -> Resultado<reqwest::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let padrao = match status.as_u16() {
        401 => "A sua sessão de admin acabou. Entre de novo.".to_string(),
        403 => "A sua conta não tem permissão para isso no painel.".to_string(),
        _ => format!("O servidor respondeu {status}."),
    };
    Err(Erro::Api(erro_da_api(resp).await.unwrap_or(padrao)))
}

/// Id que vai no caminho da URL.
fn conferir_id(id: &str) -> Resultado<&str> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(Erro::Validacao("Identificador inválido.".into()));
    }
    Ok(id)
}

fn conferir_tipo(tipo: &str) -> Resultado<&str> {
    if !TIPOS_KEY.contains(&tipo) {
        return Err(Erro::Validacao("Tipo de key inválido.".into()));
    }
    Ok(tipo)
}

/// Texto digitado que vai na query da URL.
fn na_url(texto: &str) -> String {
    url::form_urlencoded::byte_serialize(texto.trim().as_bytes()).collect()
}

/// Versão no formato `1.2.3` ou `1.2.3-tester.4`.
fn conferir_versao(versao: &str) -> Resultado<&str> {
    let versao = versao.trim();
    let (base, extra) = versao.split_once('-').map_or((versao, None), |(b, e)| (b, Some(e)));
    let numeros: Vec<&str> = base.split('.').collect();
    let base_ok = numeros.len() == 3 && numeros.iter().all(|n| n.parse::<u32>().is_ok());
    let extra_ok = extra.is_none_or(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'));
    if !base_ok || !extra_ok {
        return Err(Erro::Validacao("Escreva a versão no formato 1.2.3.".into()));
    }
    Ok(versao)
}

fn conferir_nota(nota: &str) -> Resultado<&str> {
    let nota = nota.trim();
    if nota.chars().count() > NOTA_MAX {
        return Err(Erro::Validacao(format!("A nota passou de {NOTA_MAX} caracteres.")));
    }
    Ok(nota)
}

/// Acesso de quem está no painel: os dados da conexão para cada pedido.
pub struct Painel<'a> {
    pub http: &'a reqwest::Client,
    pub api: &'a str,
    pub pastas: &'a Pastas,
}

impl Painel<'_> {
    async fn ler<T: DeserializeOwned>(&self, caminho: &str) -> Resultado<T> {
        corpo(self.mandar(Method::GET, caminho, None).await?).await
    }

    async fn mandar(&self, metodo: Method, caminho: &str, dados: Option<Value>) -> Resultado<reqwest::Response> {
        self.conferir(enviar(self.http, self.api, self.pastas, metodo, caminho, dados).await?).await
    }

    /// Deixa passar só o sucesso. 401 encerra a sessão; 403 confere antes se ela ainda vale.
    async fn conferir(&self, resp: reqwest::Response) -> Resultado<reqwest::Response> {
        match resp.status().as_u16() {
            401 => apagar(self.pastas),
            403 => drop(self.eu().await),
            _ => {}
        }
        aceitar(resp).await
    }

    /// Confere a sessão na API e guarda o nome e o nível atuais. 401/403 encerram a sessão.
    pub async fn eu(&self) -> Resultado<Acesso> {
        let resp = enviar(self.http, self.api, self.pastas, Method::GET, "/v1/admin/eu", None).await?;
        if matches!(resp.status().as_u16(), 401 | 403) {
            apagar(self.pastas);
        }
        let r: RespostaEu = corpo(aceitar(resp).await?).await?;
        // Saiu do painel durante o pedido: não regrava a sessão.
        let mut g = ler(self.pastas).ok_or_else(|| Erro::Api("Entre no painel de admin de novo.".into()))?;
        g.nivel = nivel(&r.nivel);
        if !r.nome.is_empty() {
            g.nome = r.nome;
        }
        crate::arquivos::gravar_json(&caminho(self.pastas), &g)?;
        Ok(Acesso { nome: g.nome, expira_em: g.expira_em, nivel: g.nivel })
    }

    /// Números dos últimos 7, 30 ou 90 dias.
    pub async fn metricas(&self, dias: u32) -> Resultado<Metricas> {
        if !matches!(dias, 7 | 30 | 90) {
            return Err(Erro::Validacao("O período é de 7, 30 ou 90 dias.".into()));
        }
        self.ler(&format!("/v1/admin/metricas?dias={dias}")).await
    }

    pub async fn membros(&self, busca: &str, so_testers: bool) -> Resultado<Vec<Membro>> {
        let busca = na_url(busca);
        let filtro = if so_testers { "&soTesters=1" } else { "" };
        self.ler(&format!("/v1/admin/discord/membros?busca={busca}{filtro}")).await
    }

    /// Cria a key e põe a DM na fila do Discord.
    pub async fn convidar(&self, discord_id: &str, nota: &str) -> Resultado<()> {
        let mut dados = json!({ "discordId": conferir_id(discord_id)? });
        let nota = conferir_nota(nota)?;
        if !nota.is_empty() {
            dados["nota"] = nota.into();
        }
        self.mandar(Method::POST, "/v1/admin/tester/convidar", Some(dados)).await.map(drop)
    }

    /// Keys de um tipo, ou todas com `tipo` vazio.
    pub async fn keys(&self, tipo: &str) -> Resultado<Vec<Key>> {
        match tipo {
            "" => self.ler("/v1/admin/keys").await,
            _ => self.ler(&format!("/v1/admin/keys?tipo={}", conferir_tipo(tipo)?)).await,
        }
    }

    /// Cria keys para copiar. É a única vez em que elas aparecem em claro.
    pub async fn criar_keys(&self, pedido: &PedidoKeys) -> Resultado<Vec<KeyNova>> {
        if !(1..=KEYS_MAX).contains(&pedido.quantidade) {
            return Err(Erro::Validacao(format!("A quantidade vai de 1 a {KEYS_MAX}.")));
        }
        let mut dados = json!({ "tipo": conferir_tipo(&pedido.tipo)?, "quantidade": pedido.quantidade });
        let nota = conferir_nota(&pedido.nota)?;
        if !nota.is_empty() {
            dados["nota"] = nota.into();
        }
        if let Some(quando) = pedido.expira_em.as_deref().filter(|q| !q.is_empty()) {
            if chrono::DateTime::parse_from_rfc3339(quando).is_err() {
                return Err(Erro::Validacao("Data de validade inválida.".into()));
            }
            dados["expiraEm"] = quando.into();
        }
        let r: KeysNovas = corpo(self.mandar(Method::POST, "/v1/admin/keys", Some(dados)).await?).await?;
        if r.keys.is_empty() {
            return Err(Erro::Api("Resposta inválida do servidor: veio sem key.".into()));
        }
        Ok(r.keys)
    }

    pub async fn revogar_key(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::DELETE, &format!("/v1/admin/keys/{}", conferir_id(id)?), None).await.map(drop)
    }

    pub async fn contas(&self, busca: &str) -> Resultado<Vec<ContaAdmin>> {
        self.ler(&format!("/v1/admin/contas?busca={}", na_url(busca))).await
    }

    pub async fn conta(&self, uuid: &str) -> Resultado<FichaConta> {
        self.ler(&format!("/v1/admin/contas/{}", conferir_id(uuid)?)).await
    }

    /// Suspende a conta até `ate` (ISO), ou sem prazo.
    pub async fn suspender_conta(&self, uuid: &str, motivo: &str, ate: Option<&str>) -> Resultado<()> {
        let motivo = motivo.trim();
        if motivo.is_empty() {
            return Err(Erro::Validacao("Conte o motivo da suspensão.".into()));
        }
        if motivo.chars().count() > MOTIVO_MAX {
            return Err(Erro::Validacao(format!("O motivo passou de {MOTIVO_MAX} caracteres.")));
        }
        let mut dados = json!({ "motivo": motivo });
        if let Some(quando) = ate.filter(|q| !q.is_empty()) {
            if !chrono::DateTime::parse_from_rfc3339(quando).is_ok_and(|q| q > chrono::Utc::now()) {
                return Err(Erro::Validacao("O prazo da suspensão precisa ser uma data futura.".into()));
            }
            dados["ate"] = quando.into();
        }
        self.mandar(Method::POST, &format!("/v1/admin/contas/{}/suspender", conferir_id(uuid)?), Some(dados)).await.map(drop)
    }

    pub async fn reativar_conta(&self, uuid: &str) -> Resultado<()> {
        self.mandar(Method::DELETE, &format!("/v1/admin/contas/{}/suspensao", conferir_id(uuid)?), None).await.map(drop)
    }

    pub async fn remover_dispositivo(&self, uuid: &str, id: &str) -> Resultado<()> {
        let caminho = format!("/v1/admin/contas/{}/dispositivos/{}", conferir_id(uuid)?, conferir_id(id)?);
        self.mandar(Method::DELETE, &caminho, None).await.map(drop)
    }

    /// Cargos que existem no servidor do Discord.
    pub async fn cargos(&self) -> Resultado<Vec<CargoDiscord>> {
        self.ler("/v1/admin/discord/cargos").await
    }

    pub async fn cargos_discord(&self) -> Resultado<CargosDiscord> {
        self.ler("/v1/admin/cargos-discord").await
    }

    pub async fn salvar_cargos_discord(&self, cargos: &CargosDiscord) -> Resultado<()> {
        if cargos.tester.as_deref().is_none_or(str::is_empty) {
            return Err(Erro::Validacao("Escolha o cargo de tester.".into()));
        }
        self.mandar(Method::PUT, "/v1/admin/cargos-discord", Some(json!(cargos))).await.map(drop)
    }

    pub async fn versao_minima(&self) -> Resultado<VersaoMinima> {
        self.ler("/v1/launcher/minima").await
    }

    pub async fn salvar_versao_minima(&self, minima: &str, mensagem: &str) -> Resultado<()> {
        let mensagem = mensagem.trim();
        if mensagem.chars().count() > MENSAGEM_MINIMA_MAX {
            return Err(Erro::Validacao(format!("A mensagem passou de {MENSAGEM_MINIMA_MAX} caracteres.")));
        }
        let dados = json!({ "minima": conferir_versao(minima)?, "mensagem": mensagem });
        self.mandar(Method::PUT, "/v1/admin/launcher/minima", Some(dados)).await.map(drop)
    }

    pub async fn online(&self) -> Resultado<Online> {
        self.ler("/v1/admin/online").await
    }

    /// Bugs de um status, ou todos com `status` vazio.
    pub async fn bugs(&self, status: &str) -> Resultado<Vec<Bug>> {
        match status {
            "" => self.ler("/v1/admin/bugs").await,
            _ => self.ler(&format!("/v1/admin/bugs?status={}", conferir_status_bug(status)?)).await,
        }
    }

    pub async fn mudar_bug(&self, id: &str, status: &str) -> Resultado<()> {
        let dados = json!({ "status": conferir_status_bug(status)? });
        self.mandar(Method::PATCH, &format!("/v1/admin/bugs/{}", conferir_id(id)?), Some(dados)).await.map(drop)
    }

    /// Marca o bug como útil: conta para a recompensa de quem relatou.
    pub async fn bug_util(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::POST, &format!("/v1/admin/bugs/{}/util", conferir_id(id)?), None).await.map(drop)
    }

    /// Marca o relato de um item de teste como útil.
    pub async fn relato_util(&self, teste: &str, item: &str, relato: &str) -> Resultado<()> {
        let caminho = format!("/v1/admin/testes/{}/itens/{}/relatos/{}/util", conferir_id(teste)?, conferir_id(item)?, conferir_id(relato)?);
        self.mandar(Method::POST, &caminho, None).await.map(drop)
    }

    pub async fn testes(&self) -> Resultado<Vec<Teste>> {
        self.ler("/v1/admin/testes").await
    }

    /// Aprova o item (a API junta o PR). Conflito no PR volta como erro, com o detalhe da API.
    pub async fn aprovar_item(&self, teste: &str, item: &str) -> Resultado<()> {
        let caminho = format!("/v1/admin/testes/{}/itens/{}/aprovar", conferir_id(teste)?, conferir_id(item)?);
        self.mandar(Method::POST, &caminho, None).await.map(drop)
    }

    pub async fn reprovar_item(&self, teste: &str, item: &str, motivo: &str) -> Resultado<()> {
        let motivo = motivo.trim();
        if motivo.is_empty() {
            return Err(Erro::Validacao("Conte o motivo da reprovação.".into()));
        }
        if motivo.chars().count() > MOTIVO_MAX {
            return Err(Erro::Validacao(format!("O motivo passou de {MOTIVO_MAX} caracteres.")));
        }
        let caminho = format!("/v1/admin/testes/{}/itens/{}/reprovar", conferir_id(teste)?, conferir_id(item)?);
        self.mandar(Method::POST, &caminho, Some(json!({ "motivo": motivo }))).await.map(drop)
    }

    /// Teste com os itens e vereditos, no mesmo objeto ou separados em `{teste, itens, vereditos}`.
    pub async fn teste(&self, id: &str) -> Resultado<Teste> {
        let mut v: Value = self.ler(&format!("/v1/admin/testes/{}", conferir_id(id)?)).await?;
        if v["teste"].is_object() {
            let mut teste = v["teste"].take();
            for lista in ["itens", "vereditos"] {
                if v[lista].is_array() {
                    teste[lista] = v[lista].take();
                }
            }
            v = teste;
        }
        serde_json::from_value(v).map_err(|e| Erro::Api(format!("Resposta inválida do servidor: {e}")))
    }

    pub async fn encerrar_teste(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::PATCH, &format!("/v1/admin/testes/{}", conferir_id(id)?), Some(json!({ "status": "encerrado" }))).await.map(drop)
    }

    pub async fn publicar_teste(&self, id: &str, versao: &str) -> Resultado<Publicacao> {
        let dados = json!({ "confirmarVersao": versao.trim() });
        corpo(self.mandar(Method::POST, &format!("/v1/admin/testes/{}/publicar", conferir_id(id)?), Some(dados)).await?).await
    }

    /// Manda o aviso do teste no canal. Se ele já foi avisado, só manda de novo com `forcar`.
    pub async fn avisar_teste(&self, id: &str, forcar: bool) -> Resultado<AvisoTeste> {
        let caminho = format!("/v1/admin/testes/{}/avisar", conferir_id(id)?);
        let resp = enviar(self.http, self.api, self.pastas, Method::POST, &caminho, Some(json!({ "forcar": forcar }))).await?;
        if resp.status() == reqwest::StatusCode::CONFLICT {
            let motivo = erro_da_api(resp).await.unwrap_or_else(|| "Este teste já foi avisado no canal.".into());
            return Ok(AvisoTeste { ja_avisado: Some(motivo) });
        }
        self.conferir(resp).await?;
        Ok(AvisoTeste { ja_avisado: None })
    }

    pub async fn fila(&self, status: &str) -> Resultado<Vec<ItemFila>> {
        if !matches!(status, "pendente" | "falhou" | "enviado") {
            return Err(Erro::Validacao("Filtro da fila inválido.".into()));
        }
        self.ler(&format!("/v1/admin/discord/fila?status={status}")).await
    }

    pub async fn reenviar(&self, id: &str) -> Resultado<()> {
        self.mandar(Method::POST, &format!("/v1/admin/discord/fila/{}/reenviar", conferir_id(id)?), None).await.map(drop)
    }

    pub async fn aviso(&self, mensagem: &str) -> Resultado<()> {
        let mensagem = mensagem.trim();
        if mensagem.is_empty() {
            return Err(Erro::Validacao("Escreva o aviso antes de mandar.".into()));
        }
        if mensagem.chars().count() > AVISO_MAX {
            return Err(Erro::Validacao(format!("O aviso passou de {AVISO_MAX} caracteres.")));
        }
        self.mandar(Method::POST, "/v1/admin/testes/aviso", Some(json!({ "mensagem": mensagem }))).await.map(drop)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Servidor que responde uma vez com `status` e `corpo` e devolve a requisição recebida.
    async fn servidor(status: &'static str, corpo: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let (base, h) = servidor_em_ordem(vec![(status, corpo)]).await;
        (base, tokio::spawn(async move { h.await.unwrap().remove(0) }))
    }

    /// Servidor que dá uma resposta por conexão, na ordem, e devolve as requisições recebidas.
    async fn servidor_em_ordem(respostas: Vec<(&'static str, &'static str)>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let mut pedidos = Vec::new();
            for (status, corpo) in respostas {
                pedidos.push(atender(&l, status, corpo).await);
            }
            pedidos
        });
        (base, h)
    }

    async fn atender(l: &tokio::net::TcpListener, status: &str, corpo: &str) -> String {
        let (mut s, _) = l.accept().await.unwrap();
        let mut recebido = Vec::new();
        let mut buf = [0u8; 4096];
        // Cabeçalho e corpo podem chegar em pacotes separados.
        loop {
            let n = s.read(&mut buf).await.unwrap();
            recebido.extend_from_slice(&buf[..n]);
            let texto = String::from_utf8_lossy(&recebido).to_lowercase();
            let completo = texto.split_once("\r\n\r\n").is_some_and(|(cab, corpo)| {
                let tamanho = cab.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0usize);
                corpo.len() >= tamanho
            });
            if n == 0 || completo {
                break;
            }
        }
        let r = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}", corpo.len());
        let _ = s.write_all(r.as_bytes()).await;
        String::from_utf8_lossy(&recebido).into_owned()
    }

    fn com_sessao() -> (tempfile::TempDir, Pastas) {
        cofre::chave_de_teste();
        let (d, p) = Pastas::temporarias();
        guardar(&p, "sessao-secreta", &Acesso { nome: "Ana".into(), expira_em: None, nivel: "admin".into() }).unwrap();
        (d, p)
    }

    fn vinculo() -> VinculoDiscord {
        cofre::chave_de_teste();
        VinculoDiscord { id: "42".into(), nome_exibicao: "Ana".into(), token_vinculo: Some(cofre::proteger("tok-vinculo").unwrap()), ..Default::default() }
    }

    #[tokio::test]
    async fn entrar_guarda_a_sessao_cifrada_e_os_pedidos_usam_bearer() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let http = reqwest::Client::new();
        let (api, h) = servidor("200 OK", r#"{"sessao":"sessao-secreta","expiraEm":"2026-12-16T00:00:00Z","nome":"Ana"}"#).await;
        let a = entrar(&http, &api, &p, None, Some(&v)).await.unwrap();
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/sessao "), "{req}");
        assert!(req.contains(r#""discordId":"42""#) && req.contains(r#""tokenVinculo":"tok-vinculo""#), "{req}");
        assert_eq!(acesso(&p), Some(a.clone()));
        assert_eq!(a.expira_em.as_deref(), Some("2026-12-16T00:00:00Z"));
        assert!(!std::fs::read_to_string(caminho(&p)).unwrap().contains("sessao-secreta"));
        assert!(!serde_json::to_string(&a).unwrap().contains("secreta"));

        let (api, h) = servidor("200 OK", "[]").await;
        assert!(Painel { http: &http, api: &api, pastas: &p }.membros("José & cia", true).await.unwrap().is_empty());
        let req = h.await.unwrap();
        assert!(req.starts_with("GET /v1/admin/discord/membros?busca=Jos%C3%A9+%26+cia&soTesters=1 "), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer sessao-secreta"), "{req}");
    }

    #[tokio::test]
    async fn entrar_recusado_nao_guarda_nada() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let http = reqwest::Client::new();
        let e = entrar(&http, "http://127.0.0.1:9", &p, None, None).await.unwrap_err();
        assert_eq!(e.to_string(), "Vincule o seu Discord primeiro");
        let antigo = VinculoDiscord { token_vinculo: None, ..v.clone() };
        let e = entrar(&http, "http://127.0.0.1:9", &p, None, Some(&antigo)).await.unwrap_err();
        assert!(e.to_string().contains("precisa ser refeito"), "{e}");
        for (status, texto) in [("401 Unauthorized", "não vale mais"), ("403 Forbidden", "não tem permissão de administrador")] {
            let (api, _h) = servidor(status, "{}").await;
            let e = entrar(&http, &api, &p, None, Some(&v)).await.unwrap_err();
            assert!(e.to_string().contains(texto), "{e}");
        }
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn sair_apaga_a_sessao_e_avisa_a_api() {
        let (_d, p) = com_sessao();
        let (api, h) = servidor("204 No Content", "").await;
        sair(&reqwest::Client::new(), &api, &p).await;
        assert!(acesso(&p).is_none() && !caminho(&p).exists());
        let req = h.await.unwrap();
        assert!(req.starts_with("DELETE /v1/admin/sessao "), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer sessao-secreta"), "{req}");

        // API fora do ar: a sessão some daqui do mesmo jeito.
        let (_d, p) = com_sessao();
        sair(&reqwest::Client::new(), "http://127.0.0.1:9", &p).await;
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn recusa_401_e_403_derrubam_a_sessao_com_o_motivo() {
        let http = reqwest::Client::new();
        for (status, corpo, motivo) in [
            ("401 Unauthorized", "{}", "A sua sessão de admin acabou. Entre de novo."),
            ("403 Forbidden", r#"{"erro":"Você não é mais admin."}"#, "Você não é mais admin."),
        ] {
            let (_d, p) = com_sessao();
            let (api, _h) = servidor(status, corpo).await;
            let e = Painel { http: &http, api: &api, pastas: &p }.eu().await.unwrap_err();
            assert_eq!(e.to_string(), motivo);
            assert!(acesso(&p).is_none(), "{status} devia derrubar a sessão");
        }
    }

    #[tokio::test]
    async fn outros_erros_mantem_a_sessao() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, _h) = servidor("503 Service Unavailable", r#"{"erro":"Falta configurar o GitHub."}"#).await;
        let e = Painel { http: &http, api: &api, pastas: &p }.publicar_teste("t1", "1.0.3").await.unwrap_err();
        assert_eq!(e.to_string(), "Falta configurar o GitHub.");
        assert!(Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p }.eu().await.is_err());
        assert!(acesso(&p).is_some());
    }

    #[test]
    fn id_em_numero_ou_texto_e_data_em_iso_ou_ms() {
        let fila: Vec<ItemFila> = serde_json::from_str(
            r#"[{"id":7,"tipo":"dm","teste_id":null,"tentativas":3,"ultimo_erro":"DM fechada","criado_em":1764547200000},
                {"id":"f-8","tipo":"canal","tentativas":null,"ultimo_erro":null,"criado_em":"2025-12-01T00:00:00Z"}]"#,
        )
        .unwrap();
        assert_eq!((fila[0].id.as_str(), fila[1].id.as_str()), ("7", "f-8"));
        assert_eq!(fila[0].criado_em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert_eq!(fila[1].criado_em.as_deref(), Some("2025-12-01T00:00:00Z"));
        assert_eq!(fila[1].tentativas, 0);
        let tela = serde_json::to_string(&fila[0]).unwrap();
        assert!(tela.contains("\"ultimoErro\"") && tela.contains("\"criadoEm\""), "{tela}");
        assert!(serde_json::from_str::<ItemFila>(r#"{"id":null}"#).is_err());
    }

    #[test]
    fn le_membros_keys_e_online() {
        let m: Membro = serde_json::from_str(r#"{"id":"1","nome":"ana","apelido":null,"avatarUrl":null,"tester":true,"temKeyAtiva":false}"#).unwrap();
        assert!(m.tester && !m.tem_key_ativa && m.apelido.is_none());

        let k: Vec<Key> = serde_json::from_str(
            r#"[{"id":1,"nota":null,"criadaEm":1764547200000,"revogada":false,"convidado":{"discordId":"42","nome":"Ana"},
                 "resgatadaEm":"2025-12-02T00:00:00Z","resgatadaPor":{"nome":"AnaMC","uuid":"abc","discordId":null},"ultimoAcesso":null},
                {"id":"k2","nota":"amigo","criadaEm":"2025-12-01T00:00:00Z","revogada":true}]"#,
        )
        .unwrap();
        assert_eq!((k[0].id.as_str(), k[0].nota.as_str()), ("1", ""));
        assert_eq!(k[0].convidado.as_ref().unwrap().discord_id.as_deref(), Some("42"));
        assert_eq!(k[0].resgatada_por.as_ref().unwrap().nome, "AnaMC");
        assert!(k[0].ultimo_acesso.is_none() && k[1].revogada && k[1].convidado.is_none());

        let o: Online = serde_json::from_str(
            r#"{"launcherAberto":2,"jogando":1,"usuarios":[{"nome":"Ana","uuid":"abc","estado":"jogando","versaoMinecraft":"1.8.9","ligeirinho":true,"desde":1764547200000}]}"#,
        )
        .unwrap();
        assert_eq!((o.launcher_aberto, o.jogando, o.usuarios.len()), (2, 1, 1));
        assert!(o.usuarios[0].desde.is_some() && o.usuarios[0].servidor.is_none());
    }

    #[tokio::test]
    async fn le_as_metricas_do_periodo() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor(
            "200 OK",
            r#"{"jogadoresPorDia":[{"dia":"2026-12-15","total":3},{"dia":"2026-12-16","total":null}],
                "versoes":[{"versao":"1.0.3","contas":4},{"versao":null,"contas":1}],"crashesPorVersao":[{"versao":"1.0.2","total":2}],
                "keysAtivadas":[{"dia":"2026-12-16","tipo":"tester","total":5}],"bugs":{"novos":1,"confirmados":2,"resolvidos":3},"relatos":{"total":9,"uteis":4}}"#,
        )
        .await;
        let m = Painel { http: &http, api: &api, pastas: &p }.metricas(30).await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /v1/admin/metricas?dias=30 "));
        assert_eq!((m.jogadores_por_dia[0].dia.as_str(), m.jogadores_por_dia[0].total, m.jogadores_por_dia[1].total), ("2026-12-15", 3, 0));
        assert_eq!((m.versoes[0].versao.as_str(), m.versoes[0].contas, m.versoes[1].versao.as_str()), ("1.0.3", 4, ""));
        assert_eq!((m.crashes_por_versao[0].versao.as_str(), m.crashes_por_versao[0].total), ("1.0.2", 2));
        assert_eq!((m.keys_ativadas[0].tipo.as_str(), m.keys_ativadas[0].total), ("tester", 5));
        assert_eq!((m.bugs.novos, m.bugs.confirmados, m.bugs.resolvidos), (1, 2, 3));
        assert_eq!((m.relatos.total, m.relatos.uteis), (9, 4));
        // A tela lê em camelCase.
        let tela = serde_json::to_string(&m).unwrap();
        assert!(["\"jogadoresPorDia\"", "\"crashesPorVersao\"", "\"keysAtivadas\""].iter().all(|c| tela.contains(c)), "{tela}");
    }

    #[tokio::test]
    async fn metricas_sem_dados_valem_zero_e_o_periodo_e_conferido() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        for corpo in ["{}", r#"{"jogadoresPorDia":null,"versoes":null,"crashesPorVersao":null,"keysAtivadas":null,"bugs":null,"relatos":null}"#] {
            let (api, _h) = servidor("200 OK", corpo).await;
            let m = Painel { http: &http, api: &api, pastas: &p }.metricas(7).await.unwrap();
            assert!(m.jogadores_por_dia.is_empty() && m.versoes.is_empty() && m.crashes_por_versao.is_empty() && m.keys_ativadas.is_empty());
            assert_eq!((m.bugs.novos, m.relatos.uteis), (0, 0));
        }
        // Período inválido nem sai daqui.
        let painel = Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p };
        for dias in [0, 8, 365] {
            assert!(matches!(painel.metricas(dias).await, Err(Erro::Validacao(_))), "{dias}");
        }
    }

    #[test]
    fn le_quando_o_teste_foi_avisado() {
        let t: Vec<Teste> = serde_json::from_str(
            r#"[{"id":1,"versao":"1.0.0","avisadoEm":null},{"id":2,"versao":"1.0.1"},
                {"id":3,"versao":"1.0.2","avisadoEm":"2025-12-01T00:00:00Z"},{"id":4,"versao":"1.0.3","avisadoEm":1764547200000}]"#,
        )
        .unwrap();
        assert!(t[0].avisado_em.is_none() && t[1].avisado_em.is_none());
        assert_eq!(t[2].avisado_em.as_deref(), Some("2025-12-01T00:00:00Z"));
        assert_eq!(t[3].avisado_em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert!(serde_json::to_string(&t[2]).unwrap().contains(r#""avisadoEm":"2025-12-01T00:00:00Z""#));
    }

    #[tokio::test]
    async fn avisar_teste_devolve_o_409_e_forca_o_reenvio() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor("409 Conflict", r#"{"erro":"Este teste já foi avisado."}"#).await;
        let r = Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", false).await.unwrap();
        assert_eq!(r.ja_avisado.as_deref(), Some("Este teste já foi avisado."));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/testes/5/avisar ") && req.contains(r#""forcar":false"#), "{req}");
        assert!(acesso(&p).is_some());

        let (api, h) = servidor("200 OK", r#"{"fila":7}"#).await;
        let r = Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", true).await.unwrap();
        assert!(r.ja_avisado.is_none());
        assert!(h.await.unwrap().contains(r#""forcar":true"#));

        let (api, _h) = servidor("401 Unauthorized", "{}").await;
        assert!(Painel { http: &http, api: &api, pastas: &p }.avisar_teste("5", false).await.is_err());
        assert!(acesso(&p).is_none());
    }

    const SESSAO: &str = r#"{"sessao":"sessao-secreta","expiraEm":"2026-12-16T00:00:00Z","nome":"Ana"}"#;

    #[tokio::test]
    async fn entrar_pela_conta_minecraft_nao_usa_o_discord() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let (api, h) = servidor("200 OK", SESSAO).await;
        let a = entrar(&reqwest::Client::new(), &api, &p, Some("conta-tok"), Some(&v)).await.unwrap();
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/sessao/conta "), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer conta-tok") && !req.contains("tok-vinculo"), "{req}");
        assert_eq!(a.nivel, "dev", "sem o nível da API vale o menor");
        assert_eq!(acesso(&p), Some(a));
    }

    #[tokio::test]
    async fn conta_recusada_cai_para_o_discord() {
        let v = vinculo();
        let http = reqwest::Client::new();
        for status in ["401 Unauthorized", "403 Forbidden", "404 Not Found"] {
            let (_d, p) = Pastas::temporarias();
            let (api, h) = servidor_em_ordem(vec![(status, "{}"), ("200 OK", SESSAO)]).await;
            entrar(&http, &api, &p, Some("conta-tok"), Some(&v)).await.unwrap();
            let pedidos = h.await.unwrap();
            assert!(pedidos[0].starts_with("POST /v1/admin/sessao/conta "), "{status}: {}", pedidos[0]);
            assert!(pedidos[1].starts_with("POST /v1/admin/sessao ") && pedidos[1].contains(r#""tokenVinculo":"tok-vinculo""#), "{status}: {}", pedidos[1]);
            assert!(acesso(&p).is_some());

            // Sem vínculo não há para onde cair.
            let (_d, p) = Pastas::temporarias();
            let (api, _h) = servidor(status, "{}").await;
            let e = entrar(&http, &api, &p, Some("conta-tok"), None).await.unwrap_err();
            assert!(e.to_string().contains("Esta conta Minecraft não tem acesso"), "{status}: {e}");
            assert!(acesso(&p).is_none());
        }
    }

    #[tokio::test]
    async fn outro_erro_da_conta_nao_tenta_o_discord() {
        let v = vinculo();
        let (_d, p) = Pastas::temporarias();
        let (api, h) = servidor_em_ordem(vec![("500 Internal Server Error", r#"{"erro":"Falhou.","detalhe":"banco fora"}"#)]).await;
        let e = entrar(&reqwest::Client::new(), &api, &p, Some("conta-tok"), Some(&v)).await.unwrap_err();
        assert_eq!(e.to_string(), "Falhou.\nbanco fora");
        assert_eq!(h.await.unwrap().len(), 1);
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn eu_guarda_o_nivel_e_o_desconhecido_vale_dev() {
        let http = reqwest::Client::new();
        for (corpo, esperado) in [
            (r#"{"nome":"Bia","nivel":"owner"}"#, "owner"),
            (r#"{"nome":"Bia","nivel":"admin"}"#, "admin"),
            (r#"{"nome":"Bia","nivel":"dev"}"#, "dev"),
            (r#"{"nome":"Bia","nivel":"chefe"}"#, "dev"),
            (r#"{"nome":"Bia","nivel":null}"#, "dev"),
        ] {
            let (_d, p) = com_sessao();
            let (api, _h) = servidor("200 OK", corpo).await;
            let a = Painel { http: &http, api: &api, pastas: &p }.eu().await.unwrap();
            assert_eq!((a.nome.as_str(), a.nivel.as_str()), ("Bia", esperado), "{corpo}");
            assert_eq!(acesso(&p), Some(a));
            assert_eq!(sessao(&p).await.as_deref(), Some("sessao-secreta"));
        }
        // Sessão guardada por uma versão antiga, sem nível.
        let antigo: Guardado = serde_json::from_str(r#"{"sessao":"x","nome":"Ana"}"#).unwrap();
        assert_eq!(nivel(&antigo.nivel), "dev");
    }

    #[tokio::test]
    async fn recusa_403_so_derruba_se_a_sessao_nao_vale_mais() {
        let http = reqwest::Client::new();
        let falta_nivel = ("403 Forbidden", r#"{"erro":"Só admin."}"#);

        let (_d, p) = com_sessao();
        let (api, h) = servidor_em_ordem(vec![falta_nivel, ("200 OK", r#"{"nome":"Ana","nivel":"dev"}"#)]).await;
        let e = Painel { http: &http, api: &api, pastas: &p }.keys("").await.unwrap_err();
        assert_eq!(e.to_string(), "Só admin.");
        assert!(h.await.unwrap()[1].starts_with("GET /v1/admin/eu "));
        assert_eq!(acesso(&p).unwrap().nivel, "dev", "o nível rebaixado fica guardado");

        let (_d, p) = com_sessao();
        let (api, _h) = servidor_em_ordem(vec![falta_nivel, ("403 Forbidden", "{}")]).await;
        assert!(Painel { http: &http, api: &api, pastas: &p }.keys("").await.is_err());
        assert!(acesso(&p).is_none());
    }

    #[tokio::test]
    async fn le_itens_e_relatos_do_teste() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, _h) = servidor(
            "200 OK",
            r#"{"id":5,"produto":"mod","versao":"1.2.0","status":"aberto","avisadoEm":null,"itens":[
                {"id":9,"titulo":"Zoom","descricao":"Tecla C","pr":{"repo":"o/r","numero":12,"url":"https://github.com/o/r/pull/12","branch":"zoom"},
                 "status":"em_teste","resumo":{"funcionando":2,"comBug":1,"naoFunciona":0},
                 "relatos":[{"tester":{"nome":"Ana"},"status":"com_bug","mensagem":"Trava","printUrl":"https://x/p.png","logUrl":"https://x/l.gz",
                             "sistema":{"so":"linux","versaoLauncher":"1.0.3"},"em":1764547200000},
                            {"tester":"Bia","status":"funcionando","mensagem":null,"sistema":null}]},
                {"id":"i2","titulo":"Sem PR","descricao":null,"pr":null,"status":"aprovado","resumo":null,"relatos":null}]}"#,
        )
        .await;
        let t = Painel { http: &http, api: &api, pastas: &p }.teste("5").await.unwrap();
        assert_eq!(t.itens.len(), 2);
        let (a, b) = (&t.itens[0], &t.itens[1]);
        assert_eq!((a.id.as_str(), a.status.as_str(), a.pr.as_ref().unwrap().numero), ("9", "em_teste", Some(12)));
        assert_eq!((a.resumo.funcionando, a.resumo.com_bug, a.resumo.nao_funciona), (2, 1, 0));
        let r = &a.relatos[0];
        assert_eq!((r.tester.as_str(), r.status.as_str(), r.mensagem.as_str()), ("Ana", "com_bug", "Trava"));
        assert_eq!((r.print_url.as_deref(), r.log_url.as_deref()), (Some("https://x/p.png"), Some("https://x/l.gz")));
        assert_eq!(r.sistema.as_ref().unwrap()["so"], "linux");
        assert_eq!(r.em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert!(a.relatos[1].mensagem.is_empty() && a.relatos[1].print_url.is_none() && a.relatos[1].sistema.is_none());
        assert!(b.pr.is_none() && b.relatos.is_empty() && b.resumo.funcionando == 0);
        // A tela lê em camelCase.
        let tela = serde_json::to_string(a).unwrap();
        assert!(["\"comBug\":1", "\"naoFunciona\":0", "\"printUrl\"", "\"logUrl\""].iter().all(|c| tela.contains(c)), "{tela}");
    }

    #[tokio::test]
    async fn le_filtra_e_muda_bugs() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor(
            "200 OK",
            r#"[{"id":3,"titulo":"Trava","descricao":"Ao abrir","onde":"jogo","conta":{"uuid":"u-1","nome":"Ana","discordId":"42"},
                 "versoes":{"launcher":"1.0.3"},"sistema":"linux","printUrl":"https://x/p.png","logUrl":"https://x/l.gz","status":"novo","util":true,"em":1764547200000},
                {"id":"b-4","titulo":"Sem nada","descricao":null,"conta":null,"versoes":null,"sistema":null,"printUrl":null,"status":"resolvido","util":null}]"#,
        )
        .await;
        let b = Painel { http: &http, api: &api, pastas: &p }.bugs("").await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /v1/admin/bugs "));
        assert_eq!((b[0].id.as_str(), b[0].onde.as_str(), b[0].status.as_str(), b[0].util), ("3", "jogo", "novo", true));
        assert_eq!(b[0].conta.as_ref().unwrap().discord_id.as_deref(), Some("42"));
        assert_eq!((b[0].versoes.as_ref().unwrap()["launcher"].as_str(), b[0].sistema.clone()), (Some("1.0.3"), Some(json!("linux"))));
        assert_eq!(b[0].em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert!(b[1].conta.is_none() && b[1].print_url.is_none() && b[1].log_url.is_none() && !b[1].util && b[1].descricao.is_empty());
        let tela = serde_json::to_string(&b[0]).unwrap();
        assert!(tela.contains("\"printUrl\"") && tela.contains("\"logUrl\""), "{tela}");

        let (api, h) = servidor_em_ordem(vec![("200 OK", "[]"), ("200 OK", "{}"), ("200 OK", "{}")]).await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        assert!(painel.bugs("confirmado").await.unwrap().is_empty());
        painel.mudar_bug("3", "resolvido").await.unwrap();
        painel.bug_util("3").await.unwrap();
        let pedidos = h.await.unwrap();
        assert!(pedidos[0].starts_with("GET /v1/admin/bugs?status=confirmado "), "{}", pedidos[0]);
        assert!(pedidos[1].starts_with("PATCH /v1/admin/bugs/3 ") && pedidos[1].ends_with(r#"{"status":"resolvido"}"#), "{}", pedidos[1]);
        assert!(pedidos[2].starts_with("POST /v1/admin/bugs/3/util "), "{}", pedidos[2]);

        // Pedido inválido nem sai daqui.
        let painel = Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p };
        assert!(matches!(painel.bugs("novo&x=1").await, Err(Erro::Validacao(_))));
        assert!(matches!(painel.mudar_bug("3", "").await, Err(Erro::Validacao(_))));
        assert!(matches!(painel.mudar_bug("../3", "novo").await, Err(Erro::Validacao(_))));
        assert!(matches!(painel.bug_util("").await, Err(Erro::Validacao(_))));
    }

    #[tokio::test]
    async fn marca_o_relato_como_util() {
        let r: Vec<Relato> = serde_json::from_str(r#"[{"id":8,"util":true,"tester":"Ana"},{"id":"r-9","util":null,"tester":"Bia"},{"id":null,"tester":"Caio"},{"tester":"Duda"}]"#).unwrap();
        assert_eq!((r[0].id.as_deref(), r[0].util), (Some("8"), true));
        assert_eq!((r[1].id.as_deref(), r[1].util), (Some("r-9"), false));
        assert!(r[2].id.is_none() && r[3].id.is_none() && !r[3].util, "API antiga não manda o id");

        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor("200 OK", "{}").await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        assert!(matches!(painel.relato_util("5", "9", "../8").await, Err(Erro::Validacao(_))));
        painel.relato_util("5", "9", "8").await.unwrap();
        assert!(h.await.unwrap().starts_with("POST /v1/admin/testes/5/itens/9/relatos/8/util "));
    }

    #[tokio::test]
    async fn aprovar_mostra_o_conflito_e_reprovar_exige_motivo() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor("409 Conflict", r#"{"erro":"O PR tem conflito.","detalhe":"src/a.rs"}"#).await;
        let e = Painel { http: &http, api: &api, pastas: &p }.aprovar_item("5", "9").await.unwrap_err();
        assert_eq!(e.to_string(), "O PR tem conflito.\nsrc/a.rs");
        assert!(h.await.unwrap().starts_with("POST /v1/admin/testes/5/itens/9/aprovar "));
        assert!(acesso(&p).is_some());

        let (api, _h) = servidor("200 OK", r#"{"ok":true,"sha":"abc"}"#).await;
        Painel { http: &http, api: &api, pastas: &p }.aprovar_item("5", "9").await.unwrap();

        let (api, h) = servidor("200 OK", r#"{"ok":true}"#).await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        assert_eq!(painel.reprovar_item("5", "9", "  ").await.unwrap_err().to_string(), "Conte o motivo da reprovação.");
        assert!(painel.reprovar_item("5", "../9", "x").await.is_err());
        painel.reprovar_item("5", "9", " Trava ").await.unwrap();
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/testes/5/itens/9/reprovar ") && req.contains(r#"{"motivo":"Trava"}"#), "{req}");
    }

    #[tokio::test]
    async fn le_e_salva_a_versao_minima() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor_em_ordem(vec![
            ("200 OK", r#"{"minima":"1.0.3","mensagem":"Atualize."}"#),
            ("200 OK", r#"{"minima":null,"mensagem":null}"#),
            ("200 OK", "{}"),
        ])
        .await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        let v = painel.versao_minima().await.unwrap();
        assert_eq!((v.minima.as_str(), v.mensagem.as_str()), ("1.0.3", "Atualize."));
        let v = painel.versao_minima().await.unwrap();
        assert!(v.minima.is_empty() && v.mensagem.is_empty(), "nenhuma versão definida");
        painel.salvar_versao_minima(" 1.0.4-tester.2 ", " Correção importante. ").await.unwrap();
        let pedidos = h.await.unwrap();
        assert!(pedidos[0].starts_with("GET /v1/launcher/minima "), "{}", pedidos[0]);
        assert!(pedidos[2].starts_with("PUT /v1/admin/launcher/minima "), "{}", pedidos[2]);
        let enviado: Value = serde_json::from_str(pedidos[2].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(enviado, json!({ "minima": "1.0.4-tester.2", "mensagem": "Correção importante." }));

        // Pedido inválido nem sai daqui.
        let painel = Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p };
        for ruim in ["", "abc", "1.0", "1.0.0.0", "1..3", "1.0.3-", "1.0.3-a b", "v1.0.3"] {
            assert!(matches!(painel.salvar_versao_minima(ruim, "").await, Err(Erro::Validacao(_))), "{ruim}");
        }
        let longa = "a".repeat(MENSAGEM_MINIMA_MAX + 1);
        assert!(matches!(painel.salvar_versao_minima("1.0.3", &longa).await, Err(Erro::Validacao(_))));
    }

    #[tokio::test]
    async fn cria_filtra_e_revoga_keys() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let pedido = PedidoKeys { tipo: "premium_beta".into(), quantidade: 2, nota: " amigos ".into(), expira_em: Some("2027-01-01T23:59:59Z".into()) };
        let (api, h) = servidor("200 OK", r#"{"keys":[{"id":1,"key":"LIGE-A","tipo":"premium_beta"},{"id":"k2","key":"LIGE-B","tipo":"premium_beta"}]}"#).await;
        let novas = Painel { http: &http, api: &api, pastas: &p }.criar_keys(&pedido).await.unwrap();
        assert_eq!((novas[0].id.as_str(), novas[0].key.as_str(), novas[1].id.as_str()), ("1", "LIGE-A", "k2"));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/admin/keys "), "{req}");
        let enviado: Value = serde_json::from_str(req.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(enviado, json!({ "tipo": "premium_beta", "quantidade": 2, "nota": "amigos", "expiraEm": "2027-01-01T23:59:59Z" }));

        // Pedido inválido nem sai daqui.
        let painel = Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p };
        for ruim in [
            PedidoKeys { tipo: "chefe".into(), ..pedido.clone() },
            PedidoKeys { quantidade: 0, ..pedido.clone() },
            PedidoKeys { quantidade: KEYS_MAX + 1, ..pedido.clone() },
            PedidoKeys { expira_em: Some("amanhã".into()), ..pedido.clone() },
        ] {
            assert!(matches!(painel.criar_keys(&ruim).await, Err(Erro::Validacao(_))), "{ruim:?}");
        }

        let (api, h) = servidor("200 OK", r#"[{"id":1,"tipo":"dev","revogada":false,"expiraEm":1764547200000,"resgatadaPor":{"nome":"AnaMC"}}]"#).await;
        let k = Painel { http: &http, api: &api, pastas: &p }.keys("dev").await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /v1/admin/keys?tipo=dev "));
        assert_eq!((k[0].tipo.as_str(), k[0].expira_em.as_deref()), ("dev", Some("2025-12-01T00:00:00+00:00")));
        assert_eq!(k[0].resgatada_por.as_ref().unwrap().nome, "AnaMC");

        let (api, h) = servidor("204 No Content", "").await;
        Painel { http: &http, api: &api, pastas: &p }.revogar_key("k2").await.unwrap();
        assert!(h.await.unwrap().starts_with("DELETE /v1/admin/keys/k2 "));
    }

    #[tokio::test]
    async fn le_contas_e_cargos_e_salva_os_cargos_do_discord() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor(
            "200 OK",
            r#"[{"uuid":"u1","nome":"Ana","cargos":["dev","tester"],"premium":{"ativo":true,"vitalicio":false,"ate":"2027-01-01T00:00:00Z"},
                 "selos":["beta"],"primeiroLoginEm":1764547200000,"discordId":"42"},
                {"uuid":"u2","nome":"Bia","cargos":null,"premium":null,"selos":null,"primeiroLoginEm":null}]"#,
        )
        .await;
        let c = Painel { http: &http, api: &api, pastas: &p }.contas(" a b ").await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /v1/admin/contas?busca=a+b "));
        assert_eq!((c[0].cargos.len(), c[0].selos[0].as_str(), c[0].premium.ativo), (2, "beta", true));
        assert!(c[0].premium.ate.is_some() && c[0].primeiro_login_em.is_some());
        assert!(c[1].cargos.is_empty() && !c[1].premium.ativo && c[1].discord_id.is_none());

        let (api, _h) = servidor("200 OK", r##"[{"id":"10","nome":"Tester","cor":"#ff0000"},{"id":"11","nome":"Dev","cor":255},{"id":"12","nome":"Sem cor","cor":null}]"##).await;
        let cargos = Painel { http: &http, api: &api, pastas: &p }.cargos().await.unwrap();
        assert_eq!((cargos[0].cor.clone(), cargos[1].cor.clone(), cargos[2].cor.clone()), (Some(json!("#ff0000")), Some(json!(255)), None));

        let (api, _h) = servidor("200 OK", r#"{"tester":"10","dev":null}"#).await;
        let atuais = Painel { http: &http, api: &api, pastas: &p }.cargos_discord().await.unwrap();
        assert_eq!(atuais, CargosDiscord { tester: Some("10".into()), ..Default::default() });

        let (api, h) = servidor("200 OK", "{}").await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        assert!(painel.salvar_cargos_discord(&CargosDiscord::default()).await.is_err());
        painel.salvar_cargos_discord(&atuais).await.unwrap();
        let req = h.await.unwrap();
        assert!(req.starts_with("PUT /v1/admin/cargos-discord ") && req.ends_with(r#"{"tester":"10"}"#), "{req}");
    }

    #[tokio::test]
    async fn le_a_ficha_do_jogador() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let (api, h) = servidor(
            "200 OK",
            r#"{"uuid":"u-1","nome":"Ana","nivel":"tester","selos":["beta"],"premium":{"ativo":true,"vitalicio":true},"discordId":"42",
                "primeiroLoginEm":1764547200000,"ultimoAcesso":"2026-12-16T00:00:00Z",
                "keys":[{"id":1,"tipo":"tester","resgatadaEm":"2026-12-01T00:00:00Z","expiraEm":null,"revogada":true}],
                "dispositivos":[{"id":7,"nome":"PC","so":"linux","ultimoUso":1764547200000,"ativo":true},{"id":"d-8","nome":null,"so":null}],
                "suspensa":{"motivo":"Trapaça","ate":"2027-01-01T00:00:00Z"},"bugs":3,"relatosUteis":[{"id":1},{"id":2}]}"#,
        )
        .await;
        let f = Painel { http: &http, api: &api, pastas: &p }.conta("u-1").await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /v1/admin/contas/u-1 "));
        assert_eq!((f.nome.as_str(), f.nivel.as_str(), f.selos[0].as_str(), f.discord_id.as_deref()), ("Ana", "tester", "beta", Some("42")));
        assert!(f.premium.vitalicio && f.keys[0].revogada && f.keys[0].resgatada_em.is_some());
        assert_eq!(f.primeiro_login_em.as_deref(), Some("2025-12-01T00:00:00+00:00"));
        assert_eq!((f.dispositivos[0].id.as_str(), f.dispositivos[0].ativo), ("7", true));
        assert!(f.dispositivos[1].nome.is_empty() && !f.dispositivos[1].ativo);
        let s = f.suspensa.as_ref().unwrap();
        assert_eq!((s.motivo.as_str(), s.ate.as_deref()), ("Trapaça", Some("2027-01-01T00:00:00Z")));
        assert_eq!((f.bugs, f.relatos_uteis), (3, 2), "número ou lista");
        let tela = serde_json::to_string(&f).unwrap();
        assert!(["\"ultimoAcesso\"", "\"ultimoUso\"", "\"resgatadaEm\"", "\"relatosUteis\":2"].iter().all(|c| tela.contains(c)), "{tela}");

        // Conta nova, quase tudo vazio.
        let (api, _h) = servidor("200 OK", r#"{"uuid":"u-2","nome":"Bia","nivel":null,"selos":null,"premium":null,"keys":null,"dispositivos":null,"suspensa":null,"bugs":null}"#).await;
        let f = Painel { http: &http, api: &api, pastas: &p }.conta("u-2").await.unwrap();
        assert!(f.suspensa.is_none() && f.keys.is_empty() && f.dispositivos.is_empty() && !f.premium.ativo);
        assert_eq!((f.bugs, f.relatos_uteis), (0, 0));
    }

    #[tokio::test]
    async fn suspende_reativa_e_remove_computador() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        let ok = ("200 OK", r#"{"ok":true}"#);
        let (api, h) = servidor_em_ordem(vec![ok, ok, ok, ok]).await;
        let painel = Painel { http: &http, api: &api, pastas: &p };
        let ate = (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339();
        painel.suspender_conta("u-1", " Trapaça ", Some(&ate)).await.unwrap();
        painel.suspender_conta("u-1", "Trapaça", None).await.unwrap();
        painel.reativar_conta("u-1").await.unwrap();
        painel.remover_dispositivo("u-1", "7").await.unwrap();
        let pedidos = h.await.unwrap();
        let enviado = |i: usize| serde_json::from_str::<Value>(pedidos[i].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert!(pedidos[0].starts_with("POST /v1/admin/contas/u-1/suspender "), "{}", pedidos[0]);
        assert_eq!(enviado(0), json!({ "motivo": "Trapaça", "ate": ate }));
        assert_eq!(enviado(1), json!({ "motivo": "Trapaça" }), "sem prazo não manda a data");
        assert!(pedidos[2].starts_with("DELETE /v1/admin/contas/u-1/suspensao "), "{}", pedidos[2]);
        assert!(pedidos[3].starts_with("DELETE /v1/admin/contas/u-1/dispositivos/7 "), "{}", pedidos[3]);

        // Pedido inválido nem sai daqui.
        let painel = Painel { http: &http, api: "http://127.0.0.1:9", pastas: &p };
        let longo = "a".repeat(MOTIVO_MAX + 1);
        for (uuid, motivo, ate) in [
            ("u-1", "  ", None),
            ("u-1", longo.as_str(), None),
            ("u-1", "x", Some("amanhã")),
            ("u-1", "x", Some("2020-01-01T00:00:00Z")),
            ("../u-1", "x", None),
        ] {
            assert!(matches!(painel.suspender_conta(uuid, motivo, ate).await, Err(Erro::Validacao(_))), "{uuid} {ate:?}");
        }
        assert!(matches!(painel.conta("a/b").await, Err(Erro::Validacao(_))));
        assert!(matches!(painel.reativar_conta("").await, Err(Erro::Validacao(_))));
        assert!(matches!(painel.remover_dispositivo("u-1", "../7").await, Err(Erro::Validacao(_))));
    }

    #[tokio::test]
    async fn le_o_detalhe_do_teste_nos_dois_formatos() {
        let (_d, p) = com_sessao();
        let http = reqwest::Client::new();
        for corpo in [
            r#"{"id":5,"produto":"mod","versao":"1.2.0","titulo":null,"status":"aberto","criadoEm":1764547200000,"aprovadas":1,"bugadas":0,"vereditos":[{"tester":"Ana","status":"aprovada","mensagem":null,"em":1764547200000}]}"#,
            r#"{"teste":{"id":"5","produto":"mod","versao":"1.2.0","status":"aberto","aprovadas":1,"bugadas":0},"vereditos":[{"tester":{"nome":"Ana"},"status":"aprovada","mensagem":"","em":"2025-12-01T00:00:00Z"}]}"#,
        ] {
            let (api, h) = servidor("200 OK", corpo).await;
            let t = Painel { http: &http, api: &api, pastas: &p }.teste("5").await.unwrap();
            assert!(h.await.unwrap().starts_with("GET /v1/admin/testes/5 "));
            assert_eq!((t.id.as_str(), t.aprovadas, t.vereditos.len()), ("5", 1, 1));
            assert_eq!(t.vereditos[0].tester, "Ana");
            assert!(t.vereditos[0].em.is_some());
        }
    }
}
