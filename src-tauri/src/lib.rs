// Ligeirinho Launcher — GPL-3.0-only
// Camada Tauri fina: a lógica fica em `ligeirinho-core`, e o webview só fala com ela por comandos.

use ligeirinho_core::{paths, system};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InfoApp {
    versao: String,
    pasta_dados: String,
    sistema: String,
    memoria_total_mb: u64,
}

#[tauri::command]
fn info_app() -> Result<InfoApp, String> {
    let pasta = paths::pasta_dados().map_err(|e| e.to_string())?;
    Ok(InfoApp {
        versao: env!("CARGO_PKG_VERSION").to_string(),
        pasta_dados: pasta.display().to_string(),
        sistema: system::descricao(),
        memoria_total_mb: system::memoria_total_mb(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![info_app])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Ligeirinho Launcher");
}
