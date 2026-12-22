//! Teste de ponta a ponta: `cargo run -p ligeirinho-core --example jogar -- 1.8.9 [forge|neoforge|fabric|quilt] [--loader=47.3.0] [--so-preparar] [--reparar]`.
//! Usa a sessão offline de desenvolvimento (só existe em builds de debug).

use std::sync::Arc;
use std::time::Instant;

use ligeirinho_core::iniciar::{self, Etapa, Opcoes};
use ligeirinho_core::loaders::{self, Loader};
use ligeirinho_core::paths::Pastas;
use ligeirinho_core::sessao::Sessao;
use ligeirinho_core::{net, system};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = args.first().cloned().unwrap_or_else(|| "1.8.9".into());
    let so_preparar = args.iter().any(|a| a == "--so-preparar");
    let http = net::cliente();
    let pastas = Pastas::padrao()?;
    let inicio = Instant::now();
    let loader = args.get(1).and_then(|l| Loader::de_texto(l)).unwrap_or(Loader::Vanilla);
    let pedida = args.iter().find_map(|a| a.strip_prefix("--loader="));
    let jogo = id.clone();
    let id = loaders::garantir(&http, &pastas, loader.fixado(pedida.map(str::to_string)), &jogo).await?;
    println!("[loader] {id}");

    if args.iter().any(|a| a == "--reparar") {
        let r = iniciar::reparar(&http, &pastas, &id, Arc::new(|_| {})).await?;
        println!("[reparo] {r:?} em {:.1}s", inicio.elapsed().as_secs_f32());
        return Ok(());
    }
    let ultimo = Arc::new(std::sync::Mutex::new(String::new()));
    let aviso = ultimo.clone();
    let preparada = iniciar::preparar(
        &http,
        &pastas,
        &id,
        None,
        Arc::new(move |e| {
            let txt = match e {
                Etapa::Versao => "versão".to_string(),
                Etapa::Bibliotecas(p) => format!("bibliotecas {}/{}", p.feitos, p.total),
                Etapa::Assets(p) => format!("assets {}/{}", p.feitos, p.total),
                Etapa::Java(p) => format!("java {}/{}", p.feitos, p.total),
                Etapa::Iniciando => "iniciando".into(),
            };
            // Mostra a primeira e a última atualização de cada etapa.
            let (etapa, fim) = match e {
                Etapa::Bibliotecas(p) | Etapa::Assets(p) | Etapa::Java(p) => (txt.split(' ').next().unwrap_or("").to_string(), p.feitos == p.total),
                _ => (txt.clone(), true),
            };
            let mut u = aviso.lock().unwrap();
            if *u != etapa || fim {
                println!("[preparo] {txt}");
                *u = etapa;
            }
        }),
    )
    .await?;
    println!("[preparo] pronto em {:.1}s · java: {}", inicio.elapsed().as_secs_f32(), preparada.java.display());

    let sessao = Sessao::offline_dev("LigeirinhoDev");
    let memoria = (system::memoria_total_mb() / 4).clamp(2048, 4096) as u32;
    let op = Opcoes { memoria_mb: memoria, memoria_min_mb: 512, pasta_jogo: pastas.instancia(&format!("teste-{id}")), largura: Some(1280), altura: Some(720), jvm_extra: Vec::new(), tela_cheia: false, ambiente: Vec::new(), servidor: std::env::var("LIGEIRINHO_SERVIDOR").ok() };
    if so_preparar {
        println!("[comando] {} {}", preparada.java.display(), iniciar::argumentos(&preparada, &pastas, &sessao, &op).join(" "));
        return Ok(());
    }
    let (mut jogo, _leitores) = iniciar::iniciar(&preparada, &pastas, &sessao, &op, Arc::new(|l| println!("[jogo] {l}")))?;
    let status = jogo.wait().await?;
    println!("[fim] o jogo saiu com {status}");
    Ok(())
}
