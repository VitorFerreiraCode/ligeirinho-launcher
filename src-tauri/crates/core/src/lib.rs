//! Núcleo do Ligeirinho Launcher (GPL-3.0-only).
//!
//! Partes deste crate são portadas do núcleo do Cubiq Launcher
//! (https://github.com/PwiePixel/Cubiq-launcher, GPL-3.0-only, © PwiePixel); cada
//! arquivo portado diz de onde veio. Veja o arquivo NOTICE na raiz do repositório.

pub mod admin;
pub mod amigos;
pub(crate) mod api;
pub(crate) mod arquivos;
pub mod assets;
pub mod backup;
pub mod client_mod;
pub mod config;
pub mod conta;
pub mod contas;
pub mod crash;
pub mod desempenho;
pub mod dispositivo;
pub mod conteudo;
pub mod cache_cosmeticos;
pub mod cosmeticos;
pub mod discord;
pub mod download;
pub mod error;
pub mod gpu;
pub mod importar;
pub(crate) mod instalador_forge;
pub mod iniciar;
pub mod instancias;
pub mod java;
pub mod javas;
pub mod loaders;
pub mod log4j;
pub mod logs;
pub mod meta;
pub mod modpack;
pub mod net;
pub mod paths;
pub mod platform;
pub mod privacidade;
pub mod premium;
pub mod salas;
pub mod salvos;
pub mod servidores;
pub mod sessao;
pub mod skins;
pub mod skins_namemc;
pub mod skins_salvas;
pub mod suporte;
pub mod system;
pub mod tester;
pub(crate) mod texto;
pub mod verificacao;
pub mod versao;

pub use error::{Erro, Resultado};
