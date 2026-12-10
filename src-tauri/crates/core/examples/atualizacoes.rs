//! Teste real das atualizações em lote: instala o Sodium para 1.21.1 numa pasta temporária,
//! troca o jar por uma versão antiga e confere se aparece a atualização e se ela aplica.
use ligeirinho_core::conteudo::{self, Alvo, Tipo};

#[tokio::main]
async fn main() {
    let http = reqwest::Client::builder().user_agent("ligeirinho-launcher-teste").build().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let alvo = Alvo { pasta: dir.path().to_path_buf(), loader: "fabric", versao: "1.21.1".into() };
    println!("instalado: {:?}", conteudo::instalar(&http, &alvo, Tipo::Mod, "sodium").await.unwrap());
    println!("antes de mexer: {:?}", conteudo::atualizacoes(&http, &alvo, Tipo::Mod).await.unwrap());
    // Uma versão antiga do Sodium para 1.21.1, no lugar do arquivo atual.
    let v: serde_json::Value = http.get("https://api.modrinth.com/v2/project/sodium/version?loaders=[\"fabric\"]&game_versions=[\"1.21.1\"]").send().await.unwrap().json().await.unwrap();
    let antiga = v.as_array().unwrap().last().unwrap();
    let url = antiga["files"][0]["url"].as_str().unwrap();
    let bytes = http.get(url).send().await.unwrap().bytes().await.unwrap();
    let atual = std::fs::read_dir(dir.path().join("mods")).unwrap().flatten().next().unwrap().path();
    std::fs::write(&atual, &bytes).unwrap();
    println!("trocado por {}", antiga["version_number"]);
    let a = conteudo::atualizacoes(&http, &alvo, Tipo::Mod).await.unwrap();
    println!("atualizações: {a:?}");
    println!("atualizar_todos: {:?}", conteudo::atualizar_todos(&http, &alvo, Tipo::Mod).await.unwrap());
    println!("depois: {:?}", conteudo::atualizacoes(&http, &alvo, Tipo::Mod).await.unwrap());
}
