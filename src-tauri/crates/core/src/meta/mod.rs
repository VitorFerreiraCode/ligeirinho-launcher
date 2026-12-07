//! Metadados da Mojang: lista de versões e JSON de cada versão.

pub mod manifest;
pub mod versao;

pub use manifest::{Manifest, VersaoManifest};
pub use versao::VersionInfo;
