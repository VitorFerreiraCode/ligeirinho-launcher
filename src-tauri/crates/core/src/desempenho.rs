//! Desempenho automático: memória e argumentos do Java escolhidos pelo computador (RAM e núcleos),
//! pela versão do Minecraft, pelos mods e pelo perfil (Leve, Equilibrado ou Máximo).

use crate::conteudo::JVM_BOOST;

/// O que sobra sempre para o sistema.
const RESERVA_SISTEMA_MB: u64 = 2048;
const MEMORIA_MINIMA_MB: u64 = 1024;

/// G1 ajustado para cliente. O Java 8 usa por padrão o coletor Parallel, que trava o jogo a cada
/// coleta; do Java 17 em diante o G1 já é o padrão.
const G1_JAVA_8: [&str; 6] =
    ["-XX:+UseG1GC", "-XX:+UnlockExperimentalVMOptions", "-XX:G1NewSizePercent=20", "-XX:G1ReservePercent=20", "-XX:MaxGCPauseMillis=50", "-XX:G1HeapRegionSize=16M"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Perfil {
    Leve,
    #[default]
    Equilibrado,
    Maximo,
}

impl Perfil {
    pub fn de_texto(t: &str) -> Option<Self> {
        match t {
            "leve" => Some(Self::Leve),
            "equilibrado" => Some(Self::Equilibrado),
            "maximo" => Some(Self::Maximo),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Computador {
    pub memoria_mb: u64,
    pub nucleos: usize,
}

impl Computador {
    pub fn este() -> Self {
        Self { memoria_mb: crate::system::memoria_total_mb(), nucleos: std::thread::available_parallelism().map_or(2, |n| n.get()) }
    }
}

/// Teto da escolha automática: metade da RAM, deixando pelo menos 2 GB para o sistema.
pub fn limite_seguro_mb(total_mb: u64) -> u64 {
    (total_mb / 2).min(total_mb.saturating_sub(RESERVA_SISTEMA_MB)).max(MEMORIA_MINIMA_MB)
}

/// Teto do que o jogador escolhe na barra: tudo menos os 2 GB do sistema.
pub fn limite_manual_mb(total_mb: u64) -> u64 {
    total_mb.saturating_sub(RESERVA_SISTEMA_MB).max(MEMORIA_MINIMA_MB)
}

/// Memória do jogo. `java` é a versão do Java que o Minecraft pede: 17 ou mais são as versões novas
/// (1.18+), que precisam de mais memória mesmo sem mods.
pub fn memoria_mb(perfil: Perfil, total_mb: u64, java: u32, mods: usize) -> u32 {
    let mods = mods as u64;
    let moderno = java >= 17;
    let equilibrado = || (total_mb / 4).clamp(if moderno { 3072 } else { 2048 }, 4096).max((2048 + mods * 40).min(8192));
    let quer = match perfil {
        Perfil::Leve => (if moderno { 2048 } else { 1536 } + mods * 25).min(4096),
        Perfil::Equilibrado => equilibrado(),
        Perfil::Maximo => (equilibrado() * 3 / 2).min(12288),
    };
    quer.min(limite_seguro_mb(total_mb)) as u32
}

fn coletor(args: &[String]) -> Option<&str> {
    args.iter().map(String::as_str).find(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"))
}

/// O ZGC quase não pausa, mas gasta núcleos e memória: só o geracional (Java 21+), no Máximo e com folga.
fn usa_zgc(perfil: Perfil, pc: Computador, java: u32, memoria: u32) -> bool {
    perfil == Perfil::Maximo && java >= 21 && pc.nucleos >= 8 && memoria >= 6144
}

/// Argumentos do Java além dos do jogador (`dele`). O coletor que ele escolheu vale sobre o nosso:
/// dois coletores juntos impedem o Java de abrir.
pub fn argumentos(perfil: Perfil, pc: Computador, java: u32, memoria: u32, boost: bool, dele: &[String]) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    match coletor(dele) {
        Some("-XX:+UseG1GC") if boost => args.extend(JVM_BOOST.map(String::from)),
        Some(_) => {}
        None if usa_zgc(perfil, pc, java, memoria) => {
            args.push("-XX:+UseZGC".into());
            // Do Java 23 em diante o geracional é o padrão, e o 24 aposentou a opção.
            if java < 23 {
                args.push("-XX:+ZGenerational".into());
            }
        }
        None if boost => args.extend(JVM_BOOST.map(String::from)),
        None if java <= 8 => args.extend(G1_JAVA_8.map(String::from)),
        None => {}
    }
    // Leve: a coleta de lixo usa metade dos núcleos e deixa o resto para o jogo e o sistema.
    if perfil == Perfil::Leve {
        args.push(format!("-XX:ParallelGCThreads={}", (pc.nucleos / 2).max(1)));
    }
    // Memória inicial = máxima: o Java não perde tempo crescendo durante o jogo. Só com RAM sobrando.
    let reserva_tudo = match perfil {
        Perfil::Leve => false,
        Perfil::Equilibrado => boost && pc.memoria_mb >= 8192,
        Perfil::Maximo => pc.memoria_mb >= if boost { 8192 } else { 15_000 },
    };
    if reserva_tudo {
        args.push(format!("-Xms{memoria}M"));
    }
    args
}

#[cfg(test)]
mod testes {
    use super::*;

    const PC: Computador = Computador { memoria_mb: 16_000, nucleos: 8 };

    fn args(perfil: Perfil, pc: Computador, java: u32, boost: bool, dele: &[&str]) -> Vec<String> {
        let dele: Vec<String> = dele.iter().map(|s| s.to_string()).collect();
        argumentos(perfil, pc, java, memoria_mb(perfil, pc.memoria_mb, java, 0), boost, &dele)
    }

    fn tem(a: &[String], x: &str) -> bool {
        a.iter().any(|y| y == x)
    }

    #[test]
    fn memoria_pelo_pc_versao_mods_e_perfil() {
        use Perfil::*;
        // (perfil, RAM do PC, Java, mods, esperado)
        let casos = [
            (Equilibrado, 16_000, 8, 0, 4000),
            (Equilibrado, 16_000, 8, 100, 6048),
            (Equilibrado, 16_000, 21, 150, 8000),
            (Equilibrado, 32_000, 21, 300, 8192),
            (Equilibrado, 8_000, 8, 0, 2048),
            (Equilibrado, 8_000, 21, 0, 3072),
            (Equilibrado, 8_000, 21, 200, 4000),
            (Leve, 16_000, 8, 0, 1536),
            (Leve, 16_000, 21, 20, 2548),
            (Maximo, 16_000, 21, 0, 6000),
            (Maximo, 64_000, 21, 300, 12288),
            (Maximo, 8_000, 21, 100, 4000),
            // Pouca RAM: 2 GB ficam para o sistema.
            (Maximo, 3_500, 8, 100, 1452),
            (Equilibrado, 2_000, 8, 0, 1024),
        ];
        for (perfil, total, java, mods, esperado) in casos {
            assert_eq!(memoria_mb(perfil, total, java, mods), esperado, "{perfil:?}, {total} MB, Java {java}, {mods} mods");
        }
    }

    #[test]
    fn nunca_passa_do_limite_seguro() {
        for total in (4_096..=65_536).step_by(1024) {
            for perfil in [Perfil::Leve, Perfil::Equilibrado, Perfil::Maximo] {
                for mods in [0, 50, 400] {
                    let m = u64::from(memoria_mb(perfil, total, 21, mods));
                    assert!(m <= total / 2 && total - m >= 2048, "{perfil:?}: {m} de {total}");
                }
            }
        }
    }

    #[test]
    fn coletor_pela_versao_do_java() {
        // Java 8: G1 ajustado; Java novo: o padrão dele já é o G1.
        assert!(tem(&args(Perfil::Equilibrado, PC, 8, false, &[]), "-XX:+UseG1GC"));
        assert!(args(Perfil::Equilibrado, PC, 21, false, &[]).is_empty());
        // ZGC só no Máximo, com Java 21+, 8 núcleos e memória.
        let forte = Computador { memoria_mb: 32_000, nucleos: 12 };
        let a = args(Perfil::Maximo, forte, 21, true, &[]);
        assert!(tem(&a, "-XX:+UseZGC") && tem(&a, "-XX:+ZGenerational") && !tem(&a, "-XX:+UseG1GC"));
        let a = args(Perfil::Maximo, forte, 25, false, &[]);
        assert!(tem(&a, "-XX:+UseZGC") && !tem(&a, "-XX:+ZGenerational"));
        assert!(!tem(&args(Perfil::Maximo, forte, 17, false, &[]), "-XX:+UseZGC"));
        assert!(!tem(&args(Perfil::Maximo, Computador { nucleos: 4, ..forte }, 21, false, &[]), "-XX:+UseZGC"));
    }

    #[test]
    fn nunca_dois_coletores() {
        for boost in [false, true] {
            for java in [8, 17, 21, 25] {
                let a = args(Perfil::Maximo, Computador { memoria_mb: 32_000, nucleos: 12 }, java, boost, &["-XX:+UseShenandoahGC"]);
                assert!(coletor(&a).is_none(), "{a:?}");
            }
        }
        // Outra opção do jogador não conta como escolha de coletor.
        assert!(tem(&args(Perfil::Equilibrado, PC, 8, false, &["-XX:+UseStringDeduplication"]), "-XX:+UseG1GC"));
    }

    #[test]
    fn leve_poupa_nucleos_e_memoria_inicial() {
        let a = args(Perfil::Leve, PC, 21, true, &[]);
        assert!(tem(&a, "-XX:ParallelGCThreads=4") && !a.iter().any(|x| x.starts_with("-Xms")));
        assert!(tem(&args(Perfil::Equilibrado, PC, 21, true, &[]), "-Xms4000M"));
        assert!(tem(&args(Perfil::Leve, Computador { nucleos: 1, ..PC }, 21, false, &[]), "-XX:ParallelGCThreads=1"));
    }
}
