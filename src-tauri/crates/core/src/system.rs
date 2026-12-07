//! Informações do computador usadas para sugerir RAM e escolher o Java certo.

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

pub fn memoria_total_mb() -> u64 {
    let s = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()));
    s.total_memory() / 1024 / 1024
}

pub fn descricao() -> String {
    let nome = System::long_os_version().unwrap_or_else(|| std::env::consts::OS.to_string());
    format!("{nome} · {}", std::env::consts::ARCH)
}

#[cfg(test)]
mod testes {
    #[test]
    fn le_memoria_e_sistema() {
        assert!(super::memoria_total_mb() > 512);
        assert!(!super::descricao().is_empty());
    }
}
