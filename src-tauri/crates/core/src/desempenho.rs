//! Desempenho automático: memória e argumentos do Java escolhidos pelo computador (RAM e núcleos),
//! pela versão do Minecraft, pelos mods e pelo perfil (Leve, Equilibrado ou Máximo).

use crate::conteudo::JVM_BOOST;

/// O que sobra sempre para o sistema.
const RESERVA_SISTEMA_MB: u64 = 2048;
const MEMORIA_MINIMA_MB: u64 = 1024;
/// Menor memória inicial (`-Xms`) aceita; o padrão de sempre é 512 MB.
pub const MINIMA_INICIAL_MB: u32 = 256;
const INICIAL_PADRAO_MB: u32 = 512;

/// G1 ajustado para cliente (pausas curtas, geração nova maior). O Java 8 usa por padrão o coletor
/// Parallel, que trava o jogo a cada coleta; do 9 em diante o G1 já é o padrão, mas com pausas
/// de até 200 ms: os mesmos ajustes valem em qualquer versão.
const G1_AJUSTADO: [&str; 6] =
    ["-XX:+UseG1GC", "-XX:+UnlockExperimentalVMOptions", "-XX:G1NewSizePercent=20", "-XX:G1ReservePercent=20", "-XX:MaxGCPauseMillis=50", "-XX:+ParallelRefProcEnabled"];

/// Região do G1: 8 MB até 12 GB de memória, 16 MB acima (menos regiões gigantes nos chunks).
fn regiao_g1(memoria: u32) -> String {
    format!("-XX:G1HeapRegionSize={}M", if memoria > 12_288 { 16 } else { 8 })
}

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
        None => {
            args.extend(G1_AJUSTADO.map(String::from));
            args.push(regiao_g1(memoria));
        }
    }
    // Leve: a coleta de lixo usa metade dos núcleos e deixa o resto para o jogo e o sistema.
    if perfil == Perfil::Leve {
        args.push(format!("-XX:ParallelGCThreads={}", (pc.nucleos / 2).max(1)));
    }
    args
}

/// Memória inicial automática: igual à máxima (o Java não perde tempo crescendo durante o jogo)
/// só com RAM sobrando; senão 512 MB.
pub fn minima_automatica(perfil: Perfil, pc: Computador, memoria: u32, boost: bool) -> u32 {
    let reserva_tudo = match perfil {
        Perfil::Leve => false,
        Perfil::Equilibrado => boost && pc.memoria_mb >= 8192,
        Perfil::Maximo => pc.memoria_mb >= if boost { 8192 } else { 15_000 },
    };
    if reserva_tudo { memoria } else { INICIAL_PADRAO_MB.min(memoria) }
}

/// Memória escolhida pelo jogador em cada lugar (`None` = não escolheu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Escolhas {
    pub instancia_max: Option<u32>,
    pub instancia_min: Option<u32>,
    pub global_max: Option<u32>,
    pub global_min: Option<u32>,
}

/// Memória máxima corrigida: de 1 GB até tudo menos os 2 GB do sistema.
pub fn limitar_maxima(mb: u32, total_mb: u64) -> u32 {
    mb.clamp(MEMORIA_MINIMA_MB as u32, limite_manual_mb(total_mb) as u32)
}

/// Memória inicial corrigida: de 256 MB até o teto da barra (a comparação com a máxima é na hora de jogar).
pub fn limitar_minima(mb: u32, total_mb: u64) -> u32 {
    mb.clamp(MINIMA_INICIAL_MB, limite_manual_mb(total_mb) as u32)
}

/// Máxima e inicial da partida. Prioridade: instância > Configurações > automático; a inicial
/// nunca passa da máxima. `automatica(max)` dá a inicial automática para a máxima escolhida.
pub fn resolver_memoria(e: Escolhas, auto_max: u32, total_mb: u64, automatica: impl Fn(u32) -> u32) -> (u32, u32) {
    let maxima = e.instancia_max.or(e.global_max).map_or(auto_max, |m| limitar_maxima(m, total_mb));
    let minima = e.instancia_min.or(e.global_min).map_or_else(|| automatica(maxima), |m| limitar_minima(m, total_mb));
    (maxima, minima.min(maxima))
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
        // G1 ajustado em qualquer Java (o 8 viria com o Parallel; os novos, com pausas de 200 ms).
        for java in [8, 17, 21, 25] {
            let a = args(Perfil::Equilibrado, PC, java, false, &[]);
            assert!(tem(&a, "-XX:+UseG1GC") && tem(&a, "-XX:MaxGCPauseMillis=50") && tem(&a, "-XX:G1HeapRegionSize=8M"), "{a:?}");
        }
        assert!(tem(&argumentos(Perfil::Equilibrado, PC, 21, 16_384, false, &[]), "-XX:G1HeapRegionSize=16M"));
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
        assert_eq!(minima_automatica(Perfil::Leve, PC, 4000, true), 512);
        assert_eq!(minima_automatica(Perfil::Equilibrado, PC, 4000, true), 4000);
        assert_eq!(minima_automatica(Perfil::Equilibrado, PC, 4000, false), 512);
        assert_eq!(minima_automatica(Perfil::Maximo, PC, 6000, false), 6000);
        assert!(tem(&args(Perfil::Leve, Computador { nucleos: 1, ..PC }, 21, false, &[]), "-XX:ParallelGCThreads=1"));
    }

    #[test]
    fn memoria_por_instancia_global_e_automatica() {
        let auto = |_max: u32| 512;
        let total = 16_384;
        let nada = Escolhas::default();
        assert_eq!(resolver_memoria(nada, 4096, total, auto), (4096, 512));
        // Configurações valem sobre o automático; a instância vale sobre as duas.
        let global = Escolhas { global_max: Some(6144), global_min: Some(2048), ..nada };
        assert_eq!(resolver_memoria(global, 4096, total, auto), (6144, 2048));
        let inst = Escolhas { instancia_max: Some(8192), instancia_min: Some(4096), ..global };
        assert_eq!(resolver_memoria(inst, 4096, total, auto), (8192, 4096));
        // Só a mínima da instância: a máxima continua a das Configurações.
        let so_min = Escolhas { instancia_min: Some(1024), ..global };
        assert_eq!(resolver_memoria(so_min, 4096, total, auto), (6144, 1024));
        // A mínima nunca passa da máxima.
        let invertida = Escolhas { instancia_max: Some(2048), global_min: Some(8192), ..nada };
        assert_eq!(resolver_memoria(invertida, 4096, total, auto), (2048, 2048));
        // Máxima acima da RAM (arquivo editado à mão): até a RAM menos 2 GB. Valores minúsculos sobem.
        assert_eq!(resolver_memoria(Escolhas { instancia_max: Some(999_999), ..nada }, 4096, total, auto).0, 14_336);
        assert_eq!(resolver_memoria(Escolhas { instancia_max: Some(10), instancia_min: Some(1), ..nada }, 4096, total, auto), (1024, 256));
        // A inicial automática acompanha a máxima escolhida.
        assert_eq!(resolver_memoria(global.clone_sem_min(), 4096, total, |m| m), (6144, 6144));
    }

    impl Escolhas {
        fn clone_sem_min(self) -> Self {
            Self { global_min: None, instancia_min: None, ..self }
        }
    }
}
