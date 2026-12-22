// "Jogar junto" (Amigos): salas LAN P2P. A lógica fica em `ligeirinho_core::salas`; aqui ficam os
// comandos da tela e a sala aberta agora (uma por vez). Nada roda sem sala.

use std::sync::Arc;

use ligeirinho_core::contas::Contas;
use ligeirinho_core::salas::{self, sessao, Api, EstadoSala, ResumoSala, Sala};
use ligeirinho_core::{amigos, instancias, net};
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio::sync::Mutex;

use super::{comecar, instancia_para_amigos, online_ligado, pastas, ApiAmigos, ClientMod, Jogo, Texto};

/// A sala aberta (anfitrião) ou em que o jogador entrou (convidado).
#[derive(Default)]
pub(crate) struct SalaAtual(Mutex<Option<Sala>>);

impl SalaAtual {
    /// Fecha a sala ao sair do launcher (avisa a API).
    pub(crate) async fn fechar(&self) {
        if let Some(s) = self.0.lock().await.take() {
            s.sair().await;
        }
    }
}

fn api(cosmeticos: &Arc<ApiAmigos>, contas: &Arc<Contas>) -> Api {
    let (c, k) = (cosmeticos.clone(), contas.clone());
    Api {
        base: c.0.base().to_string(),
        token: Arc::new(move |forcar| {
            let (c, k) = (c.clone(), k.clone());
            Box::pin(async move { c.0.token(&k, forcar).await })
        }),
    }
}

#[tauri::command]
pub(crate) async fn sala_estado(sala: State<'_, Arc<SalaAtual>>) -> Result<Option<EstadoSala>, String> {
    Ok(sala.0.lock().await.as_ref().map(Sala::estado))
}

/// Abre uma sala com a instância `instancia_id`. `porta`: mundo num servidor local (sem detecção).
#[tauri::command]
pub(crate) async fn sala_abrir(
    sala: State<'_, Arc<SalaAtual>>,
    contas: State<'_, Arc<Contas>>,
    cosmeticos: State<'_, Arc<ApiAmigos>>,
    instancia_id: String,
    porta: Option<u16>,
) -> Result<EstadoSala, String> {
    online_ligado()?;
    let inst = instancia_para_amigos(&pastas()?, &instancia_id).ok_or("Escolha uma instância para a sala.")?;
    let mut atual = sala.0.lock().await;
    if let Some(s) = atual.take() {
        s.sair().await;
    }
    let nova = sessao::abrir(api(&cosmeticos, &contas), inst, porta).await.texto()?;
    let e = nova.estado();
    *atual = Some(nova);
    Ok(e)
}

/// Sala vista pelo código, com as instâncias daqui que servem para entrar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OlharSala {
    sala: ResumoSala,
    instancias: Vec<amigos::Compativel>,
    /// Projeto do Modrinth para instalar quando não há instância compatível.
    instalar: Option<String>,
}

fn compativeis(sala: &ResumoSala) -> Result<(Vec<amigos::Compativel>, Option<String>), String> {
    let locais = instancias::listar(&pastas()?);
    let lista = amigos::compativeis(&locais, &sala.instancia);
    let instalar = sala.instancia.modpack.as_ref().filter(|m| m.fonte == "modrinth").map(|m| m.id.clone());
    Ok((lista, instalar))
}

#[tauri::command]
pub(crate) async fn sala_olhar(contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<ApiAmigos>>, codigo: String) -> Result<OlharSala, String> {
    online_ligado()?;
    let sala = sessao::olhar(&net::cliente(), &api(&cosmeticos, &contas), &codigo).await.texto()?;
    let (instancias, instalar) = compativeis(&sala)?;
    Ok(OlharSala { sala, instancias, instalar })
}

#[tauri::command]
pub(crate) async fn sala_entrar(sala: State<'_, Arc<SalaAtual>>, contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<ApiAmigos>>, codigo: String) -> Result<EstadoSala, String> {
    online_ligado()?;
    let mut atual = sala.0.lock().await;
    if let Some(s) = atual.take() {
        s.sair().await;
    }
    let nova = sessao::entrar(api(&cosmeticos, &contas), &codigo).await.texto()?;
    let e = nova.estado();
    *atual = Some(nova);
    Ok(e)
}

#[tauri::command]
pub(crate) async fn sala_sair(sala: State<'_, Arc<SalaAtual>>) -> Result<(), String> {
    sala.fechar().await;
    Ok(())
}

/// Anfitrião: porta do mundo à mão (servidor dedicado neste computador); `null` volta à detecção.
#[tauri::command]
pub(crate) async fn sala_porta(sala: State<'_, Arc<SalaAtual>>, porta: Option<u16>) -> Result<(), String> {
    if let Some(s) = sala.0.lock().await.as_ref() {
        s.definir_porta(porta);
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn sala_expulsar(sala: State<'_, Arc<SalaAtual>>, slot: u8) -> Result<(), String> {
    if let Some(s) = sala.0.lock().await.as_ref() {
        s.expulsar(slot);
    }
    Ok(())
}

/// Convidado: abre a instância já entrando na sala (pelo endereço local do túnel).
#[tauri::command]
pub(crate) async fn sala_jogar(
    app: AppHandle,
    sala: State<'_, Arc<SalaAtual>>,
    jogo: State<'_, Arc<Jogo>>,
    contas: State<'_, Arc<Contas>>,
    client: State<'_, Arc<ClientMod>>,
    instancia_id: String,
) -> Result<(), String> {
    let endereco = sala
        .0
        .lock()
        .await
        .as_ref()
        .map(Sala::estado)
        .and_then(|e| e.endereco)
        .ok_or("Espere conectar ao anfitrião para abrir o jogo.")?;
    // Direto no `comecar`: o endereço do túnel muda a cada sala e não vira "último servidor".
    comecar(app, jogo.inner().clone(), contas.inner().clone(), client.inner().clone(), &instancia_id, Some(endereco))
}

/// Anfitrião: chama um amigo pelo sistema de convites (o "servidor" do convite leva o código).
#[tauri::command]
pub(crate) async fn sala_convidar(sala: State<'_, Arc<SalaAtual>>, contas: State<'_, Arc<Contas>>, cosmeticos: State<'_, Arc<ApiAmigos>>, uuid: String) -> Result<amigos::Convite, String> {
    online_ligado()?;
    let codigo = match sala.0.lock().await.as_ref().map(Sala::estado) {
        Some(e) if e.anfitriao && !e.codigo.is_empty() => e.codigo,
        _ => return Err("Abra uma sala para convidar.".into()),
    };
    amigos::convidar(&cosmeticos.0, &contas, &uuid, &salas::servidor_do_convite(&codigo), None).await.texto()
}
