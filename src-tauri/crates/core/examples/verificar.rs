//! Passa a checagem de malware em todos os .jar de uma pasta (recursivo):
//! `cargo run -p ligeirinho-core --example verificar -- <pasta>`
fn main() {
    let raiz = std::env::args().nth(1).expect("pasta");
    let (mut n, mut achados) = (0, 0);
    let mut pilha = vec![std::path::PathBuf::from(raiz)];
    while let Some(d) = pilha.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                pilha.push(p);
            } else if p.extension().is_some_and(|x| x == "jar") {
                n += 1;
                if let Ok(Some(m)) = ligeirinho_core::verificacao::verificar_jar(&p) {
                    achados += 1;
                    println!("ACHOU {}: {m}", p.display());
                }
            }
        }
    }
    println!("{n} jars, {achados} com a assinatura");
    println!("rastros no sistema: {:?}", ligeirinho_core::verificacao::rastros_no_sistema());
}
