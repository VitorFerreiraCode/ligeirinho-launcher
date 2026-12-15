//! Abre links no navegador do sistema e diz quando não deu.
//!
//! No Linux não basta o `xdg-open` começar: ele pode sair com erro logo depois, então o código de
//! saída é conferido. No AppImage ele ainda herdaria bibliotecas e caminhos de dentro do pacote
//! (LD_LIBRARY_PATH, XDG_DATA_DIRS, PATH…), que quebram o navegador do sistema: vão limpos.

/// Bloqueia por até alguns segundos no Linux: chame fora das threads do runtime.
#[cfg(not(target_os = "linux"))]
pub fn abrir(url: &str) -> Result<(), String> {
    open::that_detached(url).map_err(|e| e.to_string())
}

/// Bloqueia por até alguns segundos no Linux: chame fora das threads do runtime.
#[cfg(target_os = "linux")]
pub fn abrir(url: &str) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;

    let ambiente = match std::env::var("APPDIR") {
        Ok(appdir) if !appdir.is_empty() => {
            let vars = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
            ambiente_limpo(&appdir, vars)
        }
        _ => Vec::new(),
    };
    let mut falha = String::from("nenhum programa para abrir links foi encontrado");
    for mut cmd in open::commands(url) {
        for (nome, valor) in &ambiente {
            match valor {
                Some(v) => cmd.env(nome, v),
                None => cmd.env_remove(nome),
            };
        }
        let programa = cmd.get_program().to_string_lossy().into_owned();
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        let Ok(filho) = cmd.spawn() else { continue };
        match esperar_saida(filho) {
            Ok(()) => return Ok(()),
            Err(e) => falha = format!("{programa}: {e}"),
        }
    }
    Err(falha)
}

/// Saiu bem, ou segue aberto depois do prazo (há `xdg-open` que fica preso ao navegador): abriu.
#[cfg(target_os = "linux")]
fn esperar_saida(mut filho: std::process::Child) -> Result<(), String> {
    use std::time::Duration;

    for _ in 0..40 {
        match filho.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(s.to_string()),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
    std::thread::spawn(move || filho.wait()); // recolhe o processo quando ele fechar
    Ok(())
}

/// O que mudar no ambiente para um programa de fora do AppImage (`None` remove a variável).
#[cfg(target_os = "linux")]
fn ambiente_limpo(appdir: &str, vars: impl Iterator<Item = (String, String)>) -> Vec<(String, Option<String>)> {
    const DO_APPIMAGE: [&str; 6] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GDK_BACKEND", "GTK_THEME"];
    vars.filter_map(|(nome, valor)| {
        if DO_APPIMAGE.contains(&nome.as_str()) {
            return Some((nome, None));
        }
        if !valor.split(':').any(|p| p.starts_with(appdir)) {
            return None;
        }
        let resto: Vec<&str> = valor.split(':').filter(|p| !p.is_empty() && !p.starts_with(appdir)).collect();
        Some((nome, (!resto.is_empty()).then(|| resto.join(":"))))
    })
    .collect()
}
