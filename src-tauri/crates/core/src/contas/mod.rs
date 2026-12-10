//! Contas Microsoft: várias guardadas, uma ativa.
//!
//! Portado de `auth/mod.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel).

pub mod cofre;
pub mod microsoft;

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Notify};

use crate::paths::Pastas;
use crate::sessao::Sessao;
use crate::{Erro, Resultado};
pub use microsoft::CodigoDispositivo;
use microsoft::{SessaoMinecraft, TokensMs};

/// O token do Minecraft vale 24 h; renova com esta folga antes de vencer.
const FOLGA_USO: i64 = 10 * 60;
/// Ao abrir o jogo o token precisa valer pelo menos isto: o jogo fica com ele até fechar, e um
/// token vencido no meio da partida derruba a entrada em servidores ("Invalid session").
const FOLGA_JOGO: i64 = 12 * 60 * 60;

fn precisa_renovar(expira_em: DateTime<Utc>, agora: DateTime<Utc>, folga: i64) -> bool {
    expira_em - agora <= chrono::Duration::seconds(folga)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ContaGuardada {
    /// UUID do Minecraft sem hífens.
    id: String,
    nome: String,
    skin: Option<String>,
    xuid: String,
    /// Cifrados com [`cofre`].
    refresh_token: String,
    token: String,
    expira_em: DateTime<Utc>,
    adicionada_em: DateTime<Utc>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ArquivoContas {
    ativa: Option<String>,
    #[serde(default)]
    contas: Vec<ContaGuardada>,
}

/// O que o front vê: nada de tokens.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conta {
    pub id: String,
    pub nome: String,
    pub skin: Option<String>,
    pub ativa: bool,
    pub adicionada_em: DateTime<Utc>,
}

pub struct Contas {
    pastas: Pastas,
    http: reqwest::Client,
    trava_arquivo: Mutex<()>,
    /// No máximo um login por vez; `Notify` cancela.
    login: Mutex<Option<Arc<Notify>>>,
}

impl Contas {
    pub fn new(pastas: Pastas, http: reqwest::Client) -> Self {
        Self { pastas, http, trava_arquivo: Mutex::new(()), login: Mutex::new(None) }
    }

    /// Garante a chave do cofre (o chaveiro bloqueia, então roda fora do runtime).
    async fn cofre(&self) {
        if cofre::protecao().is_none() {
            let raiz = self.pastas.raiz.clone();
            let _ = tokio::task::spawn_blocking(move || cofre::iniciar(&raiz)).await;
        }
    }

    /// Onde a chave do cofre está guardada (`chaveiro`, `arquivo` ou `memoria`).
    pub async fn protecao(&self) -> &'static str {
        self.cofre().await;
        cofre::protecao().unwrap_or("memoria")
    }

    async fn ler(&self) -> Resultado<ArquivoContas> {
        let caminho = self.pastas.contas();
        match tokio::fs::read(&caminho).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                eprintln!("[contas] contas.json corrompido ({e}); as contas precisam entrar de novo");
                ArquivoContas::default()
            })),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ArquivoContas::default()),
            Err(e) => Err(Erro::io(caminho, e)),
        }
    }

    /// Grava num temporário e renomeia, para um travamento não deixar o arquivo pela metade.
    async fn gravar(&self, arquivo: &ArquivoContas) -> Resultado<()> {
        let caminho = self.pastas.contas();
        let temporario = caminho.with_extension("json.tmp");
        let json = serde_json::to_vec_pretty(arquivo).expect("contas serializam");
        tokio::fs::create_dir_all(&self.pastas.raiz).await.map_err(|e| Erro::io(&self.pastas.raiz, e))?;
        tokio::fs::write(&temporario, json).await.map_err(|e| Erro::io(&temporario, e))?;
        tokio::fs::rename(&temporario, &caminho).await.map_err(|e| Erro::io(&caminho, e))
    }

    pub async fn listar(&self) -> Resultado<Vec<Conta>> {
        let arquivo = self.ler().await?;
        Ok(arquivo
            .contas
            .iter()
            .map(|c| Conta {
                id: c.id.clone(),
                nome: c.nome.clone(),
                skin: c.skin.clone(),
                ativa: arquivo.ativa.as_deref() == Some(c.id.as_str()),
                adicionada_em: c.adicionada_em,
            })
            .collect())
    }

    pub async fn ativar(&self, id: &str) -> Resultado<()> {
        let _trava = self.trava_arquivo.lock().await;
        let mut arquivo = self.ler().await?;
        if !arquivo.contas.iter().any(|c| c.id == id) {
            return Err(Erro::login("Esta conta não existe mais."));
        }
        arquivo.ativa = Some(id.to_owned());
        self.gravar(&arquivo).await
    }

    pub async fn remover(&self, id: &str) -> Resultado<()> {
        let _trava = self.trava_arquivo.lock().await;
        let mut arquivo = self.ler().await?;
        arquivo.contas.retain(|c| c.id != id);
        if arquivo.ativa.as_deref() == Some(id) {
            arquivo.ativa = arquivo.contas.first().map(|c| c.id.clone());
        }
        self.gravar(&arquivo).await
    }

    /// Login pelo navegador (código + PKCE); a conta nova vira a ativa.
    pub async fn entrar_navegador(&self, abrir: &(dyn Fn(&str) + Sync)) -> Resultado<Conta> {
        self.cofre().await;
        let cancelar = self.comecar_login().await?;
        let resultado = tokio::select! {
            r = async {
                let tokens = microsoft::login_navegador(&self.http, abrir).await?;
                self.concluir_login(tokens).await
            } => r,
            () = cancelar.notified() => Err(Erro::Cancelado),
        };
        self.terminar_login().await;
        resultado
    }

    /// Login por código de dispositivo; `ao_receber` mostra o código para a pessoa.
    pub async fn entrar_codigo(&self, ao_receber: &(dyn Fn(&CodigoDispositivo) + Sync)) -> Resultado<Conta> {
        self.cofre().await;
        let cancelar = self.comecar_login().await?;
        let resultado = tokio::select! {
            r = async {
                let codigo = microsoft::codigo_iniciar(&self.http).await?;
                ao_receber(&codigo);
                let tokens = microsoft::codigo_aguardar(&self.http, &codigo).await?;
                self.concluir_login(tokens).await
            } => r,
            () = cancelar.notified() => Err(Erro::Cancelado),
        };
        self.terminar_login().await;
        resultado
    }

    pub async fn cancelar_login(&self) {
        if let Some(n) = self.login.lock().await.as_ref() {
            n.notify_one();
        }
    }

    async fn comecar_login(&self) -> Resultado<Arc<Notify>> {
        let mut vaga = self.login.lock().await;
        if vaga.is_some() {
            return Err(Erro::login("Já tem um login em andamento."));
        }
        let n = Arc::new(Notify::new());
        *vaga = Some(n.clone());
        Ok(n)
    }

    async fn terminar_login(&self) {
        *self.login.lock().await = None;
    }

    async fn concluir_login(&self, tokens: TokensMs) -> Resultado<Conta> {
        // O navegador está na frente; se a rede piscar, tenta mais um pouco antes de desistir.
        let sessao = microsoft::repetir_sem_rede(Duration::from_secs(60), Duration::from_secs(3), || {
            microsoft::login_minecraft(&self.http, &tokens.access_token)
        })
        .await?;
        let guardada = self.guardar(&tokens, &sessao, true).await?;
        Ok(Conta { id: guardada.id, nome: guardada.nome, skin: guardada.skin, ativa: true, adicionada_em: guardada.adicionada_em })
    }

    async fn guardar(&self, tokens: &TokensMs, sessao: &SessaoMinecraft, ativar: bool) -> Resultado<ContaGuardada> {
        let _trava = self.trava_arquivo.lock().await;
        let mut arquivo = self.ler().await?;
        let adicionada_em = arquivo.contas.iter().find(|c| c.id == sessao.uuid).map_or_else(Utc::now, |c| c.adicionada_em);
        let guardada = ContaGuardada {
            id: sessao.uuid.clone(),
            nome: sessao.nome.clone(),
            skin: sessao.skin.clone(),
            xuid: sessao.xuid.clone(),
            refresh_token: cofre::proteger(&tokens.refresh_token)?,
            token: cofre::proteger(&sessao.token)?,
            expira_em: sessao.expira_em,
            adicionada_em,
        };
        // Mantém a posição na lista quando a conta já existia.
        match arquivo.contas.iter_mut().find(|c| c.id == guardada.id) {
            Some(c) => *c = guardada.clone(),
            None => arquivo.contas.push(guardada.clone()),
        }
        if ativar || arquivo.ativa.is_none() {
            arquivo.ativa = Some(guardada.id.clone());
        }
        self.gravar(&arquivo).await?;
        Ok(guardada)
    }

    /// Sessão da conta ativa para abrir o jogo, com o token renovado se ele vencer em menos de
    /// 12 h. `Ok(None)` quando ninguém entrou.
    pub async fn sessao_para_jogar(&self) -> Resultado<Option<Sessao>> {
        let Some(id) = self.ler().await?.ativa else { return Ok(None) };
        self.sessao(&id, FOLGA_JOGO).await
    }

    async fn sessao(&self, id: &str, folga: i64) -> Resultado<Option<Sessao>> {
        self.cofre().await;
        let arquivo = self.ler().await?;
        let Some(conta) = arquivo.contas.iter().find(|c| c.id == id) else { return Ok(None) };
        let guardada = |offline: bool| -> Resultado<Option<Sessao>> {
            Ok(Some(Sessao {
                nome: conta.nome.clone(),
                uuid: conta.id.clone(),
                token: cofre::abrir(&conta.token)?,
                tipo: "msa".into(),
                xuid: Some(conta.xuid.clone()).filter(|x| !x.is_empty()),
                offline,
            }))
        };
        let agora = Utc::now();
        if !precisa_renovar(conta.expira_em, agora, folga) {
            return guardada(false);
        }

        let refresh = cofre::abrir(&conta.refresh_token)?;
        // A Microsoft troca o refresh token a cada uso: o novo precisa ser guardado.
        let renovado = async {
            let tokens = microsoft::renovar(&self.http, &refresh).await?;
            let sessao = microsoft::login_minecraft(&self.http, &tokens.access_token).await?;
            Ok::<_, Erro>((tokens, sessao))
        }
        .await;
        let (tokens, sessao) = match renovado {
            Ok(par) => par,
            // Offline permitido (decisão 0015): sem internet ou com o login fora do ar, abre com a
            // conta que já provou ter o jogo. O singleplayer funciona; servidores recusam sozinhos
            // se o token já venceu.
            Err(e) if microsoft::sem_servico(&e) => {
                eprintln!("[contas] não deu para renovar ({e}); usando o token guardado");
                return guardada(conta.expira_em <= agora);
            }
            // Ainda vale por mais de 10 min: abre com ele em vez de travar o jogo por um erro da Microsoft.
            Err(e) if !precisa_renovar(conta.expira_em, agora, FOLGA_USO) => {
                eprintln!("[contas] não renovou ({e}); o token atual ainda vale");
                return guardada(false);
            }
            Err(e) => return Err(e),
        };
        if sessao.uuid != conta.id {
            return Err(Erro::login("O login voltou com outra conta. Entre de novo."));
        }
        self.guardar(&tokens, &sessao, false).await?;
        Ok(Some(Sessao {
            nome: sessao.nome,
            uuid: sessao.uuid,
            token: sessao.token,
            tipo: "msa".into(),
            xuid: Some(sessao.xuid).filter(|x| !x.is_empty()),
            offline: false,
        }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn contas() -> (tempfile::TempDir, Contas) {
        cofre::chave_de_teste();
        let dir = tempfile::tempdir().unwrap();
        let c = Contas::new(Pastas::em(dir.path()), reqwest::Client::new());
        (dir, c)
    }

    fn sessao(uuid: &str, nome: &str, segundos: i64) -> SessaoMinecraft {
        SessaoMinecraft {
            token: format!("mc-token-{nome}"),
            expira_em: Utc::now() + chrono::Duration::seconds(segundos),
            uuid: uuid.into(),
            nome: nome.into(),
            skin: None,
            xuid: "1".into(),
        }
    }

    fn tokens(nome: &str) -> TokensMs {
        TokensMs { access_token: "ms".into(), refresh_token: format!("refresh-{nome}") }
    }

    #[test]
    fn jogo_recebe_token_que_dura() {
        let agora = Utc::now();
        let h = |n: i64| agora + chrono::Duration::hours(n);
        assert!(!precisa_renovar(h(1), agora, FOLGA_USO));
        assert!(precisa_renovar(agora + chrono::Duration::minutes(5), agora, FOLGA_USO));
        assert!(precisa_renovar(h(1), agora, FOLGA_JOGO));
        assert!(!precisa_renovar(h(20), agora, FOLGA_JOGO));
        assert!(precisa_renovar(h(-1), agora, FOLGA_JOGO));
    }

    #[tokio::test]
    async fn varias_contas_e_troca_da_ativa() {
        let (dir, c) = contas();
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        c.guardar(&tokens("Alex"), &sessao(&a, "Alex", 86_400), true).await.unwrap();
        c.guardar(&tokens("Steve"), &sessao(&b, "Steve", 86_400), true).await.unwrap();

        let lista = c.listar().await.unwrap();
        assert_eq!(lista.len(), 2);
        assert!(lista.iter().find(|x| x.nome == "Steve").unwrap().ativa);

        c.ativar(&a).await.unwrap();
        let s = c.sessao_para_jogar().await.unwrap().unwrap();
        assert_eq!((s.nome.as_str(), s.token.as_str(), s.tipo.as_str()), ("Alex", "mc-token-Alex", "msa"));

        // Entrar de novo com a mesma conta não duplica nem muda a ordem.
        c.guardar(&tokens("Alex"), &sessao(&a, "Alex2", 86_400), false).await.unwrap();
        let lista = c.listar().await.unwrap();
        assert_eq!((lista.len(), lista[0].nome.as_str()), (2, "Alex2"));

        // Remover a ativa passa a vez para outra.
        c.remover(&a).await.unwrap();
        let lista = c.listar().await.unwrap();
        assert!(lista.len() == 1 && lista[0].ativa);
        assert!(c.ativar("nao-existe").await.is_err());

        // Nenhum token em texto puro no disco.
        let bruto = std::fs::read_to_string(dir.path().join("contas.json")).unwrap();
        assert!(!bruto.contains("mc-token") && !bruto.contains("refresh-Steve"));
    }

    /// Decisão 0015: quem já entrou joga sem internet, com o token guardado.
    #[tokio::test]
    async fn sem_internet_joga_offline_com_a_conta_guardada() {
        // SAFETY: só este teste mexe nesta variável.
        unsafe { std::env::set_var("LIGEIRINHO_MSA_CLIENT_ID", "teste") };
        cofre::chave_de_teste();
        let dir = tempfile::tempdir().unwrap();
        // Proxy numa porta fechada: toda chamada falha por conexão, como sem internet.
        let http = reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap()).build().unwrap();
        let c = Contas::new(Pastas::em(dir.path()), http);
        c.guardar(&tokens("Steve"), &sessao("u1", "Steve", -3600), true).await.unwrap();
        let s = c.sessao_para_jogar().await.unwrap().expect("abre offline");
        assert_eq!(s.nome, "Steve");
        assert!(s.offline);

        // Token ainda bom por mais de 12 h: nem tenta renovar e não é offline.
        c.guardar(&tokens("Steve"), &sessao("u1", "Steve", 20 * 3600), true).await.unwrap();
        assert!(!c.sessao_para_jogar().await.unwrap().unwrap().offline);
    }

    #[test]
    fn servico_fora_conta_como_sem_servico() {
        assert!(microsoft::sem_servico(&Erro::ServicoFora("login.live.com".into())));
        assert!(!microsoft::sem_servico(&Erro::login("O login desta conta expirou. Entre de novo.")));
    }

    #[tokio::test]
    async fn sem_conta_sem_sessao() {
        let (_dir, c) = contas();
        assert!(c.sessao_para_jogar().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn um_login_por_vez_e_cancelar() {
        let (_dir, c) = contas();
        let primeiro = c.comecar_login().await.unwrap();
        assert!(c.comecar_login().await.is_err());
        c.cancelar_login().await;
        tokio::time::timeout(Duration::from_secs(1), primeiro.notified()).await.unwrap();
        c.terminar_login().await;
        assert!(c.comecar_login().await.is_ok());
    }
}
