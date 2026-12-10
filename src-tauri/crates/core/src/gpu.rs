//! Placa de vídeo dedicada em notebooks com duas GPUs (integrada + dedicada).
//!
//! - **Linux:** PRIME offload por variável de ambiente: driver proprietário da NVIDIA
//!   (`__NV_PRIME_RENDER_OFFLOAD` + `__GLX_VENDOR_LIBRARY_NAME`), senão Mesa (`DRI_PRIME=1`).
//! - **Windows:** preferência "alto desempenho" para o `java(w).exe` do jogo em
//!   `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` (a mesma do Configurações → Tela → Gráficos).
//! - **macOS:** o sistema já troca sozinho.

use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpus {
    /// Mais de uma placa (notebook híbrido ou PC com integrada ligada).
    pub hibrida: bool,
    pub nvidia: bool,
    pub amd: bool,
    pub intel: bool,
    /// Driver proprietário da NVIDIA carregado.
    pub nvidia_proprietario: bool,
}

const NVIDIA: &str = "0x10de";
const AMD: &str = "0x1002";
const INTEL: &str = "0x8086";

/// Lê as placas em `<sys>/class/drm/card*/device/vendor` (parâmetro só para os testes).
#[cfg(target_os = "linux")]
fn detectar_em(sys: &Path, proc_nvidia: &Path) -> Gpus {
    let fornecedores: Vec<String> = std::fs::read_dir(sys.join("class/drm"))
        .map(|d| {
            d.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    // card0, card1… (sem os conectores card0-HDMI-A-1).
                    n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
                })
                .filter_map(|e| std::fs::read_to_string(e.path().join("device/vendor")).ok())
                .map(|v| v.trim().to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    // Conta placas, não fabricantes: notebook AMD + AMD (integrada e dedicada) também é híbrido.
    Gpus {
        hibrida: fornecedores.len() > 1,
        nvidia: fornecedores.iter().any(|v| v == NVIDIA),
        amd: fornecedores.iter().any(|v| v == AMD),
        intel: fornecedores.iter().any(|v| v == INTEL),
        nvidia_proprietario: proc_nvidia.exists(),
    }
}

pub fn detectar() -> Gpus {
    #[cfg(target_os = "linux")]
    {
        detectar_em(Path::new("/sys"), Path::new("/proc/driver/nvidia/version"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        // No Windows a preferência vale mesmo sem saber as placas (com uma só, não muda nada).
        Gpus::default()
    }
}

/// Variáveis de ambiente para o jogo usar a dedicada (Linux). Vazio sem placa híbrida.
pub fn variaveis(g: &Gpus) -> Vec<(String, String)> {
    if !g.hibrida {
        return Vec::new();
    }
    if g.nvidia && g.nvidia_proprietario {
        vec![
            ("__NV_PRIME_RENDER_OFFLOAD".into(), "1".into()),
            ("__GLX_VENDOR_LIBRARY_NAME".into(), "nvidia".into()),
            ("__VK_LAYER_NV_optimus".into(), "NVIDIA_only".into()),
        ]
    } else {
        vec![("DRI_PRIME".into(), "1".into())]
    }
}

/// Windows: marca o Java do jogo para usar a placa de alto desempenho. Sem efeito nos outros.
pub fn preferir_dedicada(java: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // O jogo pode abrir com java.exe ou javaw.exe: marca os dois da mesma pasta.
        for nome in ["java.exe", "javaw.exe"] {
            let exe = java.with_file_name(nome);
            if !exe.exists() {
                continue;
            }
            let _ = std::process::Command::new("reg")
                .args(["add", r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", "/v"])
                .arg(&exe)
                .args(["/t", "REG_SZ", "/d", "GpuPreference=2;", "/f"])
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .output();
        }
    }
    #[cfg(not(windows))]
    let _ = java;
}

#[cfg(all(test, target_os = "linux"))]
mod testes {
    use super::*;

    fn placa(sys: &Path, card: &str, vendor: &str) {
        let d = sys.join("class/drm").join(card).join("device");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("vendor"), format!("{vendor}\n")).unwrap();
    }

    #[test]
    fn notebook_intel_nvidia() {
        let dir = tempfile::tempdir().unwrap();
        placa(dir.path(), "card0", INTEL);
        placa(dir.path(), "card1", NVIDIA);
        std::fs::create_dir_all(dir.path().join("class/drm/card1-HDMI-A-1")).unwrap();
        let driver = dir.path().join("nvidia-version");
        std::fs::write(&driver, "NVRM").unwrap();
        let g = detectar_em(dir.path(), &driver);
        assert!(g.hibrida && g.nvidia && g.intel && g.nvidia_proprietario);
        assert!(variaveis(&g).iter().any(|(k, v)| k == "__NV_PRIME_RENDER_OFFLOAD" && v == "1"));

        // Nouveau (sem o driver proprietário): vai pelo Mesa.
        let g = detectar_em(dir.path(), &dir.path().join("nao-existe"));
        assert_eq!(variaveis(&g), vec![("DRI_PRIME".to_string(), "1".to_string())]);
    }

    #[test]
    fn uma_placa_so_nao_mexe() {
        let dir = tempfile::tempdir().unwrap();
        placa(dir.path(), "card0", AMD);
        let g = detectar_em(dir.path(), &dir.path().join("x"));
        assert!(!g.hibrida);
        assert!(variaveis(&g).is_empty());
        // AMD integrada + AMD dedicada.
        placa(dir.path(), "card1", AMD);
        assert_eq!(variaveis(&detectar_em(dir.path(), &dir.path().join("x"))), vec![("DRI_PRIME".to_string(), "1".to_string())]);
    }
}
