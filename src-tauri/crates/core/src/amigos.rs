//! Amigos e presença (contrato em client/docs/api.md, seção "Amigos e presença").
//! Usa o mesmo login da API que os cosméticos (desafio da Mojang).

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::contas::Contas;
use crate::cosmeticos::Cosmeticos as Api;
use crate::{Erro, Resultado};

/// Modpack da instância na presença. `fonte`: modrinth, curseforge, ligeirinho ou local.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresencaModpack {
    pub fonte: String,
    pub id: String,
    #[serde(default)]
    pub versao: Option<String>,
    pub nome: String,
}

/// Instância que o launcher reporta (o que o amigo está jogando).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresencaInstancia {
    pub nome: String,
    /// URL https ou `data:image/png;base64,` (máx. 64 KB).
    #[serde(default)]
    pub icone: Option<String>,
    #[serde(default)]
    pub modpack: Option<PresencaModpack>,
    pub minecraft: String,
    #[serde(default)]
    pub loader: Option<String>,
}

/// Mundo aberto, enviado pelo mod. `tipo`: servidor ou singleplayer; `endereco` é host:porta.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresencaMundo {
    pub tipo: String,
    #[serde(default)]
    pub endereco: Option<String>,
    #[serde(default)]
    pub nome: Option<String>,
    #[serde(default)]
    pub icone: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Presenca {
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub jogando: bool,
    #[serde(default)]
    pub instancia: Option<PresencaInstancia>,
    #[serde(default)]
    pub mundo: Option<PresencaMundo>,
    #[serde(default)]
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Amigo {
    pub uuid: String,
    pub nome: String,
    #[serde(default)]
    pub online: bool,
    /// Ausente em API antiga: o amigo conta como offline.
    #[serde(default)]
    pub presenca: Option<Presenca>,
    pub status: Option<String>,
    pub instancia: Option<String>,
    pub servidor: Option<String>,
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pedido {
    pub uuid: String,
    pub nome: String,
    pub em: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListaAmigos {
    pub amigos: Vec<Amigo>,
    pub recebidos: Vec<Pedido>,
    pub enviados: Vec<Pedido>,
}

/// Convite para jogar junto (fase 6). `uuid`/`nome` são do outro jogador (quem convidou, nos
/// recebidos; o convidado, nos enviados). Estado: pendente, aceito, recusado ou expirado (5 min).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Convite {
    pub id: String,
    pub uuid: String,
    pub nome: String,
    pub servidor: String,
    pub instancia: Option<String>,
    pub estado: String,
    pub criado_em: String,
    pub expira_em: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListaConvites {
    pub recebidos: Vec<Convite>,
    pub enviados: Vec<Convite>,
}

/// Nick do Minecraft: 3 a 16 letras, números ou _.
pub fn nick_valido(n: &str) -> bool {
    (3..=16).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// UUID sem hífen, em minúsculas.
fn uuid_valido(u: &str) -> bool {
    u.len() == 32 && u.chars().all(|c| c.is_ascii_hexdigit())
}

fn checar_uuid(u: &str) -> Resultado<()> {
    if uuid_valido(u) { Ok(()) } else { Err(Erro::Api("Jogador inválido.".into())) }
}

pub async fn listar(api: &Api, contas: &Contas) -> Resultado<ListaAmigos> {
    api.chamar(contas, Method::GET, "/v1/amigos", None).await
}

pub async fn pedir(api: &Api, contas: &Contas, nome: &str) -> Resultado<()> {
    let nome = nome.trim();
    if !nick_valido(nome) {
        return Err(Erro::Api("Digite o nick do Minecraft do seu amigo (3 a 16 letras, números ou _).".into()));
    }
    api.chamar::<serde_json::Value>(contas, Method::POST, "/v1/amigos/pedidos", Some(serde_json::json!({ "nome": nome }))).await.map(|_| ())
}

pub async fn aceitar(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::POST, &format!("/v1/amigos/pedidos/{uuid}/aceitar"), None).await.map(|_| ())
}

pub async fn recusar(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::POST, &format!("/v1/amigos/pedidos/{uuid}/recusar"), None).await.map(|_| ())
}

pub async fn remover(api: &Api, contas: &Contas, uuid: &str) -> Resultado<()> {
    checar_uuid(uuid)?;
    api.chamar::<serde_json::Value>(contas, Method::DELETE, &format!("/v1/amigos/{uuid}"), None).await.map(|_| ())
}

pub async fn convites(api: &Api, contas: &Contas) -> Resultado<ListaConvites> {
    api.chamar(contas, Method::GET, "/v1/convites", None).await
}

/// Convida o amigo `uuid` para `servidor` (host[:porta]); `instancia` é a pasta da instância de quem convida.
pub async fn convidar(api: &Api, contas: &Contas, uuid: &str, servidor: &str, instancia: Option<&str>) -> Resultado<Convite> {
    checar_uuid(uuid)?;
    let corpo = serde_json::json!({ "para": uuid, "servidor": servidor, "instancia": instancia });
    api.chamar(contas, Method::POST, "/v1/convites", Some(corpo)).await
}

/// Aceita (devolve o convite, com o servidor) ou recusa (None).
pub async fn responder_convite(api: &Api, contas: &Contas, id: &str, aceitar: bool) -> Resultado<Option<Convite>> {
    checar_uuid(id)?;
    if aceitar {
        api.chamar(contas, Method::POST, &format!("/v1/convites/{id}/aceitar"), None).await.map(Some)
    } else {
        api.chamar::<serde_json::Value>(contas, Method::POST, &format!("/v1/convites/{id}/recusar"), None).await.map(|_| None)
    }
}

/// LGPD: tudo o que a nuvem guarda sobre a conta (jogador, amizades, pedidos, presença).
pub async fn meus_dados(api: &Api, contas: &Contas) -> Resultado<serde_json::Value> {
    api.chamar(contas, Method::GET, "/v1/eu/dados", None).await
}

/// LGPD: apaga a conta na nuvem, com amizades, pedidos e presença.
pub async fn apagar_meus_dados(api: &Api, contas: &Contas) -> Resultado<()> {
    api.chamar::<serde_json::Value>(contas, Method::DELETE, "/v1/eu", None).await.map(|_| ())
}

/// Ícone da presença: URL https ou data URL PNG de até 64 KB; senão, sem ícone.
pub fn icone_valido(i: Option<String>) -> Option<String> {
    i.filter(|s| s.len() <= 64 * 1024 && (s.starts_with("https://") || s.starts_with("data:image/png;base64,")))
}

/// Avisa a API do que o jogador está fazendo (vale 90 s; o launcher manda a cada 60 s). Corpo parcial:
/// com o jogo aberto vai a `instancia` e `jogando: true` (o `mundo` é do mod); ao fechar, `jogando: false`
/// com `instancia` e `mundo` nulos.
pub async fn presenca(api: &Api, contas: &Contas, status: &str, instancia: Option<&PresencaInstancia>, servidor: Option<&str>, mostrar_servidor: bool) -> Resultado<()> {
    let mut corpo = serde_json::json!({ "status": status, "servidor": servidor, "mostrarServidor": mostrar_servidor, "jogando": instancia.is_some() });
    corpo["instancia"] = serde_json::to_value(instancia).map_err(|e| Erro::Api(e.to_string()))?;
    if instancia.is_none() {
        corpo["mundo"] = serde_json::Value::Null;
    }
    api.chamar::<serde_json::Value>(contas, Method::PUT, "/v1/eu/presenca", Some(corpo)).await.map(|_| ())
}

/// Instância local candidata a "Entrar na sessão".
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Compativel {
    pub id: String,
    pub nome: String,
    pub versao: String,
    pub loader: String,
    /// Mesma versão do modpack do amigo (ou, sem modpack, mesma versão do Minecraft).
    pub mesma_versao: bool,
}

/// Instâncias locais que servem para entrar na sessão do amigo: mesmo modpack (fonte + id, mesma
/// versão primeiro) ou, sem modpack, mesma versão do Minecraft e loader.
pub fn compativeis(locais: &[crate::instancias::Instancia], alvo: &PresencaInstancia) -> Vec<Compativel> {
    let mut v: Vec<Compativel> = locais
        .iter()
        .filter_map(|i| {
            let mesma_versao = match &alvo.modpack {
                Some(m) => {
                    let l = i.modpack.as_ref()?;
                    let fonte = if l.projeto.is_some() { "modrinth" } else { "local" };
                    let id = l.projeto.as_deref().unwrap_or(&l.nome);
                    if fonte != m.fonte || !id.eq_ignore_ascii_case(&m.id) {
                        return None;
                    }
                    m.versao.as_deref().is_none_or(|v| v == l.versao)
                }
                None => {
                    if i.versao != alvo.minecraft || !alvo.loader.as_deref().unwrap_or("vanilla").eq_ignore_ascii_case(&i.loader) {
                        return None;
                    }
                    true
                }
            };
            Some(Compativel { id: i.id.clone(), nome: i.nome.clone(), versao: i.versao.clone(), loader: i.loader.clone(), mesma_versao })
        })
        .collect();
    v.sort_by_key(|c| !c.mesma_versao);
    v
}

/// Host sem a porta, para mostrar na tela (a porta nunca aparece).
pub fn so_host(endereco: &str) -> &str {
    match endereco.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.contains(':') => h,
        _ => endereco,
    }
}

pub async fn sair(api: &Api, contas: &Contas) -> Resultado<()> {
    api.chamar::<serde_json::Value>(contas, Method::DELETE, "/v1/eu/presenca", None).await.map(|_| ())
}

/// Ponte com o mod Ligeirinho (jogo aberto), pelo mesmo canal de arquivos do `estado.json` e do
/// `cosmeticos-sinal`, em `<instância>/ligeirinho/`:
/// - o launcher grava `amigos.json` (amigos, convites recebidos, avisos e pedido para conectar);
/// - o mod grava um arquivo por ação em `acoes/` (convidar, aceitar, recusar), que o launcher lê e apaga.
///
/// O mod não fala com a API de amigos: quem tem a conta e o "online" ligado é o launcher.
pub mod jogo {
    use std::path::Path;

    use serde::{Deserialize, Serialize};

    use super::{Amigo, Convite};

    /// Ações mais velhas que isso são descartadas (jogo fechou antes de o launcher ler).
    const VALIDADE_ACAO_MS: u128 = 120_000;
    /// Teto de ações lidas por volta (o mod não deveria mandar mais que uma ou duas).
    const MAX_ACOES: usize = 10;

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "camelCase")]
    pub struct Aviso {
        pub texto: String,
        /// ms; o mod mostra cada aviso uma vez só.
        pub em: i64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "camelCase")]
    pub struct Conectar {
        pub servidor: String,
        pub em: i64,
    }

    #[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "camelCase")]
    pub struct ParaMod {
        pub formato: u32,
        pub atualizado_em: i64,
        /// Mensagem para o jogador quando a lista não veio (sem conta, sem internet, API fora do ar).
        pub erro: Option<String>,
        pub amigos: Vec<Amigo>,
        pub convites: Vec<Convite>,
        pub aviso: Option<Aviso>,
        pub conectar: Option<Conectar>,
    }

    #[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
    #[serde(tag = "tipo", rename_all = "camelCase")]
    pub enum Acao {
        Convidar { uuid: String },
        Aceitar { id: String },
        Recusar { id: String },
    }

    /// Grava `ligeirinho/amigos.json` (atômico: .tmp e troca de nome).
    pub fn gravar(pasta_instancia: &Path, dados: &ParaMod) -> std::io::Result<()> {
        let pasta = pasta_instancia.join("ligeirinho");
        std::fs::create_dir_all(&pasta)?;
        let tmp = pasta.join("amigos.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(dados).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, pasta.join("amigos.json"))
    }

    /// Lê e apaga as ações que o mod deixou em `ligeirinho/acoes/`, da mais velha para a mais nova.
    pub fn tirar_acoes(pasta_instancia: &Path) -> Vec<Acao> {
        let Ok(dir) = std::fs::read_dir(pasta_instancia.join("ligeirinho").join("acoes")) else { return Vec::new() };
        let mut arquivos: Vec<_> = dir
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        arquivos.sort();
        let mut acoes = Vec::new();
        for p in arquivos {
            let recente = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_none_or(|d| d.as_millis() < VALIDADE_ACAO_MS);
            let lida = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Acao>(&b).ok());
            let _ = std::fs::remove_file(&p);
            if let (true, Some(a)) = (recente, lida)
                && acoes.len() < MAX_ACOES
            {
                acoes.push(a);
            }
        }
        acoes
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ponte_com_o_mod() {
        let d = tempfile::tempdir().unwrap();
        let acoes = d.path().join("ligeirinho").join("acoes");
        std::fs::create_dir_all(&acoes).unwrap();
        std::fs::write(acoes.join("1-a.json"), r#"{"tipo":"convidar","uuid":"0123456789abcdef0123456789abcdef"}"#).unwrap();
        std::fs::write(acoes.join("2-b.json"), r#"{"tipo":"aceitar","id":"ffffffffffffffffffffffffffffffff"}"#).unwrap();
        std::fs::write(acoes.join("3-c.json"), r#"{"tipo":"apagarTudo"}"#).unwrap();
        let lidas = jogo::tirar_acoes(d.path());
        assert_eq!(
            lidas,
            vec![
                jogo::Acao::Convidar { uuid: "0123456789abcdef0123456789abcdef".into() },
                jogo::Acao::Aceitar { id: "ffffffffffffffffffffffffffffffff".into() },
            ]
        );
        assert!(jogo::tirar_acoes(d.path()).is_empty(), "as ações somem depois de lidas");

        let dados = jogo::ParaMod { formato: 1, erro: Some("sem internet".into()), ..Default::default() };
        jogo::gravar(d.path(), &dados).unwrap();
        let lido: jogo::ParaMod = serde_json::from_slice(&std::fs::read(d.path().join("ligeirinho/amigos.json")).unwrap()).unwrap();
        assert_eq!(lido, dados);
    }

    #[test]
    fn host_sem_porta_e_icone() {
        assert_eq!(so_host("mush.com.br:25565"), "mush.com.br");
        assert_eq!(so_host("mush.com.br"), "mush.com.br");
        assert!(icone_valido(Some("http://x/a.png".into())).is_none());
        assert!(icone_valido(Some("https://x/a.png".into())).is_some());
        let amigo: Amigo = serde_json::from_str(r#"{"uuid":"a","nome":"b","status":null,"instancia":null,"servidor":null,"desde":null}"#).unwrap();
        assert!(amigo.presenca.is_none() && !amigo.online);
    }

    #[test]
    fn valida_nick_e_uuid() {
        assert!(nick_valido("Steve_PvP"));
        assert!(!nick_valido("ab"));
        assert!(!nick_valido("nome com espaço"));
        assert!(!nick_valido("../../x"));
        assert!(uuid_valido("0123456789abcdef0123456789abcdef"));
        assert!(!uuid_valido("../aceitar"));
    }
}
