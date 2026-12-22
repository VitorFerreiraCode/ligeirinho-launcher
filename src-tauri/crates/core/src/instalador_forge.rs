//! Instalador novo do Forge (1.12.2 em diante) e do NeoForge, feito em Rust.
//!
//! O instalador oficial traz `install_profile.json` (bibliotecas, `data` e `processors`) e
//! `version.json` (o perfil que o jogo usa, com `inheritsFrom`). Instalar é: baixar as bibliotecas,
//! extrair `maven/` e os `data/*` de dentro do instalador e rodar, com o Java do jogo, cada processor
//! do lado `client` (eles montam o jar do jogo já com as mudanças do loader). Segue o
//! `PostProcessors` do instalador oficial, sem abrir janela nem mexer no `launcher_profiles.json`.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Deserialize;

use crate::download::{self, Tarefa};
use crate::meta::versao::{Features, Library, MavenCoord, ResolvedLibrary, VersionInfo};
use crate::paths::Pastas;
use crate::platform::SEPARADOR_CLASSPATH;
use crate::{Erro, Resultado};

/// `install_profile.json` do instalador novo (spec 0 e 1).
#[derive(Debug, Deserialize)]
pub(crate) struct PerfilInstalacao {
    pub minecraft: String,
    /// Onde fica o `version.json` dentro do instalador (`/version.json`).
    #[serde(default = "json_padrao")]
    pub json: String,
    #[serde(default)]
    pub data: HashMap<String, Lados>,
    #[serde(default)]
    pub processors: Vec<Processador>,
    #[serde(default)]
    pub libraries: Vec<Library>,
}

fn json_padrao() -> String {
    "/version.json".into()
}

/// Valor de `data` para cada lado; o servidor não interessa aqui.
#[derive(Debug, Deserialize)]
pub(crate) struct Lados {
    pub client: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Processador {
    /// Coordenada Maven do jar que roda.
    pub jar: String,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// Arquivo → SHA-1 esperado (os dois com `{tokens}`).
    #[serde(default)]
    pub outputs: HashMap<String, String>,
    /// Sem `sides`, roda nos dois lados.
    pub sides: Option<Vec<String>>,
}

impl Processador {
    pub fn do_cliente(&self) -> bool {
        self.sides.as_ref().is_none_or(|s| s.iter().any(|l| l == "client"))
    }
}

/// O que o instalador sempre define, além do que vem em `data`.
pub(crate) struct Fixos<'a> {
    pub minecraft_jar: &'a Path,
    pub minecraft: &'a str,
    pub raiz: &'a Path,
    pub instalador: &'a Path,
    pub libs: &'a Path,
}

/// Arquivo de uma coordenada Maven dentro de `libraries/`.
fn artefato(libs: &Path, coord: &str) -> Resultado<PathBuf> {
    Ok(libs.join(MavenCoord::parse(coord)?.path()))
}

/// `[grupo:artefato:versão]` → a coordenada de dentro dos colchetes.
fn entre_colchetes(s: &str) -> Option<&str> {
    s.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
}

/// Caminho de entrada do instalador sem nada que saia da pasta (`data/client.lzma`).
fn entrada_segura(e: &str) -> bool {
    !e.is_empty() && e.split('/').all(crate::texto::texto_seguro)
}

/// Troca `{CHAVE}` pelo valor em `dados`, `'texto'` vira texto puro e `\x` escapa um caractere.
/// Igual ao `Util.replaceTokens` do instalador oficial; chave desconhecida é erro.
pub(crate) fn substituir(texto: &str, dados: &HashMap<String, String>) -> Resultado<String> {
    let invalido = || Erro::Validacao(format!("argumento inválido no instalador: {texto}"));
    let mut saida = String::with_capacity(texto.len());
    let mut letras = texto.chars();
    while let Some(c) = letras.next() {
        match c {
            '\\' => saida.push(letras.next().ok_or_else(invalido)?),
            '{' | '\'' => {
                let fim = if c == '{' { '}' } else { '\'' };
                let mut chave = String::new();
                loop {
                    match letras.next().ok_or_else(invalido)? {
                        '\\' => chave.push(letras.next().ok_or_else(invalido)?),
                        d if d == fim => break,
                        d => chave.push(d),
                    }
                }
                if c == '\'' {
                    saida.push_str(&chave);
                } else {
                    let valor = dados.get(&chave).ok_or_else(|| Erro::Validacao(format!("o instalador pede {{{chave}}}, que não existe")))?;
                    saida.push_str(valor);
                }
            }
            c => saida.push(c),
        }
    }
    Ok(saida)
}

/// Argumento de um processor: `[coordenada]` vira o arquivo em `libraries/`; o resto passa por [`substituir`].
pub(crate) fn argumento(arg: &str, dados: &HashMap<String, String>, libs: &Path) -> Resultado<String> {
    match entre_colchetes(arg) {
        Some(coord) => Ok(artefato(libs, coord)?.display().to_string()),
        None => substituir(arg, dados),
    }
}

/// Valores de `data` (lado client) mais os fixos. Devolve também os arquivos que saem de dentro
/// do instalador para `temp` (entrada no zip → destino).
pub(crate) fn montar_dados(perfil: &PerfilInstalacao, fixos: &Fixos, temp: &Path) -> Resultado<(HashMap<String, String>, Vec<(String, PathBuf)>)> {
    let mut dados = HashMap::new();
    let mut extrair = Vec::new();
    for (chave, lados) in &perfil.data {
        let Some(v) = lados.client.as_deref() else { continue };
        let valor = if let Some(coord) = entre_colchetes(v) {
            artefato(fixos.libs, coord)?.display().to_string()
        } else if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
            v[1..v.len() - 1].to_string()
        } else {
            let entrada = v.trim_start_matches('/');
            if !entrada_segura(entrada) {
                return Err(Erro::Validacao(format!("arquivo inválido no instalador: {v}")));
            }
            let destino = temp.join(entrada);
            extrair.push((entrada.to_string(), destino.clone()));
            destino.display().to_string()
        };
        dados.insert(chave.clone(), valor);
    }
    let texto = |p: &Path| p.display().to_string();
    dados.insert("SIDE".into(), "client".into());
    dados.insert("MINECRAFT_JAR".into(), texto(fixos.minecraft_jar));
    dados.insert("MINECRAFT_VERSION".into(), fixos.minecraft.into());
    dados.insert("ROOT".into(), texto(fixos.raiz));
    dados.insert("INSTALLER".into(), texto(fixos.instalador));
    dados.insert("LIBRARY_DIR".into(), texto(fixos.libs));
    Ok((dados, extrair))
}

/// `Main-Class` do `META-INF/MANIFEST.MF` (linhas longas continuam na seguinte, começando com espaço).
pub(crate) fn classe_no_manifesto(texto: &str) -> Option<String> {
    let mut linhas: Vec<String> = Vec::new();
    for l in texto.lines() {
        match (l.strip_prefix(' '), linhas.last_mut()) {
            (Some(resto), Some(anterior)) => anterior.push_str(resto),
            _ => linhas.push(l.to_string()),
        }
    }
    linhas.iter().find_map(|l| l.strip_prefix("Main-Class:")).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn classe_principal(jar: &Path) -> Resultado<String> {
    let mut zip = crate::arquivos::abrir_zip(jar, |e| format!("{}: {e}", jar.display()))?;
    let mut texto = String::new();
    zip.by_name("META-INF/MANIFEST.MF")
        .map_err(|_| Erro::Validacao(format!("{} não tem MANIFEST.MF", jar.display())))?
        .read_to_string(&mut texto)
        .map_err(|e| Erro::io(jar, e))?;
    classe_no_manifesto(&texto).ok_or_else(|| Erro::Validacao(format!("{} não diz a classe principal", jar.display())))
}

/// Arquivos que o processor promete gerar e o SHA-1 de cada um.
fn saidas(p: &Processador, dados: &HashMap<String, String>) -> Resultado<Vec<(PathBuf, String)>> {
    p.outputs.iter().map(|(k, v)| Ok((PathBuf::from(substituir(k, dados)?), substituir(v, dados)?))).collect()
}

fn confere(caminho: &Path, sha1: &str) -> bool {
    download::sha1_arquivo(caminho).is_ok_and(|h| h.eq_ignore_ascii_case(sha1))
}

/// Últimas linhas da saída do processor, para a mensagem de erro.
fn fim_da_saida(saida: &std::process::Output) -> String {
    let texto = format!("{}{}", String::from_utf8_lossy(&saida.stdout), String::from_utf8_lossy(&saida.stderr));
    let linhas: Vec<&str> = texto.lines().filter(|l| !l.trim().is_empty()).collect();
    linhas[linhas.len().saturating_sub(8)..].join("\n")
}

/// Roda um processor (pula se as saídas já existem e conferem).
async fn rodar(java: &Path, p: &Processador, dados: &HashMap<String, String>, libs: &Path, pasta: &Path) -> Resultado<()> {
    let saidas = saidas(p, dados)?;
    if !saidas.is_empty() && saidas.iter().all(|(c, h)| confere(c, h)) {
        return Ok(());
    }
    let jar = artefato(libs, &p.jar)?;
    let principal = classe_principal(&jar)?;
    let mut classpath = vec![jar.display().to_string()];
    for c in &p.classpath {
        classpath.push(artefato(libs, c)?.display().to_string());
    }
    let args = p.args.iter().map(|a| argumento(a, dados, libs)).collect::<Resultado<Vec<_>>>()?;
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-cp").arg(classpath.join(SEPARADOR_CLASSPATH)).arg(&principal).args(&args);
    cmd.current_dir(pasta).stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let saida = cmd.output().await.map_err(|e| Erro::Inicio(format!("{}: {e}", java.display())))?;
    let nome = p.jar.split(':').nth(1).unwrap_or(&p.jar);
    if !saida.status.success() {
        return Err(Erro::Validacao(format!("a etapa {nome} da instalação falhou:\n{}", fim_da_saida(&saida))));
    }
    for (caminho, sha1) in &saidas {
        if !confere(caminho, sha1) {
            let _ = std::fs::remove_file(caminho);
            return Err(Erro::HashDiferente { caminho: caminho.clone() });
        }
    }
    Ok(())
}

/// O instalador aberto: o perfil de instalação e o `version.json` de dentro dele.
pub(crate) fn ler(zip: &mut zip::ZipArchive<std::fs::File>, jar: &Path) -> Resultado<(PerfilInstalacao, serde_json::Value)> {
    let perfil: PerfilInstalacao = crate::arquivos::json_no_zip(zip, "install_profile.json", jar, "instalador sem install_profile.json")?;
    let nome = perfil.json.trim_start_matches('/').to_string();
    let versao = crate::arquivos::json_no_zip(zip, &nome, jar, "instalador sem version.json")?;
    Ok((perfil, versao))
}

/// Extrai `maven/**` (bibliotecas que vêm dentro do instalador) e os arquivos de `data`.
fn extrair(instalador: &Path, libs: &Path, arquivos: &[(String, PathBuf)]) -> Resultado<()> {
    let mut zip = crate::arquivos::abrir_zip(instalador, |e| format!("instalador corrompido: {e}"))?;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| Erro::Validacao(format!("instalador corrompido: {e}")))?;
        let Some(rel) = e.name().strip_prefix("maven/").map(str::to_string) else { continue };
        if e.is_dir() || !entrada_segura(&rel) {
            continue;
        }
        let destino = libs.join(&rel);
        if !destino.is_file() {
            let temp = destino.with_extension("extraindo");
            crate::arquivos::copiar_para_arquivo(&mut e, &temp)?;
            std::fs::rename(&temp, &destino).map_err(|e| Erro::io(&destino, e))?;
        }
    }
    for (entrada, destino) in arquivos {
        let mut e = zip.by_name(entrada).map_err(|_| Erro::Validacao(format!("{entrada} não está no instalador")))?;
        crate::arquivos::copiar_para_arquivo(&mut e, destino)?;
    }
    Ok(())
}

fn bibliotecas(libs: &[Library]) -> Resultado<Vec<ResolvedLibrary>> {
    Ok(libs.iter().map(|l| l.resolve(&Features::default())).collect::<Resultado<Vec<_>>>()?.into_iter().flatten().collect())
}

/// Já instalado: perfil, jar com o nome do perfil e as bibliotecas geradas na instalação.
pub(crate) fn pronto(pastas: &Pastas, id: &str) -> bool {
    let Some(v) = crate::arquivos::ler_json::<VersionInfo>(&pastas.versao_json(id)) else { return false };
    let libs = pastas.libraries();
    pastas.versao_jar(id).is_file() && bibliotecas(&v.libraries).is_ok_and(|l| l.iter().filter(|l| l.is_local()).all(|l| libs.join(&l.path).is_file()))
}

/// Id do perfil e se ele herda mesmo da versão pedida.
fn id_do_perfil(versao: &serde_json::Value, jogo: &str) -> Resultado<String> {
    if versao.get("inheritsFrom").and_then(|v| v.as_str()) != Some(jogo) {
        return Err(Erro::Validacao("o perfil do instalador não é desta versão do jogo".into()));
    }
    versao
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|v| crate::texto::texto_seguro(v))
        .map(str::to_string)
        .ok_or_else(|| Erro::Validacao("perfil do instalador sem id".into()))
}

/// Instala a partir do instalador já baixado e devolve o id do perfil. `id_proprio` troca o id
/// (o NeoForge 1.20.1 usa o mesmo id do Forge).
pub(crate) async fn instalar(http: &reqwest::Client, pastas: &Pastas, instalador: &Path, jogo: &str, id_proprio: Option<String>) -> Resultado<String> {
    let inst = instalador.to_path_buf();
    let (perfil, mut versao) = tokio::task::spawn_blocking(move || {
        let mut zip = crate::arquivos::abrir_zip(&inst, |e| format!("instalador corrompido: {e}"))?;
        ler(&mut zip, &inst)
    })
    .await
    .map_err(|e| Erro::Validacao(e.to_string()))??;
    if perfil.minecraft != jogo {
        return Err(Erro::Validacao("o instalador não é desta versão do jogo".into()));
    }
    let original = id_do_perfil(&versao, jogo)?;
    let id = id_proprio.unwrap_or(original);
    if pronto(pastas, &id) {
        return Ok(id);
    }

    // O jar vanilla e o Java do jogo: os processors trabalham em cima dele.
    let vanilla = crate::iniciar::carregar_versao(http, pastas, jogo).await?;
    let cliente = vanilla.downloads.as_ref().and_then(|d| d.client.clone()).ok_or_else(|| Erro::Validacao(format!("a {jogo} não tem jar de cliente")))?;
    let jar_mc = pastas.versao_jar(jogo);
    download::baixar_todos(http, vec![Tarefa { url: cliente.url, caminho: jar_mc.clone(), sha1: cliente.sha1, tamanho: cliente.size }], None).await?;
    let componente = vanilla.java_version.as_ref().map(|j| j.component.as_str()).unwrap_or(crate::java::COMPONENTE_LEGADO);
    let java = crate::java::garantir(http, pastas, componente, None).await?;

    let libs = pastas.libraries();
    let temp = pastas.raiz.join("temp").join(format!("instalador-{id}"));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(|e| Erro::io(&temp, e))?;
    let fixos = Fixos { minecraft_jar: &jar_mc, minecraft: jogo, raiz: &pastas.raiz, instalador, libs: &libs };
    let (dados, arquivos) = montar_dados(&perfil, &fixos, &temp)?;
    let resultado = async {
        let (inst, l) = (instalador.to_path_buf(), libs.clone());
        tokio::task::spawn_blocking(move || extrair(&inst, &l, &arquivos)).await.map_err(|e| Erro::Validacao(e.to_string()))??;
        let tarefas = bibliotecas(&perfil.libraries)?
            .into_iter()
            .filter(|l| !l.is_local())
            .map(|l| Tarefa { url: l.url, caminho: libs.join(&l.path), sha1: l.sha1, tamanho: l.size })
            .collect();
        download::baixar_todos(http, tarefas, None).await?;
        for p in perfil.processors.iter().filter(|p| p.do_cliente()) {
            rodar(&java, p, &dados, &libs, &temp).await?;
        }
        Ok::<_, Erro>(())
    }
    .await;
    let _ = std::fs::remove_dir_all(&temp);
    resultado?;

    // O jar do jogo com o nome do perfil, como no launcher oficial: o `-DignoreList` do loader
    // conta com `${version_name}.jar` para não carregar o jar vanilla como módulo.
    let jar_perfil = pastas.versao_jar(&id);
    crate::arquivos::criar_pai(&jar_perfil)?;
    let _ = std::fs::remove_file(&jar_perfil);
    std::fs::hard_link(&jar_mc, &jar_perfil).or_else(|_| std::fs::copy(&jar_mc, &jar_perfil).map(|_| ())).map_err(|e| Erro::io(&jar_perfil, e))?;
    // Por último: com o perfil gravado, a instalação conta como pronta.
    versao["id"] = serde_json::Value::String(id.clone());
    crate::arquivos::gravar_json(&pastas.versao_json(&id), &versao)?;
    Ok(id)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perfil(json: serde_json::Value) -> PerfilInstalacao {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn substitui_tokens_como_o_instalador() {
        let dados = HashMap::from([("SIDE".to_string(), "client".to_string()), ("MC_SLIM".to_string(), "/l/slim.jar".to_string())]);
        assert_eq!(substituir("--side={SIDE}", &dados).unwrap(), "--side=client");
        assert_eq!(substituir("{MC_SLIM}", &dados).unwrap(), "/l/slim.jar");
        assert_eq!(substituir("'{SIDE}' e \\{x}", &dados).unwrap(), "{SIDE} e {x}");
        assert!(substituir("{NADA}", &dados).is_err());
        assert!(substituir("{SIDE", &dados).is_err());
    }

    #[test]
    fn argumento_com_colchetes_vira_biblioteca() {
        let libs = Path::new("/libs");
        let a = argumento("[de.oceanlabs.mcp:mcp_config:1.20.1-20230612.114412@zip]", &HashMap::new(), libs).unwrap();
        assert_eq!(PathBuf::from(a), libs.join("de/oceanlabs/mcp/mcp_config/1.20.1-20230612.114412/mcp_config-1.20.1-20230612.114412.zip"));
        assert!(argumento("[../../etc:passwd:1]", &HashMap::new(), libs).is_err());
    }

    #[test]
    fn monta_dados_do_lado_client() {
        let p = perfil(serde_json::json!({
            "spec": 1, "minecraft": "1.20.1", "json": "/version.json",
            "data": {
                "MC_SLIM": { "client": "[net.minecraft:client:1.20.1-20230612.114412:slim]", "server": "[x:y:1]" },
                "MC_SLIM_SHA": { "client": "'de86b035'", "server": "'9e06'" },
                "BINPATCH": { "client": "/data/client.lzma", "server": "/data/server.lzma" }
            },
            "processors": [], "libraries": []
        }));
        let (libs, temp) = (Path::new("/libs"), Path::new("/tmp/i"));
        let fixos = Fixos { minecraft_jar: Path::new("/v/1.20.1.jar"), minecraft: "1.20.1", raiz: Path::new("/r"), instalador: Path::new("/i.jar"), libs };
        let (d, extrair) = montar_dados(&p, &fixos, temp).unwrap();
        assert_eq!(PathBuf::from(&d["MC_SLIM"]), libs.join("net/minecraft/client/1.20.1-20230612.114412/client-1.20.1-20230612.114412-slim.jar"));
        assert_eq!(d["MC_SLIM_SHA"], "de86b035");
        assert_eq!(PathBuf::from(&d["BINPATCH"]), temp.join("data/client.lzma"));
        assert_eq!(extrair, vec![("data/client.lzma".to_string(), temp.join("data/client.lzma"))]);
        assert_eq!((d["SIDE"].as_str(), d["MINECRAFT_VERSION"].as_str()), ("client", "1.20.1"));
        assert_eq!(PathBuf::from(&d["MINECRAFT_JAR"]), Path::new("/v/1.20.1.jar"));
    }

    #[test]
    fn recusa_data_que_sai_da_pasta() {
        let p = perfil(serde_json::json!({ "minecraft": "1.20.1", "data": { "X": { "client": "/../../fora" } } }));
        let fixos = Fixos { minecraft_jar: Path::new("j"), minecraft: "1.20.1", raiz: Path::new("r"), instalador: Path::new("i"), libs: Path::new("l") };
        assert!(montar_dados(&p, &fixos, Path::new("t")).is_err());
    }

    #[test]
    fn so_processors_do_cliente() {
        let p = perfil(serde_json::json!({ "minecraft": "1.20.1", "processors": [
            { "sides": ["server"], "jar": "a:b:1", "args": [] },
            { "jar": "a:c:1", "args": [] },
            { "sides": ["client"], "jar": "a:d:1", "args": [], "outputs": { "{X}": "{X_SHA}" } }
        ] }));
        let jars: Vec<&str> = p.processors.iter().filter(|p| p.do_cliente()).map(|p| p.jar.as_str()).collect();
        assert_eq!(jars, ["a:c:1", "a:d:1"]);
        let dados = HashMap::from([("X".to_string(), "/s.jar".to_string()), ("X_SHA".to_string(), "abc".to_string())]);
        assert_eq!(saidas(&p.processors[2], &dados).unwrap(), vec![(PathBuf::from("/s.jar"), "abc".to_string())]);
    }

    #[test]
    fn le_a_classe_principal_do_manifesto() {
        let m = "Manifest-Version: 1.0\r\nMain-Class: net.minecraftforge.binarypatcher.Con\r\n sole\r\nImplementation-Version: 1.1.1\r\n";
        assert_eq!(classe_no_manifesto(m).as_deref(), Some("net.minecraftforge.binarypatcher.Console"));
        assert_eq!(classe_no_manifesto("Manifest-Version: 1.0\n"), None);
    }

    #[test]
    fn pronto_precisa_do_jar_e_das_bibliotecas_geradas() {
        let (_dir, p) = Pastas::temporarias();
        let id = "1.20.1-forge-47.4.32";
        let perfil = serde_json::json!({ "id": id, "inheritsFrom": "1.20.1", "libraries": [
            { "name": "net.minecraftforge:forge:1.20.1-47.4.32:client", "downloads": { "artifact": { "path": "net/minecraftforge/forge/1.20.1-47.4.32/forge-1.20.1-47.4.32-client.jar", "url": "", "sha1": "x", "size": 1 } } }
        ] });
        crate::arquivos::escrever(&p.raiz, &[(&format!("versions/{id}/{id}.json"), perfil.to_string().as_bytes())]);
        assert!(!pronto(&p, id));
        crate::arquivos::escrever(&p.raiz, &[(&format!("versions/{id}/{id}.jar"), b"jar")]);
        assert!(!pronto(&p, id), "falta o client gerado pelos processors");
        crate::arquivos::escrever(&p.libraries(), &[("net/minecraftforge/forge/1.20.1-47.4.32/forge-1.20.1-47.4.32-client.jar", b"c")]);
        assert!(pronto(&p, id));
        assert_eq!(id_do_perfil(&perfil, "1.20.1").unwrap(), id);
        assert!(id_do_perfil(&perfil, "1.20.2").is_err());
    }
}
