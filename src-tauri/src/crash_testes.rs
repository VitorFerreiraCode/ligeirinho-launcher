//! Processos de verdade pelo caminho do JOGAR (`iniciar` → `esperar_fechar` → `avisar_crash`): o
//! evento `jogo-crash`, que abre o aviso na tela, sai quando o jogo cai e só nesse caso.

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime};

use ligeirinho_core::iniciar::Preparada;
use tauri::Listener;

use super::*;

/// Quem derruba o jogo, além do próprio script.
enum Fim {
    Sozinho,
    /// `kill -9` de fora, como no Monitor do Sistema.
    Kill9,
    /// O botão de fechar do launcher.
    PeloLauncher,
}

/// Roda `script` no lugar do Java e devolve o que a tela recebeu em `jogo-crash`.
async fn partida(script: &str, fim: Fim) -> Vec<serde_json::Value> {
    let dir = tempfile::tempdir().unwrap();
    let pastas = Pastas::em(dir.path());
    let java = dir.path().join("java");
    std::fs::write(&java, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();

    let app = tauri::test::mock_app();
    let jogo = Arc::new(Jogo::default());
    *jogo.usado.lock().unwrap() = Some((2048, 8));
    app.manage(jogo.clone());
    let recebidos = Arc::new(Mutex::new(Vec::new()));
    let r = recebidos.clone();
    app.listen_any("jogo-crash", move |e| r.lock().unwrap().push(serde_json::from_str(e.payload()).unwrap()));

    let preparada = Preparada {
        versao: serde_json::from_value(serde_json::json!({ "id": "1.8.9", "minecraftArguments": "" })).unwrap(),
        java,
        classpath: Vec::new(),
        natives: dir.path().join("natives"),
        assets_virtuais: None,
        log_config: None,
    };
    let sessao = Sessao { nome: "Teste".into(), uuid: "0".into(), token: "0".into(), tipo: "msa".into(), xuid: None, offline: false };
    let op = Opcoes { memoria_mb: 2048, memoria_min_mb: 512, pasta_jogo: pastas.instancia("pvp"), largura: None, altura: None, jvm_extra: Vec::new(), tela_cheia: false, ambiente: Vec::new(), servidor: None };
    let inicio = SystemTime::now();
    let emissor = app.handle().clone();
    let (mut filho, leitores) = iniciar::iniciar(&preparada, &pastas, &sessao, &op, Arc::new(move |l| drop(log_jogo(&emissor, l)))).unwrap();

    let (fechar, rx) = oneshot::channel();
    let _aberto = match fim {
        Fim::Sozinho => Some(fechar),
        Fim::Kill9 => {
            let pid = filho.id().unwrap().to_string();
            assert!(std::process::Command::new("kill").args(["-9", &pid]).status().unwrap().success());
            Some(fechar)
        }
        Fim::PeloLauncher => {
            fechar.send(()).unwrap();
            None
        }
    };
    let codigo = tokio::time::timeout(Duration::from_secs(20), esperar_fechar(&mut filho, leitores, rx)).await.expect("o processo não fechou").unwrap();
    avisar_crash(app.handle(), &jogo, &pastas, "pvp", "pvp".into(), inicio, codigo);

    let recebidos = recebidos.lock().unwrap().clone();
    // A janela recriada (estava na bandeja) lê o mesmo aviso daqui.
    assert_eq!(jogo.crash.lock().unwrap().is_some(), !recebidos.is_empty());
    recebidos
}

#[tokio::test]
async fn aviso_sai_quando_o_jogo_cai_de_verdade() {
    // Código diferente de zero, sem log desta partida: a causa é o que o Java escreveu.
    let a = partida("echo 'Unrecognized VM option NaoExiste' >&2\nexit 1", Fim::Sozinho).await;
    assert_eq!(a.len(), 1, "{a:?}");
    // O Java morre logo depois de escrever: a causa não pode se perder no pipe.
    for _ in 0..20 {
        let b = partida("echo 'Unrecognized VM option NaoExiste' >&2\nexit 1", Fim::Sozinho).await;
        assert_eq!(b[0][1]["resumo"], "Unrecognized VM option NaoExiste");
    }
    assert_eq!(a[0][0], "pvp");
    assert_eq!(a[0][1]["codigo"], 1);
    assert_eq!(a[0][1]["resumo"], "Unrecognized VM option NaoExiste");
    assert_eq!((&a[0][1]["memoriaMb"], &a[0][1]["java"]), (&2048.into(), &8.into()));

    // Crash report novo, mesmo saindo com código 0. A pausa passa da folga do relógio do disco.
    let relatorio = "sleep 0.1\nmkdir crash-reports\nprintf 'Description: Unexpected error\\n\\njava.lang.NullPointerException: teste\\n' > crash-reports/crash-2026-client.txt\nexit 0";
    let a = partida(relatorio, Fim::Sozinho).await;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0][1]["codigo"], 0);
    assert_eq!(a[0][1]["arquivo"], "crash-reports/crash-2026-client.txt");
    assert_eq!(a[0][1]["resumo"], "Unexpected error: java.lang.NullPointerException: teste");

    // kill -9: sem código do processo, vira 128 + 9.
    let a = partida("exec sleep 60", Fim::Kill9).await;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0][1]["codigo"], 137);
}

#[tokio::test]
async fn aviso_nao_sai_quando_o_jogo_fecha_normalmente() {
    assert!(partida("exit 0", Fim::Sozinho).await.is_empty());
    assert!(partida("exec sleep 60", Fim::PeloLauncher).await.is_empty());
}
