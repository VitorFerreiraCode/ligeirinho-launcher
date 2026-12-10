//! Backup dos mundos de cada instância (`saves/`), em zip, fora da pasta da instância.
//!
//! ```text
//! <dados>/backups/<instância>/<mundo>/<AAAAMMDD-HHMMSS>-<motivo>.zip
//! ```
//!
//! - **Automático:** antes de abrir o jogo, no máximo um por dia por mundo, e só se o mundo mudou
//!   desde o último backup (é no JOGAR que o client e os mods se atualizam). Ficam os 10 últimos.
//! - **Manual:** pelo botão; nunca é apagado sozinho.
//! - **Restaurar:** antes, guarda o mundo atual num backup "antes-de-restaurar".

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use serde::Serialize;

use crate::paths::Pastas;
use crate::{Erro, Resultado};

/// Backups automáticos guardados por mundo.
pub const AUTOMATICOS_POR_MUNDO: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Manual,
    Automatico,
    AntesDeRestaurar,
}

impl Motivo {
    fn chave(self) -> &'static str {
        match self {
            Motivo::Manual => "manual",
            Motivo::Automatico => "automatico",
            Motivo::AntesDeRestaurar => "antes-de-restaurar",
        }
    }
    fn de(chave: &str) -> Option<Self> {
        match chave {
            "manual" => Some(Motivo::Manual),
            "automatico" => Some(Motivo::Automatico),
            "antes-de-restaurar" => Some(Motivo::AntesDeRestaurar),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mundo {
    /// Nome da pasta em `saves/` (é o id do mundo).
    pub pasta: String,
    /// Nome que o jogador deu (o `LevelName` do level.dat); a pasta quando não dá para ler.
    pub nome: String,
    /// Foto do mundo (`icon.png`, que o jogo grava ao sair) como `data:image/png;base64,...`.
    pub icone: Option<String>,
    /// Id da instância dona do mundo.
    pub instancia: String,
    pub tamanho: u64,
    pub modificado: Option<DateTime<Utc>>,
    pub backups: usize,
    pub ultimo_backup: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub arquivo: String,
    pub data: DateTime<Utc>,
    pub motivo: &'static str,
    pub tamanho: u64,
}

fn saves(pastas: &Pastas, instancia: &str) -> PathBuf {
    pastas.instancia(instancia).join("saves")
}

fn pasta_backups(pastas: &Pastas, instancia: &str, mundo: &str) -> PathBuf {
    pastas.raiz.join("backups").join(instancia).join(mundo)
}

/// Nome de pasta seguro (sem caminho, sem pasta oculta).
fn nome_valido(nome: &str) -> bool {
    !nome.is_empty() && !nome.starts_with('.') && !nome.contains(['/', '\\']) && nome != ".."
}

fn validar(instancia: &str, mundo: &str) -> Resultado<()> {
    if nome_valido(instancia) && nome_valido(mundo) {
        Ok(())
    } else {
        Err(Erro::Validacao("Nome de mundo inválido.".into()))
    }
}

/// Tamanho e última modificação de uma pasta (recursivo).
fn medir(pasta: &Path) -> (u64, Option<SystemTime>) {
    let mut tamanho = 0;
    let mut ultima: Option<SystemTime> = None;
    let mut pilha = vec![pasta.to_path_buf()];
    while let Some(p) = pilha.pop() {
        let Ok(itens) = std::fs::read_dir(&p) else { continue };
        for e in itens.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                pilha.push(e.path());
            } else {
                tamanho += meta.len();
                if let Ok(m) = meta.modified() {
                    ultima = Some(ultima.map_or(m, |u| u.max(m)));
                }
            }
        }
    }
    (tamanho, ultima)
}

fn ler_nome(arquivo: &str) -> Option<(DateTime<Utc>, Motivo)> {
    let base = arquivo.strip_suffix(".zip")?;
    let (data, motivo) = base.split_at_checked(15)?;
    let motivo = Motivo::de(motivo.strip_prefix('-')?)?;
    let local = NaiveDateTime::parse_from_str(data, "%Y%m%d-%H%M%S").ok()?;
    let data = Local.from_local_datetime(&local).earliest()?.with_timezone(&Utc);
    Some((data, motivo))
}

pub fn listar_backups(pastas: &Pastas, instancia: &str, mundo: &str) -> Resultado<Vec<Backup>> {
    validar(instancia, mundo)?;
    let Ok(itens) = std::fs::read_dir(pasta_backups(pastas, instancia, mundo)) else { return Ok(Vec::new()) };
    let mut lista: Vec<Backup> = itens
        .flatten()
        .filter_map(|e| {
            let arquivo = e.file_name().to_string_lossy().to_string();
            let (data, motivo) = ler_nome(&arquivo)?;
            let tamanho = e.metadata().ok()?.len();
            Some(Backup { arquivo, data, motivo: motivo.chave(), tamanho })
        })
        .collect();
    lista.sort_by(|a, b| b.data.cmp(&a.data).then(b.arquivo.cmp(&a.arquivo)));
    Ok(lista)
}

pub fn listar_mundos(pastas: &Pastas, instancia: &str) -> Resultado<Vec<Mundo>> {
    if !nome_valido(instancia) {
        return Err(Erro::Validacao("Instância inválida.".into()));
    }
    let Ok(itens) = std::fs::read_dir(saves(pastas, instancia)) else { return Ok(Vec::new()) };
    let mut mundos = Vec::new();
    for e in itens.flatten() {
        let pasta = e.file_name().to_string_lossy().to_string();
        if !nome_valido(&pasta) || !e.path().join("level.dat").is_file() {
            continue;
        }
        let (tamanho, modificado) = medir(&e.path());
        let backups = listar_backups(pastas, instancia, &pasta)?;
        mundos.push(Mundo {
            ultimo_backup: backups.first().map(|b| b.data),
            backups: backups.len(),
            nome: nome_do_mundo(&e.path()).unwrap_or_else(|| pasta.clone()),
            icone: foto_do_mundo(&e.path()),
            instancia: instancia.to_string(),
            pasta,
            tamanho,
            modificado: modificado.map(DateTime::<Utc>::from),
        });
    }
    mundos.sort_by(|a, b| b.modificado.cmp(&a.modificado));
    Ok(mundos)
}

/// Mundos de várias instâncias juntos, o jogado por último primeiro.
pub fn listar_mundos_de(pastas: &Pastas, instancias: &[String]) -> Vec<Mundo> {
    let mut todos: Vec<Mundo> = instancias.iter().filter_map(|i| listar_mundos(pastas, i).ok()).flatten().collect();
    todos.sort_by(|a, b| b.modificado.cmp(&a.modificado));
    todos
}

/// `LevelName` do level.dat (NBT comprimido com gzip): procura a tag de texto pelo nome,
/// sem ler o NBT inteiro. Mundos de 1.8 a 26.x guardam igual.
fn nome_do_mundo(pasta: &Path) -> Option<String> {
    let f = std::fs::File::open(pasta.join("level.dat")).ok()?;
    let mut dados = Vec::new();
    flate2::read::GzDecoder::new(f).take(4 * 1024 * 1024).read_to_end(&mut dados).ok()?;
    nome_no_nbt(&dados)
}

fn nome_no_nbt(dados: &[u8]) -> Option<String> {
    // TAG_String (8) + tamanho do nome (u16 BE) + "LevelName" + tamanho do valor (u16 BE) + valor em UTF-8.
    let agulha = [&[8u8, 0, 9][..], b"LevelName"].concat();
    let i = dados.windows(agulha.len()).position(|j| j == agulha)? + agulha.len();
    let n = u16::from_be_bytes([*dados.get(i)?, *dados.get(i + 1)?]) as usize;
    let nome = String::from_utf8_lossy(dados.get(i + 2..i + 2 + n)?).trim().to_string();
    (!nome.is_empty()).then_some(nome)
}

/// `icon.png` do mundo, só se for um PNG pequeno (o do jogo tem 64×64).
fn foto_do_mundo(pasta: &Path) -> Option<String> {
    use base64::Engine;
    let b = std::fs::read(pasta.join("icon.png")).ok()?;
    (b.len() <= 256 * 1024 && b.starts_with(b"\x89PNG")).then(|| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

/// Compacta a pasta do mundo (sem o `session.lock`, que o jogo segura aberto).
fn compactar(origem: &Path, destino: &Path) -> Resultado<()> {
    let temp = destino.with_extension("zip.tmp");
    let f = std::fs::File::create(&temp).map_err(|e| Erro::io(&temp, e))?;
    let mut zip = zip::ZipWriter::new(f);
    let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut pilha = vec![origem.to_path_buf()];
    let mut buf = Vec::new();
    while let Some(p) = pilha.pop() {
        let itens = std::fs::read_dir(&p).map_err(|e| Erro::io(&p, e))?;
        for e in itens.flatten() {
            let caminho = e.path();
            let rel = caminho.strip_prefix(origem).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            if caminho.is_dir() {
                zip.add_directory(format!("{rel}/"), opcoes).map_err(|e| Erro::Validacao(e.to_string()))?;
                pilha.push(caminho);
            } else if rel != "session.lock" {
                buf.clear();
                std::fs::File::open(&caminho).and_then(|mut f| f.read_to_end(&mut buf)).map_err(|e| Erro::io(&caminho, e))?;
                zip.start_file(rel, opcoes).map_err(|e| Erro::Validacao(e.to_string()))?;
                zip.write_all(&buf).map_err(|e| Erro::io(&temp, e))?;
            }
        }
    }
    zip.finish().map_err(|e| Erro::Validacao(e.to_string()))?;
    std::fs::rename(&temp, destino).map_err(|e| Erro::io(destino, e))
}

pub fn criar(pastas: &Pastas, instancia: &str, mundo: &str, motivo: Motivo) -> Resultado<Backup> {
    validar(instancia, mundo)?;
    let origem = saves(pastas, instancia).join(mundo);
    if !origem.join("level.dat").is_file() {
        return Err(Erro::Validacao("Esse mundo não existe mais.".into()));
    }
    let pasta = pasta_backups(pastas, instancia, mundo);
    std::fs::create_dir_all(&pasta).map_err(|e| Erro::io(&pasta, e))?;
    let mut agora = Local::now();
    let mut arquivo = format!("{}-{}.zip", agora.format("%Y%m%d-%H%M%S"), motivo.chave());
    // Dois backups no mesmo segundo: anda um segundo.
    while pasta.join(&arquivo).exists() {
        agora += chrono::Duration::seconds(1);
        arquivo = format!("{}-{}.zip", agora.format("%Y%m%d-%H%M%S"), motivo.chave());
    }
    let destino = pasta.join(&arquivo);
    compactar(&origem, &destino)?;
    if motivo == Motivo::Automatico {
        limpar_automaticos(pastas, instancia, mundo);
    }
    let tamanho = std::fs::metadata(&destino).map(|m| m.len()).unwrap_or(0);
    Ok(Backup { arquivo, data: agora.with_timezone(&Utc), motivo: motivo.chave(), tamanho })
}

fn limpar_automaticos(pastas: &Pastas, instancia: &str, mundo: &str) {
    let Ok(lista) = listar_backups(pastas, instancia, mundo) else { return };
    let pasta = pasta_backups(pastas, instancia, mundo);
    for b in lista.iter().filter(|b| b.motivo == Motivo::Automatico.chave()).skip(AUTOMATICOS_POR_MUNDO) {
        let _ = std::fs::remove_file(pasta.join(&b.arquivo));
    }
}

/// Backup automático de todos os mundos que mudaram desde o último backup e que não têm
/// backup automático nas últimas 24 h. Devolve quantos foram feitos.
pub fn automatico(pastas: &Pastas, instancia: &str) -> Resultado<usize> {
    let mut feitos = 0;
    let dia = chrono::Duration::hours(24);
    for m in listar_mundos(pastas, instancia)? {
        let backups = listar_backups(pastas, instancia, &m.pasta)?;
        let ultimo_auto = backups.iter().find(|b| b.motivo == Motivo::Automatico.chave()).map(|b| b.data);
        let mudou = match (m.modificado, m.ultimo_backup) {
            (Some(mod_), Some(bkp)) => mod_ > bkp,
            (_, None) => true,
            (None, Some(_)) => false,
        };
        let recente = ultimo_auto.is_some_and(|d| Utc::now() - d < dia);
        if mudou && !recente {
            criar(pastas, instancia, &m.pasta, Motivo::Automatico)?;
            feitos += 1;
        }
    }
    Ok(feitos)
}

/// Caminho dentro do zip, sem sair da pasta de destino.
fn caminho_seguro(nome: &str) -> Option<PathBuf> {
    let p = Path::new(nome);
    if p.components().all(|c| matches!(c, Component::Normal(_))) { Some(p.to_path_buf()) } else { None }
}

fn extrair(zip_path: &Path, destino: &Path) -> Resultado<()> {
    let f = std::fs::File::open(zip_path).map_err(|e| Erro::io(zip_path, e))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| Erro::Validacao(format!("Backup corrompido: {e}")))?;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i).map_err(|e| Erro::Validacao(format!("Backup corrompido: {e}")))?;
        let Some(rel) = caminho_seguro(item.name().trim_end_matches('/')) else {
            return Err(Erro::Validacao("Backup com caminho inválido.".into()));
        };
        let alvo = destino.join(rel);
        if item.is_dir() {
            std::fs::create_dir_all(&alvo).map_err(|e| Erro::io(&alvo, e))?;
        } else {
            if let Some(p) = alvo.parent() {
                std::fs::create_dir_all(p).map_err(|e| Erro::io(p, e))?;
            }
            let mut out = std::fs::File::create(&alvo).map_err(|e| Erro::io(&alvo, e))?;
            std::io::copy(&mut item, &mut out).map_err(|e| Erro::io(&alvo, e))?;
        }
    }
    Ok(())
}

/// Volta o mundo para o backup. O mundo atual vira um backup "antes-de-restaurar".
/// Também serve para recuperar um mundo apagado (a pasta não precisa existir).
pub fn restaurar(pastas: &Pastas, instancia: &str, mundo: &str, arquivo: &str) -> Resultado<()> {
    validar(instancia, mundo)?;
    if !nome_valido(arquivo) || ler_nome(arquivo).is_none() {
        return Err(Erro::Validacao("Backup inválido.".into()));
    }
    let zip_path = pasta_backups(pastas, instancia, mundo).join(arquivo);
    if !zip_path.is_file() {
        return Err(Erro::Validacao("Esse backup não existe mais.".into()));
    }
    let raiz = saves(pastas, instancia);
    std::fs::create_dir_all(&raiz).map_err(|e| Erro::io(&raiz, e))?;
    let atual = raiz.join(mundo);
    // Extrai ao lado e só troca no fim: se algo falhar, o mundo atual fica como estava.
    let novo = raiz.join(format!(".{mundo}.restaurando"));
    let _ = std::fs::remove_dir_all(&novo);
    if let Err(e) = extrair(&zip_path, &novo) {
        let _ = std::fs::remove_dir_all(&novo);
        return Err(e);
    }
    if atual.join("level.dat").is_file() {
        criar(pastas, instancia, mundo, Motivo::AntesDeRestaurar)?;
    }
    let velho = raiz.join(format!(".{mundo}.antigo"));
    let _ = std::fs::remove_dir_all(&velho);
    if atual.exists() {
        std::fs::rename(&atual, &velho).map_err(|e| Erro::io(&atual, e))?;
    }
    std::fs::rename(&novo, &atual).map_err(|e| Erro::io(&atual, e))?;
    let _ = std::fs::remove_dir_all(&velho);
    Ok(())
}

pub fn apagar(pastas: &Pastas, instancia: &str, mundo: &str, arquivo: &str) -> Resultado<()> {
    validar(instancia, mundo)?;
    if !nome_valido(arquivo) || ler_nome(arquivo).is_none() {
        return Err(Erro::Validacao("Backup inválido.".into()));
    }
    let p = pasta_backups(pastas, instancia, mundo).join(arquivo);
    std::fs::remove_file(&p).map_err(|e| Erro::io(&p, e))
}

/// Pasta dos backups de uma instância (para abrir no gerenciador de arquivos).
pub fn pasta(pastas: &Pastas, instancia: &str) -> PathBuf {
    pastas.raiz.join("backups").join(instancia)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_nome_do_mundo_no_level_dat() {
        let mut nbt = vec![10u8, 0, 0, 10, 0, 4];
        nbt.extend(b"Data");
        nbt.extend([8, 0, 9]);
        nbt.extend(b"LevelName");
        let nome = "Mundo do Vitor çé";
        nbt.extend((nome.len() as u16).to_be_bytes());
        nbt.extend(nome.as_bytes());
        assert_eq!(nome_no_nbt(&nbt).as_deref(), Some(nome));
        assert_eq!(nome_no_nbt(b"sem nada"), None);
        // level.dat de verdade é gzip
        let d = tempfile::tempdir().unwrap();
        let mut gz = flate2::write::GzEncoder::new(std::fs::File::create(d.path().join("level.dat")).unwrap(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &nbt).unwrap();
        gz.finish().unwrap();
        assert_eq!(nome_do_mundo(d.path()).as_deref(), Some(nome));
    }

    fn mundo_teste(pastas: &Pastas, nome: &str, conteudo: &[u8]) {
        let m = saves(pastas, "inst").join(nome);
        std::fs::create_dir_all(m.join("region")).unwrap();
        std::fs::write(m.join("level.dat"), conteudo).unwrap();
        std::fs::write(m.join("region/r.0.0.mca"), b"regiao").unwrap();
        std::fs::write(m.join("session.lock"), b"lock").unwrap();
    }

    #[test]
    fn cria_lista_e_restaura() {
        let d = tempfile::tempdir().unwrap();
        let p = Pastas::em(d.path());
        mundo_teste(&p, "Meu Mundo", b"v1");
        let b = criar(&p, "inst", "Meu Mundo", Motivo::Manual).unwrap();
        assert_eq!(b.motivo, "manual");
        let mundos = listar_mundos(&p, "inst").unwrap();
        assert_eq!(mundos.len(), 1);
        assert_eq!(mundos[0].backups, 1);

        // Estraga o mundo e restaura.
        std::fs::write(saves(&p, "inst").join("Meu Mundo/level.dat"), b"estragado").unwrap();
        restaurar(&p, "inst", "Meu Mundo", &b.arquivo).unwrap();
        let m = saves(&p, "inst").join("Meu Mundo");
        assert_eq!(std::fs::read(m.join("level.dat")).unwrap(), b"v1");
        assert_eq!(std::fs::read(m.join("region/r.0.0.mca")).unwrap(), b"regiao");
        assert!(!m.join("session.lock").exists());
        // O estragado virou um backup "antes-de-restaurar".
        let lista = listar_backups(&p, "inst", "Meu Mundo").unwrap();
        assert!(lista.iter().any(|b| b.motivo == "antes-de-restaurar"));
    }

    #[test]
    fn recupera_mundo_apagado() {
        let d = tempfile::tempdir().unwrap();
        let p = Pastas::em(d.path());
        mundo_teste(&p, "Sumiu", b"v1");
        let b = criar(&p, "inst", "Sumiu", Motivo::Manual).unwrap();
        std::fs::remove_dir_all(saves(&p, "inst").join("Sumiu")).unwrap();
        restaurar(&p, "inst", "Sumiu", &b.arquivo).unwrap();
        assert!(saves(&p, "inst").join("Sumiu/level.dat").is_file());
    }

    #[test]
    fn automatico_so_quando_muda_e_uma_vez_por_dia() {
        let d = tempfile::tempdir().unwrap();
        let p = Pastas::em(d.path());
        mundo_teste(&p, "A", b"v1");
        assert_eq!(automatico(&p, "inst").unwrap(), 1);
        // Mesmo dia: não repete, mesmo que o mundo mude.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(saves(&p, "inst").join("A/level.dat"), b"v2").unwrap();
        assert_eq!(automatico(&p, "inst").unwrap(), 0);
    }

    #[test]
    fn guarda_so_os_ultimos_automaticos() {
        let d = tempfile::tempdir().unwrap();
        let p = Pastas::em(d.path());
        mundo_teste(&p, "A", b"v1");
        criar(&p, "inst", "A", Motivo::Manual).unwrap();
        for _ in 0..(AUTOMATICOS_POR_MUNDO + 2) {
            criar(&p, "inst", "A", Motivo::Automatico).unwrap();
        }
        let lista = listar_backups(&p, "inst", "A").unwrap();
        assert_eq!(lista.iter().filter(|b| b.motivo == "automatico").count(), AUTOMATICOS_POR_MUNDO);
        assert_eq!(lista.iter().filter(|b| b.motivo == "manual").count(), 1);
    }

    #[test]
    fn recusa_caminhos_perigosos() {
        let d = tempfile::tempdir().unwrap();
        let p = Pastas::em(d.path());
        assert!(criar(&p, "inst", "../fora", Motivo::Manual).is_err());
        assert!(restaurar(&p, "inst", "A", "../../x.zip").is_err());
        assert!(caminho_seguro("../x").is_none());
        assert!(caminho_seguro("/abs").is_none());
        assert!(caminho_seguro("region/r.0.0.mca").is_some());
    }
}
