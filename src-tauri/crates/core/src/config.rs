//! Configurações gerais do launcher (`<dados>/config.json`). Valem para todas as instâncias.

use serde::{Deserialize, Serialize};

use crate::paths::Pastas;
use crate::Resultado;

pub const VERSAO_POLITICA_PRIVACIDADE: &str = "2026-12-14";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistroEscolhaPrivacidade {
    pub data: String,
    pub versao_politica: String,
    pub online: bool,
    pub mostrar_servidor: bool,
    pub relatorio_crash: bool,
}

impl RegistroEscolhaPrivacidade {
    pub fn agora(online: bool, mostrar_servidor: bool, relatorio_crash: bool) -> Self {
        Self {
            data: chrono::Utc::now().to_rfc3339(),
            versao_politica: VERSAO_POLITICA_PRIVACIDADE.into(),
            online,
            mostrar_servidor,
            relatorio_crash,
        }
    }
}

/// Conta do Discord vinculada ao launcher (fluxo em `discord.rs`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VinculoDiscord {
    pub id: String,
    pub usuario: String,
    pub nome_exibicao: String,
    pub avatar_url: Option<String>,
    pub vinculado_em: String,
    /// Segredo do vínculo (a API só guarda o hash), cifrado com o cofre das contas. Vínculos
    /// feitos antes da 1.0.3 não têm: a API não deixa o launcher apagá-los.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_vinculo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// None = automático (pelo perfil, pelos mods e pela RAM do PC).
    pub memoria_mb: Option<u32>,
    /// Perfil de desempenho: "leve", "equilibrado" ou "maximo" (`desempenho.rs`).
    pub perfil: String,
    pub largura: u32,
    pub altura: u32,
    pub tela_cheia: bool,
    /// Argumentos extras do Java, separados por espaço.
    pub jvm_extra: String,
    /// O que o launcher faz quando o jogo abre: "manter", "minimizar" ou "esconder" (volta quando o jogo fecha).
    pub ao_jogar: String,
    /// Backup automático dos mundos antes de abrir o jogo (no máximo um por dia por mundo).
    pub backup_automatico: bool,
    /// Discord Rich Presence ligado.
    pub discord: bool,
    /// Mostrar o servidor no Discord e para os amigos.
    pub mostrar_servidor: bool,
    /// Fechar a janela deixa o launcher na bandeja do sistema (Sair pelo menu da bandeja).
    pub bandeja: bool,
    /// Guia da primeira execução concluído ou pulado.
    pub guia_concluido: bool,
    /// Antigo: a placa agora é escolhida sozinha. Fica só para ler configs velhas sem erro.
    pub gpu_dedicada: bool,
    /// Antigo: o relatório de crash só vai com o clique do jogador. Fica só para ler configs velhas.
    pub relatorio_crash: bool,
    /// Amigos e presença na nuvem do Ligeirinho. Desliga sozinho ao apagar os dados da nuvem,
    /// para o launcher não recriar a conta na volta seguinte da presença.
    pub online: bool,
    /// Última vez que a pessoa alterou uma escolha de privacidade.
    pub escolha_privacidade: Option<RegistroEscolhaPrivacidade>,
    /// Conta do Discord vinculada (None = sem vínculo).
    pub discord_vinculo: Option<VinculoDiscord>,
    /// Já perguntamos se a pessoa quer vincular o Discord (o convite único para quem já usava o app).
    pub discord_perguntado: bool,
    /// API de teste de um PR (só para tester ou maior). None = a de sempre.
    pub servidor_teste: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            memoria_mb: None,
            perfil: "equilibrado".into(),
            largura: 1280,
            altura: 720,
            tela_cheia: false,
            jvm_extra: String::new(),
            // Esconder libera a memória da tela enquanto se joga (a janela volta quando o jogo fecha).
            ao_jogar: "esconder".into(),
            backup_automatico: true,
            discord: true,
            mostrar_servidor: false,
            bandeja: true,
            guia_concluido: false,
            gpu_dedicada: true,
            relatorio_crash: false,
            online: false,
            escolha_privacidade: None,
            discord_vinculo: None,
            discord_perguntado: false,
            servidor_teste: None,
        }
    }
}

/// Argumentos que o launcher já controla ou que abrem brecha: ficam de fora.
const PROIBIDOS: [&str; 6] = ["-Xmx", "-Xms", "-Djava.library.path", "-cp", "-classpath", "-javaagent"];

impl Config {
    /// Corrige valores fora do lugar (arquivo editado à mão).
    pub fn normalizar(mut self, memoria_total_mb: u64) -> Self {
        let teto = crate::desempenho::limite_manual_mb(memoria_total_mb) as u32;
        self.memoria_mb = self.memoria_mb.map(|m| m.clamp(1024, teto));
        if crate::desempenho::Perfil::de_texto(&self.perfil).is_none() {
            self.perfil = "equilibrado".into();
        }
        self.largura = self.largura.clamp(640, 7680);
        self.altura = self.altura.clamp(480, 4320);
        if !matches!(self.ao_jogar.as_str(), "manter" | "minimizar" | "esconder") {
            self.ao_jogar = "esconder".into();
        }
        self.jvm_extra = self.jvm_extra.chars().take(2000).collect();
        self
    }

    /// Argumentos extras válidos (os proibidos são ignorados).
    pub fn argumentos_jvm(&self) -> Vec<String> {
        self.jvm_extra
            .split_whitespace()
            .filter(|a| a.starts_with('-') && !PROIBIDOS.iter().any(|p| a.starts_with(p)))
            .map(str::to_string)
            .collect()
    }
}

fn caminho(pastas: &Pastas) -> std::path::PathBuf {
    pastas.raiz.join("config.json")
}

pub fn ler(pastas: &Pastas, memoria_total_mb: u64) -> Config {
    crate::arquivos::ler_json_ou_padrao::<Config>(&caminho(pastas)).normalizar(memoria_total_mb)
}

pub fn gravar(pastas: &Pastas, c: &Config) -> Resultado<()> {
    crate::arquivos::gravar_json(&caminho(pastas), c)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza_e_filtra() {
        let c = Config {
            memoria_mb: Some(999_999),
            largura: 10,
            altura: 10,
            ao_jogar: "explodir".into(),
            perfil: "turbo".into(),
            jvm_extra: "-XX:+UseG1GC -Xmx64G -javaagent:x.jar lixo -Dfoo=1".into(),
            ..Default::default()
        }
        .normalizar(8192);
        assert_eq!(c.memoria_mb, Some(6144));
        assert_eq!(c.perfil, "equilibrado");
        assert_eq!((c.largura, c.altura), (640, 480));
        assert_eq!(c.ao_jogar, "esconder");
        assert_eq!(c.argumentos_jvm(), vec!["-XX:+UseG1GC", "-Dfoo=1"]);
    }

    #[test]
    fn grava_e_le() {
        let (_d, p) = Pastas::temporarias();
        assert_eq!(ler(&p, 8192), Config::default());
        let c = Config { memoria_mb: Some(4096), tela_cheia: true, ..Default::default() };
        gravar(&p, &c).unwrap();
        assert_eq!(ler(&p, 8192), c);
    }
}
