//! Bandeja do sistema, `--jogar <instância>` pela linha de comando e atalho na área de trabalho.
//!
//! - Fechar a janela vai para a bandeja (opção `bandeja` nas Configurações); Sair pelo menu.
//!   A janela é destruída, não só escondida: o WebKit sai da memória e a tela é recriada ao
//!   voltar (o estado do jogo vem do núcleo, `jogo_agora`).
//! - O atalho chama o launcher com `--jogar <id>`. Com o launcher já aberto, o plugin
//!   single-instance entrega os argumentos para a janela que já existe.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ligeirinho_core::paths::Pastas;
use ligeirinho_core::{config, instancias, system};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// A bandeja foi criada (há como voltar para o launcher sem janela).
static TEM_BANDEJA: AtomicBool = AtomicBool::new(false);

/// Fechar a janela deixa o launcher na bandeja: só com a bandeja criada e a opção ligada.
pub fn existe() -> bool {
    TEM_BANDEJA.load(Ordering::Relaxed)
        && Pastas::padrao().map(|p| config::ler(&p, system::memoria_total_mb()).bandeja).unwrap_or(false)
}

/// Traz a janela de volta (da bandeja, minimizada ou atrás de outras), recriando se preciso.
pub fn mostrar(app: &AppHandle) {
    let janela = app.get_webview_window("main").or_else(|| {
        let cfg = app.config().app.windows.iter().find(|w| w.label == "main")?.clone();
        tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()).ok()
    });
    if let Some(j) = janela {
        let _ = j.show();
        let _ = j.unminimize();
        let _ = j.set_focus();
    }
}

/// Some com a janela liberando a memória da tela (o launcher segue na bandeja).
pub fn guardar(app: &AppHandle) {
    if let Some(j) = app.get_webview_window("main") {
        let _ = j.destroy();
    }
}

/// O cache HTTP do WebKit (ícones de mods, skins) cresce sem limite: ao sair, passou de
/// 64 MB, apaga. Ele se refaz sozinho com o que for usado.
pub fn podar_cache_webview(app: &AppHandle) {
    const LIMITE: u64 = 64 * 1024 * 1024;
    let Ok(base) = app.path().app_local_data_dir() else { return };
    for pasta in [base.join("WebKitCache"), base.join("EBWebView").join("Default").join("Cache")] {
        if tamanho(&pasta) > LIMITE {
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }
}

fn tamanho(p: &Path) -> u64 {
    let Ok(d) = std::fs::read_dir(p) else { return 0 };
    d.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => tamanho(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

/// A instância aberta por último (a primeira do "continuar jogando").
pub fn ultima_instancia(pastas: &Pastas) -> Option<String> {
    let lista = instancias::listar(pastas);
    lista.iter().filter(|i| i.ultimo_jogo.is_some()).max_by(|a, b| a.ultimo_jogo.cmp(&b.ultimo_jogo)).or(lista.first()).map(|i| i.id.clone())
}

/// `--jogar <id>` nos argumentos.
pub fn instancia_dos_argumentos(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--jogar")?;
    args.get(i + 1).filter(|id| !id.starts_with('-')).cloned()
}

/// Menu da bandeja: abrir, jogar, fechar o jogo e sair.
fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, texto: &str| MenuItem::with_id(app, id, texto, true, None::<&str>);
    let (abrir, jogar, fechar, sair) = (item("abrir", "Abrir o Ligeirinho")?, item("jogar", "Jogar (continuar)")?, item("fechar-jogo", "Fechar o jogo")?, item("sair", "Sair")?);
    Menu::with_items(app, &[&abrir, &jogar, &fechar, &PredefinedMenuItem::separator(app)?, &sair])
}

pub fn criar(
    app: &AppHandle,
    jogar: impl Fn(&AppHandle, Option<String>) + Send + Sync + 'static,
    fechar_jogo: impl Fn(&AppHandle) + Send + Sync + 'static,
    sair: impl Fn(&AppHandle) + Send + Sync + 'static,
) -> tauri::Result<()> {
    let menu = menu(app)?;
    let mut b = TrayIconBuilder::with_id("principal").tooltip("Ligeirinho Launcher").menu(&menu).show_menu_on_left_click(false);
    if let Some(icone) = app.default_window_icon() {
        b = b.icon(icone.clone());
    }
    b.on_menu_event(move |app, ev| match ev.id.as_ref() {
        "abrir" => mostrar(app),
        "jogar" => jogar(app, None),
        "fechar-jogo" => fechar_jogo(app),
        "sair" => sair(app),
        _ => {}
    })
    .on_tray_icon_event(|tray, ev| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
            mostrar(tray.app_handle());
        }
    })
    .build(app)?;
    TEM_BANDEJA.store(true, Ordering::Relaxed);
    Ok(())
}


// --- Atalho na área de trabalho -------------------------------------------------------

/// O executável a chamar. No AppImage, o `current_exe` aponta para dentro da montagem
/// temporária; o arquivo de verdade vem em `$APPIMAGE`.
fn executavel() -> Result<PathBuf, String> {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(a));
    }
    std::env::current_exe().map_err(|e| format!("não achei o executável do launcher: {e}"))
}

/// Nome de arquivo seguro a partir do nome da instância.
fn nome_arquivo(nome: &str) -> String {
    let limpo: String = nome.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')') { c } else { '-' }).collect();
    let limpo = limpo.trim().trim_matches('-').to_string();
    if limpo.is_empty() { "Ligeirinho".into() } else { format!("Ligeirinho - {limpo}") }
}

/// Grava o atalho e marca como executável (Linux e macOS).
#[cfg(unix)]
fn gravar_executavel(arquivo: &Path, conteudo: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(arquivo, conteudo).map_err(|e| e.to_string())?;
    std::fs::set_permissions(arquivo, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

/// Cria o atalho e devolve onde ficou.
pub fn criar_atalho(pastas: &Pastas, id: &str) -> Result<PathBuf, String> {
    let inst = instancias::achar(pastas, id).ok_or("Instância não encontrada.")?;
    let exe = executavel()?;
    #[cfg(target_os = "linux")]
    let icone = {
        // O AppImage não instala ícone no sistema: o atalho usa uma cópia na pasta de dados.
        let png = pastas.raiz.join("ligeirinho.png");
        let _ = std::fs::write(&png, include_bytes!("../icons/128x128.png"));
        png
    };
    let pasta = dirs::desktop_dir().filter(|d| d.is_dir()).or_else(dirs::home_dir).ok_or("não achei a área de trabalho")?;
    let nome = nome_arquivo(&inst.nome);
    #[cfg(target_os = "linux")]
    return atalho_linux(&pasta, &nome, &exe, &inst.id, &inst.nome, &icone);
    #[cfg(not(target_os = "linux"))]
    atalho_do_sistema(&pasta, &nome, &exe, &inst.id, &inst.nome)
}

#[cfg(target_os = "linux")]
fn atalho_linux(pasta: &Path, nome: &str, exe: &Path, id: &str, titulo: &str, icone: &Path) -> Result<PathBuf, String> {
    // Exec com aspas: o caminho pode ter espaço ("Área de trabalho").
    let exe_txt = exe.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    let conteudo = format!(
        "[Desktop Entry]\nType=Application\nName={titulo} (Ligeirinho)\nComment=Abre {titulo} no Ligeirinho Launcher\nExec=\"{exe_txt}\" --jogar {id}\nIcon={}\nTerminal=false\nCategories=Game;\n",
        icone.display()
    );
    let arquivo = pasta.join(format!("{nome}.desktop"));
    gravar_executavel(&arquivo, &conteudo)?;
    // GNOME só abre .desktop da área de trabalho marcado como confiável.
    let _ = std::process::Command::new("gio").args(["set"]).arg(&arquivo).args(["metadata::trusted", "true"]).output();
    Ok(arquivo)
}

#[cfg(target_os = "windows")]
fn atalho_do_sistema(pasta: &Path, nome: &str, exe: &Path, id: &str, titulo: &str) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    let arquivo = pasta.join(format!("{nome}.lnk"));
    // Valores vão por variável de ambiente, não colados no script (sem injeção pelo nome).
    let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:LIG_LNK);$s.TargetPath=$env:LIG_EXE;$s.Arguments='--jogar '+$env:LIG_ID;$s.Description=$env:LIG_DESC;$s.IconLocation=$env:LIG_EXE+',0';$s.Save()";
    let saida = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("LIG_LNK", &arquivo)
        .env("LIG_EXE", exe)
        .env("LIG_ID", id)
        .env("LIG_DESC", format!("Abre {titulo} no Ligeirinho Launcher"))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| e.to_string())?;
    if !saida.status.success() {
        return Err(format!("não deu para criar o atalho: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    Ok(arquivo)
}

#[cfg(target_os = "macos")]
fn atalho_do_sistema(pasta: &Path, nome: &str, exe: &Path, id: &str, _titulo: &str) -> Result<PathBuf, String> {
    let arquivo = pasta.join(format!("{nome}.command"));
    let exe_txt = exe.display().to_string().replace('\'', "'\\''");
    gravar_executavel(&arquivo, &format!("#!/bin/sh\nexec '{exe_txt}' --jogar {id} >/dev/null 2>&1 &\n"))?;
    Ok(arquivo)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_jogar_dos_argumentos() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(instancia_dos_argumentos(&a(&["ligeirinho", "--jogar", "pvp-classico"])), Some("pvp-classico".into()));
        assert_eq!(instancia_dos_argumentos(&a(&["ligeirinho", "--jogar"])), None);
        assert_eq!(instancia_dos_argumentos(&a(&["ligeirinho", "--jogar", "--outra"])), None);
        assert_eq!(instancia_dos_argumentos(&a(&["ligeirinho"])), None);
    }

    #[test]
    fn nome_do_atalho_sem_caracteres_ruins() {
        assert_eq!(nome_arquivo("Survival da Galera"), "Ligeirinho - Survival da Galera");
        assert_eq!(nome_arquivo("a/b\\c:d"), "Ligeirinho - a-b-c-d");
        assert_eq!(nome_arquivo("///"), "Ligeirinho");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn atalho_linux_com_espaco_no_caminho() {
        let dir = tempfile::tempdir().unwrap();
        let exe = Path::new("/home/x/Área de trabalho/Ligeirinho.AppImage");
        let a = atalho_linux(dir.path(), "Ligeirinho - PvP", exe, "pvp-classico", "PvP clássico", Path::new("/tmp/l.png")).unwrap();
        let txt = std::fs::read_to_string(&a).unwrap();
        assert!(txt.contains("Exec=\"/home/x/Área de trabalho/Ligeirinho.AppImage\" --jogar pvp-classico\n"), "{txt}");
        assert!(txt.contains("Icon=/tmp/l.png\n"));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o111, 0o111);
    }

    #[test]
    fn ultima_jogada_ou_a_primeira() {
        let dir = tempfile::tempdir().unwrap();
        let p = Pastas::em(dir.path());
        assert_eq!(ultima_instancia(&p).as_deref(), Some("pvp-classico"));
        instancias::registrar_inicio(&p, "mais-recente").unwrap();
        assert_eq!(ultima_instancia(&p).as_deref(), Some("mais-recente"));
    }
}
