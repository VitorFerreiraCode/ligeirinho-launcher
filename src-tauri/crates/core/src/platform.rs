//! Nomes de sistema e arquitetura no formato da Mojang.
//! Portado de `platform/mod.rs` do Cubiq Launcher (GPL-3.0-only, © PwiePixel).

/// `os.name` nas regras dos JSONs de versão.
pub const MOJANG_OS: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "osx"
} else {
    "linux"
};

/// Java sem janela de console (no Linux e no macOS só existe `java`).
pub const JAVA_BIN: &str = if cfg!(windows) { "javaw.exe" } else { "java" };

pub const SEPARADOR_CLASSPATH: &str = if cfg!(windows) { ";" } else { ":" };

/// Plataforma no manifest de runtimes Java da Mojang.
pub fn plataforma_java() -> Option<&'static str> {
    match (MOJANG_OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => Some("windows-arm64"),
        ("windows", "x86") => Some("windows-x86"),
        ("windows", _) => Some("windows-x64"),
        ("linux", "x86_64") => Some("linux"),
        ("linux", "x86") => Some("linux-i386"),
        ("osx", "aarch64") => Some("mac-os-arm64"),
        ("osx", _) => Some("mac-os"),
        _ => None,
    }
}

/// Classifier dos natives do LWJGL no formato novo (1.19+).
pub fn classifier_natives() -> &'static str {
    match (MOJANG_OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "natives-windows-arm64",
        ("windows", "x86") => "natives-windows-x86",
        ("windows", _) => "natives-windows",
        ("linux", "aarch64") => "natives-linux-arm64",
        ("linux", "arm") => "natives-linux-arm32",
        ("linux", _) => "natives-linux",
        ("osx", "aarch64") => "natives-macos-arm64",
        _ => "natives-macos",
    }
}
