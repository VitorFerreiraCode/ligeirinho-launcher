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
    /// Memória inicial (`-Xms`) de todas as instâncias. None = automática (512 MB, ou a máxima
    /// no perfil Máximo com RAM sobrando).
    pub memoria_min_mb: Option<u32>,
    /// Java próprio por versão do Java (8, 17, 21, 25…): caminho do executável. Sem a versão,
    /// o Ligeirinho baixa o certo sozinho.
    pub javas: std::collections::BTreeMap<u32, String>,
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
    /// API de teste de um PR (só para admin ou owner). None = a de sempre.
    pub servidor_teste: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            memoria_mb: None,
            memoria_min_mb: None,
            javas: Default::default(),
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

/// Tamanho máximo do texto dos argumentos extras.
pub const MAX_JVM_EXTRA: usize = 2000;

/// Argumentos extras válidos de um texto (os proibidos e o que não começa com `-` são ignorados).
pub fn filtrar_jvm(texto: &str) -> Vec<String> {
    texto.split_whitespace().filter(|a| a.starts_with('-') && !PROIBIDOS.iter().any(|p| a.starts_with(p))).map(str::to_string).collect()
}

fn eh_coletor(a: &str) -> bool {
    a.starts_with("-XX:+Use") && a.ends_with("GC")
}

/// Os das Configurações e depois os da instância. Se a instância escolhe o coletor, o das
/// Configurações sai: dois coletores juntos impedem o Java de abrir.
pub fn juntar_jvm(globais: Vec<String>, da_instancia: Vec<String>) -> Vec<String> {
    let instancia_tem_coletor = da_instancia.iter().any(|a| eh_coletor(a));
    globais.into_iter().filter(|a| !(instancia_tem_coletor && eh_coletor(a))).chain(da_instancia).collect()
}

/// Caminho de Java escolhido pelo jogador: sem espaços nas pontas, nem vazio nem enorme.
pub fn caminho_java_valido(c: &str) -> Option<String> {
    let c = c.trim();
    (!c.is_empty() && c.len() <= 1024 && !c.contains('\0')).then(|| c.to_string())
}

impl Config {
    /// Corrige valores fora do lugar (arquivo editado à mão).
    pub fn normalizar(mut self, memoria_total_mb: u64) -> Self {
        let teto = crate::desempenho::limite_manual_mb(memoria_total_mb) as u32;
        self.memoria_mb = self.memoria_mb.map(|m| m.clamp(1024, teto));
        self.memoria_min_mb = self.memoria_min_mb.map(|m| crate::desempenho::limitar_minima(m, memoria_total_mb));
        if let (Some(max), Some(min)) = (self.memoria_mb, self.memoria_min_mb) {
            self.memoria_min_mb = Some(min.min(max));
        }
        self.javas = std::mem::take(&mut self.javas)
            .into_iter()
            .filter(|(m, _)| (8..=99).contains(m))
            .filter_map(|(m, c)| caminho_java_valido(&c).map(|c| (m, c)))
            .collect();
        if crate::desempenho::Perfil::de_texto(&self.perfil).is_none() {
            self.perfil = "equilibrado".into();
        }
        self.largura = self.largura.clamp(640, 7680);
        self.altura = self.altura.clamp(480, 4320);
        if !matches!(self.ao_jogar.as_str(), "manter" | "minimizar" | "esconder") {
            self.ao_jogar = "esconder".into();
        }
        self.jvm_extra = self.jvm_extra.chars().take(MAX_JVM_EXTRA).collect();
        self
    }

    /// Argumentos extras válidos (os proibidos são ignorados).
    pub fn argumentos_jvm(&self) -> Vec<String> {
        filtrar_jvm(&self.jvm_extra)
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
    fn memoria_minima_e_javas() {
        let c = Config {
            memoria_mb: Some(4096),
            memoria_min_mb: Some(8192),
            javas: [(8, " /jdk8/bin/java ".to_string()), (17, "  ".to_string()), (3, "/x".to_string())].into(),
            ..Default::default()
        }
        .normalizar(16_384);
        // A mínima não passa da máxima; Java vazio ou de versão impossível sai.
        assert_eq!(c.memoria_min_mb, Some(4096));
        assert_eq!(c.javas, [(8, "/jdk8/bin/java".to_string())].into());
        let c = Config { memoria_min_mb: Some(10), ..Default::default() }.normalizar(16_384);
        assert_eq!(c.memoria_min_mb, Some(256));
        // Só a mínima (máxima automática): fica até o teto da barra.
        let c = Config { memoria_min_mb: Some(99_999), ..Default::default() }.normalizar(8192);
        assert_eq!(c.memoria_min_mb, Some(6144));
    }

    #[test]
    fn junta_argumentos_sem_dois_coletores() {
        let g = filtrar_jvm("-XX:+UseG1GC -Dglobal=1");
        assert_eq!(juntar_jvm(g.clone(), filtrar_jvm("-Dinst=1 -Xmx2G")), vec!["-XX:+UseG1GC", "-Dglobal=1", "-Dinst=1"]);
        assert_eq!(juntar_jvm(g, filtrar_jvm("-XX:+UseZGC")), vec!["-Dglobal=1", "-XX:+UseZGC"]);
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
